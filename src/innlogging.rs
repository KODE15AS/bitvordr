//! Innlogging gjennom Kontakter (OIDC med kode og PKCE, offentlig klient).
//!
//! Siden er åpen for alle. Bare skrivende kall (lagre og levere) krever en
//! innlogget person. Hen må ha rettigheten i `OIDC_RETTIGHET` og ha logget
//! inn med passkey: kode på SMS er ikke nok til å skrive
//! (`handover/HANDOVER.md`, «Tilgang»).
//!
//! Økter og ventende innlogginger ligger bare i minnet, så en omstart
//! logger alle ut. Mønsteret er det samme som i `deploi-dns` og
//! `jorn-impersonated` (`kontakter/docs/koble-til-kontakter.md`).

use std::collections::HashMap;
use std::env;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use rand::rngs::OsRng;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::RwLock;

use crate::Tilstand;

const KAKE: &str = "__Host-bv_okt";
const VENTETID: Duration = Duration::from_secs(600);
/// `oidc/logg-inn` er åpen for alle. Taket hindrer at noen fyller minnet
/// med innlogginger som aldri fullføres.
const MAKS_VENTENDE: usize = 500;
const MAKS_OKTER: usize = 200;

#[derive(Clone)]
struct Oppsett {
    autorisering: String,
    token: String,
    userinfo: String,
    utlogging: Option<String>,
    sjekk: Duration,
}

struct Ventende {
    verifier: String,
    nonce: String,
    til: String,
    laget: Instant,
}

struct Okt {
    tilgang: String,
    /// Innloggingen i Kontakter ble gjort med passkey. Står fast i økten.
    passkey: bool,
    person: Person,
    utloper: Instant,
    sjekket: Instant,
}

/// Den innloggede personen slik Kontakter beskrev hen sist vi spurte.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub id: String,
    pub navn: String,
    /// Har rettigheten som kreves for å lagre og levere.
    pub har_rettighet: bool,
    /// Logget inn med passkey, ikke bare kode på SMS.
    pub passkey: bool,
}

impl Person {
    pub fn kan_skrive(&self) -> bool {
        self.har_rettighet && self.passkey
    }
}

pub struct Innlogging {
    utsteder: String,
    klient: String,
    tilbake: String,
    opphav: String,
    /// Andre opphav som får kalle API-et med den innloggedes økt: flater
    /// som bygger på Bitvordr (veiviseren i Kontakter). Settes i `FLATER`.
    flater: Vec<String>,
    rettighet: String,
    http: reqwest::Client,
    oppsett: RwLock<Option<Oppsett>>,
    ventende: Mutex<HashMap<String, Ventende>>,
    okter: Mutex<HashMap<String, Okt>>,
}

pub type Delt = Arc<Innlogging>;

fn tilfeldig() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}

fn naa_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn sub(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Leser personen ut av svaret fra `oidc/userinfo`. Rettigheten gjelder
/// bare når den ikke har sluttid, eller sluttiden ligger frem i tid.
pub fn person_fra_userinfo(info: &Value, rettighet: &str, passkey: bool, naa: chrono::DateTime<chrono::Utc>) -> Option<Person> {
    let id = sub(&info["sub"])?;
    let har_rettighet = info["rettigheter"].as_array().is_some_and(|liste| {
        liste.iter().any(|r| {
            r["rettighet"].as_str() == Some(rettighet)
                && match &r["gyldig_til"] {
                    Value::Null => true,
                    Value::String(til) => {
                        chrono::DateTime::parse_from_rfc3339(til).is_ok_and(|t| t.with_timezone(&chrono::Utc) > naa)
                    }
                    _ => false,
                }
        })
    });
    Some(Person { navn: info["name"].as_str().unwrap_or("").to_string(), id, har_rettighet, passkey })
}

/// Kontakter setter `amr` til `["hwk", "user"]` for passkey og `["sms"]`
/// for kode på SMS. Alt annet enn en liste med `hwk` regnes som SMS.
pub fn er_passkey(krav: &Value) -> bool {
    krav["amr"].as_array().is_some_and(|a| a.iter().any(|m| m.as_str() == Some("hwk")))
}

/// Bare stier på denne siden godtas som mål etter innlogging.
fn trygg_sti(til: Option<String>) -> String {
    til.filter(|t| t.starts_with('/') && !t.starts_with("//") && !t.contains('\\')).unwrap_or_else(|| "/".into())
}

/// Opphavet (`https://vert[:port]`) til en adresse, slik nettleseren skriver det i `Origin`.
fn opphav_til(adresse: &str) -> Option<String> {
    let u = reqwest::Url::parse(adresse.trim()).ok()?;
    matches!(u.scheme(), "https" | "http").then(|| u.origin().ascii_serialization())
}

impl Innlogging {
    /// `tilbake` er adressen Kontakter sender nettleseren til etter
    /// innlogging. Skrivende kall må komme fra samme opphav.
    pub fn ny(utsteder: &str, klient: &str, tilbake: &str, rettighet: &str) -> Result<Delt, String> {
        Innlogging::med_flater(utsteder, klient, tilbake, rettighet, &[])
    }

    /// `flater` er adressene til andre sider som får bruke API-et.
    pub fn med_flater(utsteder: &str, klient: &str, tilbake: &str, rettighet: &str, flater: &[&str]) -> Result<Delt, String> {
        let opphav = reqwest::Url::parse(tilbake)
            .map(|u| u.origin().ascii_serialization())
            .map_err(|_| format!("«{tilbake}» er ikke en gyldig adresse."))?;
        let flater = flater
            .iter()
            .map(|f| opphav_til(f).ok_or(format!("«{f}» i FLATER er ikke en gyldig adresse.")))
            .collect::<Result<Vec<_>, _>>()?;
        let http = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
        Ok(Arc::new(Innlogging {
            utsteder: utsteder.trim_end_matches('/').to_string(),
            klient: klient.into(),
            tilbake: tilbake.into(),
            opphav,
            flater,
            rettighet: rettighet.into(),
            http,
            oppsett: RwLock::new(None),
            ventende: Mutex::new(HashMap::new()),
            okter: Mutex::new(HashMap::new()),
        }))
    }

    pub fn fra_miljo() -> Result<Delt, String> {
        let les = |navn: &str, standard: &str| env::var(navn).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| standard.into());
        let flater = les("FLATER", "");
        let flater: Vec<&str> = flater.split(',').map(str::trim).filter(|f| !f.is_empty()).collect();
        Innlogging::med_flater(
            &les("OIDC_UTSTEDER", "https://kontakter.kode15.app"),
            &les("OIDC_KLIENT", "bitvordr"),
            &les("OIDC_TILBAKE", "https://bitvordr.kode15.app/oidc/tilbake"),
            &les("OIDC_RETTIGHET", "bitvordr:skriv"),
            &flater,
        )
    }

    /// Er dette opphavet til en flate som får bruke API-et?
    pub fn er_flate(&self, opphav: &str) -> bool {
        self.flater.iter().any(|f| f == opphav)
    }

    /// Målet etter innlogging: en sti her, eller en adresse hos en flate i `FLATER`.
    fn trygt_mal(&self, til: Option<String>) -> String {
        match til {
            Some(t) if opphav_til(&t).is_some_and(|o| self.er_flate(&o)) => t,
            til => trygg_sti(til),
        }
    }

    async fn hent_json(&self, svar: reqwest::Response) -> Result<Value, String> {
        let status = svar.status();
        let data = svar.bytes().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("HTTP {status}"));
        }
        serde_json::from_slice(&data).map_err(|e| e.to_string())
    }

    async fn oppsett(&self) -> Result<Oppsett, String> {
        if let Some(o) = self.oppsett.read().await.clone() {
            return Ok(o);
        }
        let url = format!("{}/.well-known/openid-configuration", self.utsteder);
        let svar = self.http.get(url).send().await.map_err(|e| e.to_string())?;
        let d = self.hent_json(svar).await?;
        if d["issuer"].as_str() != Some(self.utsteder.as_str()) {
            return Err("feil utsteder i discovery".into());
        }
        let felt = |n: &str| d[n].as_str().map(String::from).ok_or(format!("mangler {n}"));
        let o = Oppsett {
            autorisering: felt("authorization_endpoint")?,
            token: felt("token_endpoint")?,
            userinfo: felt("userinfo_endpoint")?,
            utlogging: d["end_session_endpoint"].as_str().map(String::from),
            sjekk: Duration::from_secs(d["kode15_sjekk_sekunder"].as_u64().unwrap_or(300)),
        };
        *self.oppsett.write().await = Some(o.clone());
        Ok(o)
    }

    /// Spør Kontakter hvem tokenet tilhører. `None` når tokenet ikke
    /// lenger gjelder (utlogget, sperret eller utløpt).
    async fn spor_kontakter(&self, o: &Oppsett, tilgang: &str, passkey: bool) -> Result<Option<Person>, String> {
        let svar = self.http.get(&o.userinfo).bearer_auth(tilgang).send().await.map_err(|e| e.to_string())?;
        if svar.status() == StatusCode::UNAUTHORIZED {
            return Ok(None);
        }
        let info = self.hent_json(svar).await?;
        Ok(person_fra_userinfo(&info, &self.rettighet, passkey, chrono::Utc::now()))
    }

    fn okt_fra(&self, hoder: &HeaderMap) -> Option<String> {
        hoder
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .filter_map(|del| del.trim().split_once('='))
            .find(|(navn, _)| *navn == KAKE)
            .map(|(_, verdi)| verdi.to_string())
    }

    /// Personen bak økten i forespørselen. Med `fersk` spørres Kontakter
    /// alltid (før skrivende kall, så en trukket rettighet virker med en
    /// gang). Ellers gjenbrukes svaret i `kode15_sjekk_sekunder`. Svarer
    /// ikke Kontakter når det må spørres, avsluttes økten.
    pub async fn person(&self, hoder: &HeaderMap, fersk: bool) -> Option<Person> {
        let id = self.okt_fra(hoder)?;
        let (tilgang, passkey, person, sjekket) = {
            let mut okter = self.okter.lock().unwrap();
            let naa = Instant::now();
            okter.retain(|_, o| o.utloper > naa);
            let o = okter.get(&id)?;
            (o.tilgang.clone(), o.passkey, o.person.clone(), o.sjekket)
        };
        let o = self.oppsett().await.ok()?;
        if !fersk && sjekket.elapsed() < o.sjekk {
            return Some(person);
        }
        let svar = self.spor_kontakter(&o, &tilgang, passkey).await.ok().flatten();
        let mut okter = self.okter.lock().unwrap();
        match svar {
            Some(p) => {
                if let Some(okt) = okter.get_mut(&id) {
                    okt.person = p.clone();
                    okt.sjekket = Instant::now();
                }
                Some(p)
            }
            None => {
                okter.remove(&id);
                None
            }
        }
    }

    /// Skrivende kall skal komme fra denne siden eller en flate i
    /// `FLATER` (vern mot at en annen side sender kallet med den
    /// innloggedes økt).
    pub fn riktig_opphav(&self, hoder: &HeaderMap) -> bool {
        hoder.get(header::ORIGIN).and_then(|v| v.to_str().ok()).is_some_and(|o| o == self.opphav || self.er_flate(o))
    }
}

fn side(status: StatusCode, tekst: &str) -> Response {
    let html = format!(
        "<!doctype html><html lang=\"nb\"><meta charset=\"utf-8\"><title>Bitvordr</title>\
         <body style=\"font:16px system-ui;margin:3rem\"><p>{tekst}</p>\
         <p><a href=\"/\">Tilbake til Bitvordr</a></p></body></html>"
    );
    (status, [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-store")], html).into_response()
}

fn kake(verdi: &str, alder: u64) -> String {
    format!("{KAKE}={verdi}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={alder}")
}

#[derive(Deserialize)]
pub struct LoggInn {
    til: Option<String>,
}

/// `GET oidc/logg-inn?til=/sti`: sender nettleseren til Kontakter.
pub async fn logg_inn(State(t): State<Tilstand>, Query(q): Query<LoggInn>) -> Response {
    let inn = t.inn();
    let o = match inn.oppsett().await {
        Ok(o) => o,
        Err(feil) => {
            tracing::warn!("Innlogging: Kontakter svarer ikke: {feil}");
            return side(StatusCode::SERVICE_UNAVAILABLE, "Kontakter svarer ikke. Prøv igjen om litt.");
        }
    };
    let til = inn.trygt_mal(q.til);
    let (state, nonce, verifier) = (tilfeldig(), tilfeldig(), tilfeldig());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    {
        let mut v = inn.ventende.lock().unwrap();
        v.retain(|_, x| x.laget.elapsed() < VENTETID);
        if v.len() >= MAKS_VENTENDE {
            return side(
                StatusCode::SERVICE_UNAVAILABLE,
                "For mange innlogginger pågår akkurat nå. Prøv igjen om noen minutter.",
            );
        }
        v.insert(state.clone(), Ventende { verifier, nonce: nonce.clone(), til, laget: Instant::now() });
    }
    let url = reqwest::Url::parse_with_params(
        &o.autorisering,
        &[
            ("response_type", "code"),
            ("client_id", inn.klient.as_str()),
            ("redirect_uri", inn.tilbake.as_str()),
            ("scope", "openid profile"),
            ("state", state.as_str()),
            ("nonce", nonce.as_str()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
        ],
    );
    match url {
        Ok(u) => Redirect::to(u.as_str()).into_response(),
        Err(_) => side(StatusCode::BAD_GATEWAY, "Innloggingen kunne ikke startes. Prøv igjen."),
    }
}

#[derive(Deserialize)]
pub struct Tilbake {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// `GET oidc/tilbake`: Kontakter sender nettleseren hit med koden. Uten
/// kode er det returen etter utlogging, og da går vi til forsiden.
pub async fn tilbake(State(t): State<Tilstand>, Query(q): Query<Tilbake>) -> Response {
    let inn = t.inn();
    if q.error.is_some() {
        return side(StatusCode::FORBIDDEN, "Innloggingen ble avbrutt.");
    }
    let (Some(kode), Some(state)) = (q.code, q.state) else {
        return Redirect::to("/").into_response();
    };
    let ventende = inn.ventende.lock().unwrap().remove(&state);
    let Some(v) = ventende.filter(|v| v.laget.elapsed() <= VENTETID) else {
        return side(StatusCode::BAD_REQUEST, "Innloggingen er utløpt. Prøv igjen.");
    };
    match fullfor(inn, &kode, &v).await {
        Ok((id, varighet)) => (
            [(header::SET_COOKIE, kake(&id, varighet)), (header::CACHE_CONTROL, "no-store".into())],
            Redirect::to(&v.til),
        )
            .into_response(),
        Err((status, tekst)) => {
            tracing::warn!("Innlogging: {tekst}");
            // Detaljene står i loggen. Siden er åpen og viser ikke svar fra Kontakter.
            let vis = if status == StatusCode::BAD_GATEWAY { "Innloggingen kunne ikke fullføres. Prøv igjen." } else { &tekst };
            side(status, vis)
        }
    }
}

async fn fullfor(inn: &Innlogging, kode: &str, v: &Ventende) -> Result<(String, u64), (StatusCode, String)> {
    let feil = |t: String| (StatusCode::BAD_GATEWAY, t);
    let o = inn.oppsett().await.map_err(feil)?;
    let svar = inn
        .http
        .post(&o.token)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", kode),
            ("redirect_uri", inn.tilbake.as_str()),
            ("client_id", inn.klient.as_str()),
            ("code_verifier", v.verifier.as_str()),
        ])
        .send()
        .await
        .map_err(|e| feil(e.to_string()))?;
    let token = inn.hent_json(svar).await.map_err(|e| feil(format!("token: {e}")))?;
    let tilgang = token["access_token"].as_str().ok_or(feil("mangler access_token".into()))?;
    let varighet = token["expires_in"].as_u64().unwrap_or(3600).min(3600);

    // ID-tokenet kom direkte fra token-endepunktet over TLS, så signaturen
    // kan hoppes over (OIDC Core 3.1.3.7 punkt 6). Resten sjekkes.
    let id = token["id_token"].as_str().ok_or(feil("mangler id_token".into()))?;
    let nyttelast = id.split('.').nth(1).ok_or(feil("ugyldig id_token".into()))?;
    let krav: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(nyttelast).map_err(|e| feil(e.to_string()))?)
        .map_err(|e| feil(e.to_string()))?;
    let aud_ok = match &krav["aud"] {
        Value::String(a) => a == &inn.klient,
        Value::Array(a) => a.iter().any(|x| x.as_str() == Some(inn.klient.as_str())),
        _ => false,
    };
    if krav["iss"].as_str() != Some(inn.utsteder.as_str())
        || !aud_ok
        || krav["nonce"].as_str() != Some(v.nonce.as_str())
        || krav["exp"].as_i64().unwrap_or(0) <= naa_unix()
    {
        return Err(feil("id_token stemmer ikke".into()));
    }
    let passkey = er_passkey(&krav);

    let person = inn
        .spor_kontakter(&o, tilgang, passkey)
        .await
        .map_err(feil)?
        .ok_or(feil("userinfo avviste tokenet".into()))?;
    // sub i ID-tokenet og i userinfo skal være samme person.
    if sub(&krav["sub"]).as_deref() != Some(person.id.as_str()) {
        return Err(feil("sub stemmer ikke mellom id_token og userinfo".into()));
    }

    let okt = tilfeldig();
    let mut okter = inn.okter.lock().unwrap();
    let naa = Instant::now();
    okter.retain(|_, o| o.utloper > naa);
    if okter.len() >= MAKS_OKTER {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "For mange er innlogget akkurat nå. Prøv igjen senere.".into()));
    }
    tracing::info!(
        "Innlogget: person {} ({}), {}.",
        person.id,
        person.navn,
        if passkey { "passkey" } else { "kode på SMS" }
    );
    okter.insert(
        okt.clone(),
        Okt { tilgang: tilgang.to_string(), passkey, person, utloper: naa + Duration::from_secs(varighet), sjekket: naa },
    );
    Ok((okt, varighet))
}

/// `GET oidc/logg-ut`: avslutter økten her og logger ut av Kontakter.
pub async fn logg_ut(State(t): State<Tilstand>, hoder: HeaderMap) -> Response {
    let inn = t.inn();
    if let Some(id) = inn.okt_fra(&hoder) {
        inn.okter.lock().unwrap().remove(&id);
    }
    let slett = [(header::SET_COOKIE, kake("", 0))];
    let Some(utlogging) = inn.oppsett().await.ok().and_then(|o| o.utlogging) else {
        return (slett, Redirect::to("/")).into_response();
    };
    let url = reqwest::Url::parse_with_params(
        &utlogging,
        &[("client_id", inn.klient.as_str()), ("post_logout_redirect_uri", inn.tilbake.as_str())],
    );
    match url {
        Ok(u) => (slett, Redirect::to(u.as_str())).into_response(),
        Err(_) => (slett, Redirect::to("/")).into_response(),
    }
}

/// `GET api/meg`: hvem siden ser deg som. Flaten bruker svaret til å velge
/// mellom «Logg inn» og handlingene som krever innlogging.
pub async fn meg(State(t): State<Tilstand>, hoder: HeaderMap) -> Response {
    let svar = match t.inn().person(&hoder, false).await {
        Some(p) => json!({
            "innlogget": true, "navn": p.navn, "har_rettighet": p.har_rettighet,
            "passkey": p.passkey, "kan_skrive": p.kan_skrive(),
        }),
        None => json!({ "innlogget": false, "navn": "", "har_rettighet": false, "passkey": false, "kan_skrive": false }),
    };
    ([(header::CACHE_CONTROL, "no-store")], Json(svar)).into_response()
}

/// Felles port for skrivende kall: riktig opphav, innlogget med passkey og
/// med rettigheten, spurt ferskt hos Kontakter. Feilen er ferdig svar.
pub async fn krev_skriver(inn: &Innlogging, hoder: &HeaderMap) -> Result<Person, Response> {
    let avvis = |status: StatusCode, tekst: &str, logg_inn: bool| {
        (status, Json(json!({ "feil": tekst, "logg_inn": logg_inn }))).into_response()
    };
    if !inn.riktig_opphav(hoder) {
        return Err(avvis(StatusCode::FORBIDDEN, "Forespørselen kom ikke fra Bitvordr.", false));
    }
    match inn.person(hoder, true).await {
        None => Err(avvis(StatusCode::UNAUTHORIZED, "Du må logge inn gjennom Kontakter først.", true)),
        Some(p) if !p.har_rettighet => Err(avvis(StatusCode::FORBIDDEN, "Du har ikke rettigheten til å gjøre dette.", false)),
        Some(p) if !p.passkey => Err(avvis(
            StatusCode::FORBIDDEN,
            "Du må være logget inn med passkey for å gjøre dette. Logg ut, og logg inn igjen med passkey.",
            false,
        )),
        Some(p) => Ok(p),
    }
}

/// CORS for flatene i `FLATER`: de får kalle `api/` fra sitt eget opphav
/// med den innloggedes økt. Alle andre opphav får svar uten CORS-hoder,
/// og da slipper ikke nettleseren dem til.
pub async fn cors(State(t): State<Tilstand>, req: Request, neste: Next) -> Response {
    let opphav = req
        .headers()
        .get(header::ORIGIN)
        .filter(|_| req.uri().path().starts_with("/api/"))
        .filter(|v| v.to_str().is_ok_and(|o| t.inn().er_flate(o)))
        .cloned();
    let Some(opphav) = opphav else {
        return neste.run(req).await;
    };
    let forhaand = req.method() == Method::OPTIONS && req.headers().contains_key(header::ACCESS_CONTROL_REQUEST_METHOD);
    let mut svar = if forhaand {
        let mut s = StatusCode::NO_CONTENT.into_response();
        let h = s.headers_mut();
        h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST"));
        h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("content-type, x-bitvordr"));
        h.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
        s
    } else {
        neste.run(req).await
    };
    let h = svar.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, opphav);
    h.insert(header::ACCESS_CONTROL_ALLOW_CREDENTIALS, HeaderValue::from_static("true"));
    h.append(header::VARY, HeaderValue::from_static("Origin"));
    svar
}

/// Står foran `api/lagre`, `api/lever` og `api/angre` på den åpne lytteren. Personen
/// følger med videre, så handlingen kan loggføres med hvem som gjorde den.
pub async fn vakt(State(t): State<Tilstand>, mut req: Request, neste: Next) -> Response {
    match krev_skriver(t.inn(), req.headers()).await {
        Ok(p) => {
            req.extensions_mut().insert(p);
            neste.run(req).await
        }
        Err(svar) => svar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: &str = "bitvordr:skriv";

    fn naa() -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339("2026-12-15T09:00:00Z").unwrap().with_timezone(&chrono::Utc)
    }

    #[test]
    fn rettighet_uten_sluttid_gir_skriving_bare_med_passkey() {
        let info = json!({ "sub": "1", "name": "Jørn", "rettigheter": [ { "rettighet": R, "gyldig_til": null } ] });
        let p = person_fra_userinfo(&info, R, true, naa()).unwrap();
        assert_eq!((p.id.as_str(), p.navn.as_str()), ("1", "Jørn"));
        assert!(p.har_rettighet && p.kan_skrive());
        let sms = person_fra_userinfo(&info, R, false, naa()).unwrap();
        assert!(sms.har_rettighet && !sms.kan_skrive());
    }

    #[test]
    fn andre_rettigheter_gir_ikke_skriving() {
        // Heller ikke super admin i Kontakter: bare Bitvordrs egen rettighet teller.
        let info = json!({ "sub": "12", "name": "Kari",
            "rettigheter": [ { "rettighet": "kontakter:alt", "gyldig_til": null },
                             { "rettighet": "bitvordr:skriver", "gyldig_til": null } ] });
        assert!(!person_fra_userinfo(&info, R, true, naa()).unwrap().kan_skrive());
        assert!(!person_fra_userinfo(&json!({ "sub": "12" }), R, true, naa()).unwrap().kan_skrive());
    }

    #[test]
    fn sluttid_handheves() {
        let med = |til: &str| json!({ "sub": 7, "rettigheter": [ { "rettighet": R, "gyldig_til": til } ] });
        assert!(person_fra_userinfo(&med("2026-12-15T10:00:00Z"), R, true, naa()).unwrap().kan_skrive());
        assert!(!person_fra_userinfo(&med("2026-12-15T08:59:59Z"), R, true, naa()).unwrap().kan_skrive());
        assert!(!person_fra_userinfo(&med("i morgen"), R, true, naa()).unwrap().kan_skrive());
    }

    #[test]
    fn svar_uten_person_avvises() {
        assert!(person_fra_userinfo(&json!({ "rettigheter": [] }), R, true, naa()).is_none());
        assert!(person_fra_userinfo(&json!({ "sub": "" }), R, true, naa()).is_none());
    }

    #[test]
    fn bare_hwk_regnes_som_passkey() {
        assert!(er_passkey(&json!({ "amr": ["hwk", "user"] })));
        assert!(!er_passkey(&json!({ "amr": ["sms"] })));
        assert!(!er_passkey(&json!({ "amr": "hwk" })));
        assert!(!er_passkey(&json!({})));
    }

    #[test]
    fn flater_far_kalle_og_vaere_mal_etter_innlogging() {
        let inn = Innlogging::med_flater("https://k.test", "bitvordr", "https://b.test/oidc/tilbake", R, &["https://k.test/"]).unwrap();
        assert!(inn.er_flate("https://k.test") && !inn.er_flate("https://ond.test") && !inn.er_flate("http://k.test"));
        let mal = |t: &str| inn.trygt_mal(Some(t.into()));
        assert_eq!(mal("https://k.test/#/tilgang/hemmeligheter"), "https://k.test/#/tilgang/hemmeligheter");
        assert_eq!(mal("https://k.test.ond.example/"), "/");
        assert_eq!(mal("https://ond.example/?https://k.test"), "/");
        assert_eq!(mal("javascript:alert(1)"), "/");
        assert_eq!(mal("/#navn"), "/#navn");
        let hode = |o: &str| HeaderMap::from_iter([(header::ORIGIN, HeaderValue::from_str(o).unwrap())]);
        assert!(inn.riktig_opphav(&hode("https://b.test")) && inn.riktig_opphav(&hode("https://k.test")));
        assert!(!inn.riktig_opphav(&hode("https://ond.test")) && !inn.riktig_opphav(&HeaderMap::new()));
        // Uten FLATER slipper bare siden selv til.
        let alene = Innlogging::ny("https://k.test", "bitvordr", "https://b.test/oidc/tilbake", R).unwrap();
        assert!(!alene.riktig_opphav(&hode("https://k.test")));
        assert_eq!(alene.trygt_mal(Some("https://k.test/".into())), "/");
        assert!(Innlogging::med_flater("https://k.test", "bitvordr", "https://b.test/oidc/tilbake", R, &["ikke en adresse"]).is_err());
    }

    #[test]
    fn bare_egne_stier_etter_innlogging() {
        assert_eq!(trygg_sti(Some("/#navn".into())), "/#navn");
        assert_eq!(trygg_sti(Some("//ond.example".into())), "/");
        assert_eq!(trygg_sti(Some("https://ond.example".into())), "/");
        assert_eq!(trygg_sti(Some("/\\ond.example".into())), "/");
        assert_eq!(trygg_sti(None), "/");
    }
}
