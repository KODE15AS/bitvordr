//! Den åpne lytteren mot en falsk Kontakter (OIDC) på 127.0.0.1. Hele
//! veien prøves: innlogging med kode og PKCE, og at lagring og levering
//! bare slipper gjennom med passkey og rettigheten, spurt ferskt.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bitvordr::innlogging::Innlogging;
use bitvordr::lager::{Lager, Minne};
use bitvordr::levering::Levering;
use bitvordr::{Modus, Tilstand, app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

const OPPHAV: &str = "https://bitvordr.test";
const TILBAKE: &str = "https://bitvordr.test/oidc/tilbake";
const RETTIGHET: &str = "bitvordr:skriv";
const HEMMELIG: &str = "verdi-som-bare-en-innlogget-kan-lagre";

struct Kontakter {
    rettigheter: Value,
    amr: Value,
    feil_nonce: bool,
    /// Tokenet gjelder ikke lenger (utlogget overalt eller sperret).
    trukket: bool,
    /// Kontakter svarer med feil.
    nede: bool,
    /// Kode til (code_challenge, nonce), slik `authorize` ville lagret dem.
    koder: HashMap<String, (String, String)>,
}

#[derive(Clone)]
struct Falsk {
    adresse: String,
    k: Arc<Mutex<Kontakter>>,
}

fn rett(slug: &str, til: Value) -> Value {
    json!([{ "rettighet": slug, "gyldig_til": til }])
}

fn b64(v: &Value) -> String {
    URL_SAFE_NO_PAD.encode(v.to_string())
}

async fn discovery(State(f): State<Falsk>) -> Json<Value> {
    let a = &f.adresse;
    Json(json!({
        "issuer": a, "authorization_endpoint": format!("{a}/authorize"), "token_endpoint": format!("{a}/token"),
        "userinfo_endpoint": format!("{a}/userinfo"), "end_session_endpoint": format!("{a}/logout"),
        "kode15_sjekk_sekunder": 300,
    }))
}

async fn token(State(f): State<Falsk>, hoder: HeaderMap, Form(skjema): Form<HashMap<String, String>>) -> Response {
    // Offentlig klient: ingen hemmelighet, verken i skjemaet eller som Basic.
    assert!(!skjema.contains_key("client_secret") && !hoder.contains_key(header::AUTHORIZATION));
    assert_eq!(skjema["grant_type"], "authorization_code");
    assert_eq!(skjema["client_id"], "bitvordr");
    assert_eq!(skjema["redirect_uri"], TILBAKE);
    let mut k = f.k.lock().unwrap();
    let Some((challenge, nonce)) = k.koder.remove(&skjema["code"]) else {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid_grant" }))).into_response();
    };
    if URL_SAFE_NO_PAD.encode(Sha256::digest(skjema["code_verifier"].as_bytes())) != challenge {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid_grant" }))).into_response();
    }
    let krav = json!({
        "iss": f.adresse, "aud": "bitvordr", "sub": "1", "amr": k.amr,
        "nonce": if k.feil_nonce { "feil".to_string() } else { nonce },
        "exp": chrono::Utc::now().timestamp() + 300,
    });
    let id = format!("{}.{}.sig", b64(&json!({ "alg": "ES256" })), b64(&krav));
    Json(json!({ "access_token": "AT", "id_token": id, "token_type": "Bearer", "expires_in": 3600 })).into_response()
}

async fn userinfo(State(f): State<Falsk>, hoder: HeaderMap) -> Response {
    let k = f.k.lock().unwrap();
    if k.nede {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    if k.trukket || hoder.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) != Some("Bearer AT") {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "invalid_token" }))).into_response();
    }
    Json(json!({ "sub": "1", "name": "Prøve Person", "rettigheter": k.rettigheter })).into_response()
}

/// Starter den falske Kontakter og en Bitvordr med prøvelager som bruker den.
async fn oppsett(rettigheter: Value, amr: Value) -> (Tilstand, Falsk) {
    let lytter = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let f = Falsk {
        adresse: format!("http://{}", lytter.local_addr().unwrap()),
        k: Arc::new(Mutex::new(Kontakter {
            rettigheter,
            amr,
            feil_nonce: false,
            trukket: false,
            nede: false,
            koder: HashMap::new(),
        })),
    };
    let ruter = Router::new()
        .route("/.well-known/openid-configuration", get(discovery))
        .route("/token", post(token))
        .route("/userinfo", get(userinfo))
        .with_state(f.clone());
    tokio::spawn(async move { axum::serve(lytter, ruter).await });
    let inn = Innlogging::ny(&f.adresse, "bitvordr", TILBAKE, RETTIGHET).unwrap();
    (Tilstand::bygg(Ok(Lager::Minne(Minne::default())), Levering::i_minnet(), inn), f)
}

async fn passkey_med_rettighet() -> (Tilstand, Falsk) {
    oppsett(rett(RETTIGHET, Value::Null), json!(["hwk", "user"])).await
}

struct Kall<'a> {
    metode: &'a str,
    sti: &'a str,
    kake: Option<&'a str>,
    opphav: Option<&'a str>,
    kropp: Option<Value>,
}

async fn send(t: &Tilstand, k: Kall<'_>) -> (StatusCode, HeaderMap, Value) {
    let mut req = Request::builder().method(k.metode).uri(k.sti);
    if let Some(kake) = k.kake {
        req = req.header(header::COOKIE, kake);
    }
    if let Some(o) = k.opphav {
        req = req.header(header::ORIGIN, o);
    }
    let body = match k.kropp {
        Some(kropp) => {
            req = req.header("content-type", "application/json").header("x-bitvordr", "1");
            Body::from(kropp.to_string())
        }
        None => Body::empty(),
    };
    let svar = app(t.clone(), Modus::Web).oneshot(req.body(body).unwrap()).await.unwrap();
    let (status, hoder) = (svar.status(), svar.headers().clone());
    let b = svar.into_body().collect().await.unwrap().to_bytes();
    (status, hoder, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

async fn hent(t: &Tilstand, sti: &str, kake: Option<&str>) -> (StatusCode, HeaderMap, Value) {
    send(t, Kall { metode: "GET", sti, kake, opphav: None, kropp: None }).await
}

async fn lagre(t: &Tilstand, kake: Option<&str>, opphav: Option<&str>) -> (StatusCode, Value) {
    let kropp = json!({"consumer":"kontakter","service":"gatewayapi","par":"TOKEN-NAME","lesbar":"sms","verdi":HEMMELIG});
    let (s, _, v) = send(t, Kall { metode: "POST", sti: "/api/lagre", kake, opphav, kropp: Some(kropp) }).await;
    (s, v)
}

async fn lever(t: &Tilstand, kake: Option<&str>) -> StatusCode {
    let kropp = json!({"consumer":"kontakter","service":"gatewayapi","par":"TOKEN-NAME"});
    send(t, Kall { metode: "POST", sti: "/api/lever", kake, opphav: Some(OPPHAV), kropp: Some(kropp) }).await.0
}

async fn antall(t: &Tilstand) -> usize {
    match t.lager().await.unwrap().as_ref() {
        Lager::Minne(m) => m.antall(),
        Lager::Bitwarden(_) => unreachable!(),
    }
}

/// Går veien nettleseren går. Svaret fra `oidc/tilbake`: status, hoder og økt-kaken.
async fn logg_inn(t: &Tilstand, f: &Falsk) -> (StatusCode, HeaderMap, Option<String>) {
    let (s, hoder, _) = hent(t, "/oidc/logg-inn?til=/%23navn", None).await;
    assert_eq!(s, StatusCode::SEE_OTHER);
    let til = reqwest::Url::parse(hoder[header::LOCATION].to_str().unwrap()).unwrap();
    assert!(til.as_str().starts_with(&format!("{}/authorize?", f.adresse)));
    let q: HashMap<String, String> = til.query_pairs().into_owned().collect();
    assert_eq!((q["response_type"].as_str(), q["code_challenge_method"].as_str()), ("code", "S256"));
    assert_eq!((q["client_id"].as_str(), q["redirect_uri"].as_str()), ("bitvordr", TILBAKE));
    f.k.lock().unwrap().koder.insert("K1".into(), (q["code_challenge"].clone(), q["nonce"].clone()));

    let (s, hoder, _) = hent(t, &format!("/oidc/tilbake?code=K1&state={}", q["state"]), None).await;
    let kake = hoder
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_string())
        .inspect(|k| assert!(k.contains("; Secure") && k.contains("; HttpOnly") && k.contains("; SameSite=Lax") && k.contains("; Path=/")))
        .map(|k| k.split(';').next().unwrap().to_string());
    (s, hoder, kake)
}

async fn innlogget(t: &Tilstand, f: &Falsk) -> String {
    let (s, hoder, kake) = logg_inn(t, f).await;
    assert_eq!(s, StatusCode::SEE_OTHER);
    assert_eq!(hoder[header::LOCATION], "/#navn");
    let kake = kake.expect("økt-kake");
    assert!(kake.starts_with("__Host-bv_okt="));
    kake
}

#[tokio::test]
async fn uten_innlogging_kan_alle_lese_og_ingen_skrive() {
    let (t, _f) = passkey_med_rettighet().await;
    assert_eq!(lagre(&t, None, Some(OPPHAV)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(lever(&t, None).await, StatusCode::UNAUTHORIZED);
    // En økt som ikke finnes, er ingen økt.
    assert_eq!(lagre(&t, Some("__Host-bv_okt=gjetning"), Some(OPPHAV)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(antall(&t).await, 0);
    assert!(t.levering().data().ordrer.is_empty());

    assert_eq!(hent(&t, "/api/oversikt", None).await.0, StatusCode::OK);
    assert_eq!(hent(&t, "/api/struktur", None).await.0, StatusCode::OK);
    assert_eq!(hent(&t, "/api/modus", None).await.2["modus"], "web");
    let (_, hoder, meg) = hent(&t, "/api/meg", None).await;
    assert_eq!(hoder[header::CACHE_CONTROL], "no-store");
    assert_eq!(meg, json!({ "innlogget": false, "navn": "", "har_rettighet": false, "passkey": false, "kan_skrive": false }));
}

#[tokio::test]
async fn passkey_og_rettighet_gir_lagring_og_levering() {
    let (t, f) = passkey_med_rettighet().await;
    let kake = innlogget(&t, &f).await;
    let (_, _, meg) = hent(&t, "/api/meg", Some(&kake)).await;
    assert_eq!(meg, json!({ "innlogget": true, "navn": "Prøve Person", "har_rettighet": true, "passkey": true, "kan_skrive": true }));

    let (s, svar) = lagre(&t, Some(&kake), Some(OPPHAV)).await;
    assert_eq!(s, StatusCode::OK, "{svar}");
    assert!(!svar.to_string().contains(HEMMELIG));
    assert_eq!(antall(&t).await, 2);
    assert_eq!(lever(&t, Some(&kake)).await, StatusCode::OK);
    assert_eq!(t.levering().data().ordrer.len(), 1);
}

#[tokio::test]
async fn kall_fra_en_annen_side_avvises_selv_med_gyldig_okt() {
    let (t, f) = passkey_med_rettighet().await;
    let kake = innlogget(&t, &f).await;
    for opphav in [None, Some("https://ond.example"), Some("https://bitvordr.test.ond.example"), Some("http://bitvordr.test")] {
        assert_eq!(lagre(&t, Some(&kake), opphav).await.0, StatusCode::FORBIDDEN, "{opphav:?}");
    }
    assert_eq!(antall(&t).await, 0);
}

#[tokio::test]
async fn kode_pa_sms_gir_ikke_skriving() {
    let (t, f) = oppsett(rett(RETTIGHET, Value::Null), json!(["sms"])).await;
    let kake = innlogget(&t, &f).await;
    let (_, _, meg) = hent(&t, "/api/meg", Some(&kake)).await;
    assert_eq!((&meg["innlogget"], &meg["har_rettighet"], &meg["passkey"], &meg["kan_skrive"]), (&json!(true), &json!(true), &json!(false), &json!(false)));
    let (s, svar) = lagre(&t, Some(&kake), Some(OPPHAV)).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(svar["feil"].as_str().unwrap().contains("passkey"));
    assert_eq!(lever(&t, Some(&kake)).await, StatusCode::FORBIDDEN);
    assert_eq!(antall(&t).await, 0);
}

#[tokio::test]
async fn uten_bitvordrs_rettighet_gir_ikke_skriving() {
    // Super admin i Kontakter er ikke nok, og en utløpt rettighet gjelder ikke.
    for rettigheter in [rett("kontakter:alt", Value::Null), rett(RETTIGHET, json!("2020-01-01T00:00:00Z")), json!([])] {
        let (t, f) = oppsett(rettigheter, json!(["hwk", "user"])).await;
        let kake = innlogget(&t, &f).await;
        assert_eq!(hent(&t, "/api/meg", Some(&kake)).await.2["kan_skrive"], false);
        assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::FORBIDDEN);
        assert_eq!(lever(&t, Some(&kake)).await, StatusCode::FORBIDDEN);
        assert_eq!(antall(&t).await, 0);
    }
}

#[tokio::test]
async fn trukket_rettighet_og_utlogging_overalt_virker_med_en_gang() {
    let (t, f) = passkey_med_rettighet().await;
    let kake = innlogget(&t, &f).await;
    assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::OK);

    // Rettigheten tas ut av rollen: neste skrivende kall spør Kontakter og avvises.
    f.k.lock().unwrap().rettigheter = json!([]);
    assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::FORBIDDEN);
    f.k.lock().unwrap().rettigheter = rett(RETTIGHET, Value::Null);
    assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::OK);

    // Tokenet gjelder ikke lenger: økten avsluttes.
    f.k.lock().unwrap().trukket = true;
    assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::UNAUTHORIZED);
    f.k.lock().unwrap().trukket = false;
    assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(hent(&t, "/api/meg", Some(&kake)).await.2["innlogget"], false);
    assert_eq!(antall(&t).await, 4);
}

#[tokio::test]
async fn svarer_ikke_kontakter_avvises_skriving() {
    let (t, f) = passkey_med_rettighet().await;
    let kake = innlogget(&t, &f).await;
    f.k.lock().unwrap().nede = true;
    assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(antall(&t).await, 0);
}

#[tokio::test]
async fn innlogging_som_ikke_stemmer_gir_ingen_okt() {
    // Feil nonce i ID-tokenet.
    let (t, f) = passkey_med_rettighet().await;
    f.k.lock().unwrap().feil_nonce = true;
    let (s, _, kake) = logg_inn(&t, &f).await;
    assert_eq!(s, StatusCode::BAD_GATEWAY);
    assert!(kake.is_none());

    // Ukjent state, og en state som alt er brukt.
    let (t, f) = passkey_med_rettighet().await;
    let (s, hoder, _) = hent(&t, "/oidc/tilbake?code=K1&state=ukjent", None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(hoder.get(header::SET_COOKIE).is_none());
    let (_, hoder, _) = hent(&t, "/oidc/logg-inn", None).await;
    let til = reqwest::Url::parse(hoder[header::LOCATION].to_str().unwrap()).unwrap();
    let q: HashMap<String, String> = til.query_pairs().into_owned().collect();
    f.k.lock().unwrap().koder.insert("K1".into(), (q["code_challenge"].clone(), q["nonce"].clone()));
    let sti = format!("/oidc/tilbake?code=K1&state={}", q["state"]);
    assert_eq!(hent(&t, &sti, None).await.0, StatusCode::SEE_OTHER);
    assert_eq!(hent(&t, &sti, None).await.0, StatusCode::BAD_REQUEST);

    // Avbrutt i Kontakter, og en adresse utenfor siden som mål.
    assert_eq!(hent(&t, "/oidc/tilbake?error=access_denied", None).await.0, StatusCode::FORBIDDEN);
    let (_, hoder, _) = hent(&t, "/oidc/logg-inn?til=https://ond.example", None).await;
    let til = reqwest::Url::parse(hoder[header::LOCATION].to_str().unwrap()).unwrap();
    let q: HashMap<String, String> = til.query_pairs().into_owned().collect();
    f.k.lock().unwrap().koder.insert("K1".into(), (q["code_challenge"].clone(), q["nonce"].clone()));
    let (_, hoder, _) = hent(&t, &format!("/oidc/tilbake?code=K1&state={}", q["state"]), None).await;
    assert_eq!(hoder[header::LOCATION], "/");
}

#[tokio::test]
async fn logg_ut_avslutter_okten_og_gar_via_kontakter() {
    let (t, f) = passkey_med_rettighet().await;
    let kake = innlogget(&t, &f).await;
    let (s, hoder, _) = hent(&t, "/oidc/logg-ut", Some(&kake)).await;
    assert_eq!(s, StatusCode::SEE_OTHER);
    let til = reqwest::Url::parse(hoder[header::LOCATION].to_str().unwrap()).unwrap();
    assert!(til.as_str().starts_with(&format!("{}/logout?", f.adresse)));
    let q: HashMap<String, String> = til.query_pairs().into_owned().collect();
    assert_eq!((q["client_id"].as_str(), q["post_logout_redirect_uri"].as_str()), ("bitvordr", TILBAKE));
    assert!(hoder[header::SET_COOKIE].to_str().unwrap().contains("Max-Age=0"));
    assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::UNAUTHORIZED);
    // Returen fra Kontakter etter utlogging har ingen kode og går til forsiden.
    let (s, hoder, _) = hent(&t, "/oidc/tilbake", None).await;
    assert_eq!((s, hoder[header::LOCATION].to_str().unwrap()), (StatusCode::SEE_OTHER, "/"));
}

/// Veiviseren i Kontakter kaller API-et fra sitt eget opphav.
#[tokio::test]
async fn flaten_i_kontakter_far_bruke_okten_fra_sitt_opphav_og_ingen_andre() {
    const FLATE: &str = "https://kontakter.test";
    let (_, f) = passkey_med_rettighet().await;
    let inn = Innlogging::med_flater(&f.adresse, "bitvordr", TILBAKE, RETTIGHET, &[FLATE]).unwrap();
    let t = Tilstand::bygg(Ok(Lager::Minne(Minne::default())), Levering::i_minnet(), inn);
    let kake = innlogget(&t, &f).await;

    // Forhåndsspørsmålet fra nettleseren.
    let forhaand = |opphav: &'static str| {
        let t = t.clone();
        async move {
            let req = Request::builder()
                .method("OPTIONS")
                .uri("/api/lagre")
                .header(header::ORIGIN, opphav)
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type,x-bitvordr")
                .body(Body::empty())
                .unwrap();
            let svar = app(t, Modus::Web).oneshot(req).await.unwrap();
            (svar.status(), svar.headers().clone())
        }
    };
    let (s, h) = forhaand(FLATE).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    assert_eq!(h[header::ACCESS_CONTROL_ALLOW_ORIGIN], FLATE);
    assert_eq!(h[header::ACCESS_CONTROL_ALLOW_CREDENTIALS], "true");
    assert!(h[header::ACCESS_CONTROL_ALLOW_HEADERS].to_str().unwrap().contains("x-bitvordr"));
    let (s, h) = forhaand("https://ond.test").await;
    assert_ne!(s, StatusCode::NO_CONTENT);
    assert!(!h.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));

    // Lesing og skriving fra flaten, med økten.
    let (s, h, meg) = send(&t, Kall { metode: "GET", sti: "/api/meg", kake: Some(&kake), opphav: Some(FLATE), kropp: None }).await;
    assert_eq!((s, meg["kan_skrive"].as_bool()), (StatusCode::OK, Some(true)));
    assert_eq!(h[header::ACCESS_CONTROL_ALLOW_ORIGIN], FLATE);
    assert_eq!(h[header::VARY], "Origin");
    assert_eq!(lagre(&t, Some(&kake), Some(FLATE)).await.0, StatusCode::OK);
    assert_eq!(antall(&t).await, 2);
    // Et annet opphav får verken skrive eller CORS-hoder, selv med økten.
    let (s, h, _) = send(&t, Kall { metode: "GET", sti: "/api/meg", kake: Some(&kake), opphav: Some("https://ond.test"), kropp: None }).await;
    assert_eq!(s, StatusCode::OK);
    assert!(!h.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
    assert_eq!(lagre(&t, Some(&kake), Some("https://ond.test")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(antall(&t).await, 2);
    // Utenfor api/ gis ingen CORS, heller ikke til flaten.
    let (_, h, _) = send(&t, Kall { metode: "GET", sti: "/healthz", kake: None, opphav: Some(FLATE), kropp: None }).await;
    assert!(!h.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));

    // Etter innlogging kan nettleseren sendes tilbake til flaten, men ikke til andre.
    for (til, vent) in [("https://kontakter.test/%23/tilgang/hemmeligheter", "https://kontakter.test/#/tilgang/hemmeligheter"), ("https://ond.test/", "/")] {
        let (_, hoder, _) = hent(&t, &format!("/oidc/logg-inn?til={til}"), None).await;
        let url = reqwest::Url::parse(hoder[header::LOCATION].to_str().unwrap()).unwrap();
        let q: HashMap<String, String> = url.query_pairs().into_owned().collect();
        f.k.lock().unwrap().koder.insert("K2".into(), (q["code_challenge"].clone(), q["nonce"].clone()));
        let (s, hoder, _) = hent(&t, &format!("/oidc/tilbake?code=K2&state={}", q["state"]), None).await;
        assert_eq!(s, StatusCode::SEE_OTHER);
        assert_eq!(hoder[header::LOCATION], vent);
    }
}

/// Den åpne siden sier hva en hemmelighet brukes til. Hvor verdien kommer
/// fra, hva som er bestilt, og at en verdi skal byttes, ser bare den som
/// er logget inn og har rettigheten.
#[tokio::test]
async fn kilde_bestillinger_og_bytte_vises_bare_med_rettigheten() {
    let om_en_time = (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339();
    let mappe = std::env::temp_dir().join(format!("bitvordr-innsyn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&mappe);
    for (sti, innhold) in [
        ("kontakter/gatewayapi/TOKEN-NAME.json", json!({"formal": "Sender kode på SMS.", "kilde": "gatewayapi.com", "av": "agenten", "bytt": om_en_time, "bytt_grunn": "Sto i en logg."})),
        ("nokkel/fiken/TOKEN-NAME.json", json!({"formal": "Leser kontakter.", "kilde": "fiken.no"})),
    ] {
        let fil = mappe.join(sti);
        std::fs::create_dir_all(fil.parent().unwrap()).unwrap();
        std::fs::write(fil, innhold.to_string()).unwrap();
    }
    let bygg = |f: &Falsk| {
        let inn = Innlogging::ny(&f.adresse, "bitvordr", TILBAKE, RETTIGHET).unwrap();
        Tilstand::bygg_med_register(Ok(Lager::Minne(Minne::default())), Levering::i_minnet(), inn, mappe.clone())
    };

    let (_, f) = passkey_med_rettighet().await;
    let t = bygg(&f);
    let kake = innlogget(&t, &f).await;
    assert_eq!(lagre(&t, Some(&kake), Some(OPPHAV)).await.0, StatusCode::OK);

    // Uten innlogging: formålet, og ikke noe mer fra registeret.
    let (s, h, ov) = hent(&t, "/api/oversikt", None).await;
    assert_eq!((s, ov["innsyn"].as_bool()), (StatusCode::OK, Some(false)));
    assert_eq!(h[header::CACHE_CONTROL], "no-store");
    assert_eq!(ov["par"][0]["beskrivelse"]["formal"], "Sender kode på SMS.");
    assert!(ov["venter"].as_array().unwrap().is_empty());
    let tekst = ov.to_string();
    for skjult in ["gatewayapi.com", "fiken.no", "Sto i en logg", "bytt_grunn", "agenten"] {
        assert!(!tekst.contains(skjult), "«{skjult}» vises uten innlogging");
    }

    // Med rettigheten: alt.
    let (_, _, ov) = hent(&t, "/api/oversikt", Some(&kake)).await;
    assert_eq!(ov["innsyn"], true);
    assert_eq!(ov["par"][0]["beskrivelse"]["kilde"], "gatewayapi.com");
    let venter = ov["venter"].as_array().unwrap();
    assert_eq!(venter.len(), 2, "{venter:?}");
    assert!(venter.iter().any(|v| v["hva"] == "bytt" && v["beskrivelse"]["bytt_grunn"] == "Sto i en logg."));
    assert!(venter.iter().any(|v| v["hva"] == "ny" && v["consumer"] == "nokkel"));

    // Innlogget uten rettigheten: som alle andre.
    let (_, f) = oppsett(rett("kontakter:alt", Value::Null), json!(["hwk", "user"])).await;
    let t = bygg(&f);
    let kake = innlogget(&t, &f).await;
    let (_, _, ov) = hent(&t, "/api/oversikt", Some(&kake)).await;
    assert_eq!(ov["innsyn"], false);
    assert!(ov["venter"].as_array().unwrap().is_empty());
    std::fs::remove_dir_all(mappe).unwrap();
}
