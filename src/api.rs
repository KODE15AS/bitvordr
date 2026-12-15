//! API-et. Ingen svar inneholder en hemmelig verdi.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::{Extension, Json};
use axum::response::{IntoResponse, Response};
use rand::Rng;
use rand::distributions::Alphanumeric;
use rand::rngs::OsRng;
use serde::Deserialize;
use serde_json::json;
use zeroize::Zeroizing;

use crate::innlogging::Person;
use crate::levering::{HELSER, Omstart, Ordre, Utfall};
use crate::navn::{Navn, Type};
use crate::oversikt::Leveringsstatus;
use crate::{Tilstand, oversikt};

/// Lengden på genererte verdier (A–Z, a–z, 0–9: om lag 238 bit).
pub const GENERERT_LENGDE: usize = 40;
const LESBAR_MAKS: usize = 500;
const VERDI_MAKS: usize = 25_000;

/// Drengir som mange andre står på. En omstart av dem merkes i hele
/// flåten, så den må bekreftes med drengens navn. `KRITISKE_DRENGIR`
/// (kommadelt) erstatter listen.
const KRITISKE: &str = "postgres,mariadb,rutr-gateway,kontakter";

pub fn kritiske() -> &'static [String] {
    static LISTE: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        let tekst = std::env::var("KRITISKE_DRENGIR").unwrap_or_else(|_| KRITISKE.into());
        tekst.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    });
    &LISTE
}

fn feil(status: StatusCode, melding: impl Into<String>) -> Response {
    (status, Json(json!({ "feil": melding.into() }))).into_response()
}

fn ikke_koblet(e: String) -> Response {
    tracing::warn!("{e}");
    feil(StatusCode::SERVICE_UNAVAILABLE, "Bitwarden svarer ikke. Prøv igjen om litt.")
}

pub async fn healthz() -> &'static str {
    "Bitvordr lever."
}

async fn modus(t: &Tilstand, modus: &str) -> Response {
    let (lager, koblet) = match t.lager().await {
        Ok(l) => (l.beskrivelse(), true),
        Err(_) => ("Bitwarden Secrets Manager", false),
    };
    Json(json!({ "modus": modus, "lager": lager, "koblet": koblet, "kritiske": kritiske() })).into_response()
}

pub async fn modus_web(State(t): State<Tilstand>) -> Response {
    modus(&t, "web").await
}

pub async fn modus_full(State(t): State<Tilstand>) -> Response {
    modus(&t, "full").await
}

pub async fn struktur(State(t): State<Tilstand>) -> Response {
    match t.liste().await {
        Ok(l) => Json(oversikt::struktur(&l)).into_response(),
        Err(e) => ikke_koblet(e),
    }
}

/// Prøveutgaven: alt fra registeret.
pub async fn oversikt(State(t): State<Tilstand>) -> Response {
    oversikt_for(&t, true).await
}

/// Den åpne siden: alle ser parene og hva de brukes til. Kilden, det som
/// venter og ønsker om bytte vises bare for den som er logget inn og har
/// rettigheten.
pub async fn oversikt_web(State(t): State<Tilstand>, hoder: HeaderMap) -> Response {
    let innsyn = t.inn().person(&hoder, false).await.is_some_and(|p| p.har_rettighet);
    oversikt_for(&t, innsyn).await
}

async fn oversikt_for(t: &Tilstand, innsyn: bool) -> Response {
    let liste = match t.liste().await {
        Ok(l) => l,
        Err(e) => return ikke_koblet(e),
    };
    let mut ov = oversikt::lag(&liste);
    let data = t.levering().data();
    for p in &mut ov.par {
        let prefiks = format!("{}/{}/{}>", p.consumer, p.service, p.lesbar_type);
        let nyeste = p.nyeste_ider();
        let mut til: Vec<&str> = data
            .levert
            .keys()
            .chain(data.feilet.keys())
            .filter_map(|k| k.strip_prefix(&prefiks))
            .chain(data.ordrer.iter().filter(|o| o.nokkel().starts_with(&prefiks)).map(|o| o.til.as_str()))
            .collect();
        til.sort();
        til.dedup();
        for mottaker in til {
            let n = format!("{prefiks}{mottaker}");
            let levert = data.levert.get(&n);
            let gjeldende = levert.is_some_and(|l| nyeste.iter().all(|id| l.ider.contains(id)));
            let helse = levert.and_then(|l| l.omstart.as_ref()).map(|o| o.helse.clone());
            let status = if data.ordrer.iter().any(|o| o.nokkel() == n) {
                Leveringsstatus { til: mottaker.into(), tilstand: "i_ko", tid: levert.map(|l| l.tid), gjeldende, melding: None, helse }
            } else if let Some(f) = data.feilet.get(&n) {
                Leveringsstatus { til: mottaker.into(), tilstand: "feilet", tid: Some(f.tid), gjeldende: false, melding: Some(f.melding.clone()), helse: None }
            } else {
                Leveringsstatus { til: mottaker.into(), tilstand: "levert", tid: levert.map(|l| l.tid), gjeldende, melding: None, helse }
            };
            p.leveringer.push(status);
        }
    }
    oversikt::med_register(&mut ov, &t.register());
    if !innsyn {
        oversikt::uten_innsyn(&mut ov);
    }
    ([(header::CACHE_CONTROL, "no-store")], Json(ov)).into_response()
}

/// Hvem som gjorde det, til loggen. Uten person er det prøveutgaven.
fn av(person: &Option<Extension<Person>>) -> String {
    match person {
        Some(Extension(p)) => format!(" av person {} ({})", p.id, p.navn),
        None => String::new(),
    }
}

fn har_header(headers: &HeaderMap) -> bool {
    // Et skjema på en annen side kan ikke sette egne headere uten CORS.
    headers.get("x-bitvordr").map(|v| v.as_bytes()) == Some(b"1")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lever {
    pub consumer: String,
    pub service: String,
    pub par: String,
    /// Drengen filene skrives til. Mangler den, er det `consumer`.
    #[serde(default)]
    pub til: Option<String>,
    /// Start containerne som leser filene på nytt, og sjekk at de blir friske.
    #[serde(default)]
    pub omstart: bool,
    /// Navnet på drengen, skrevet inn for å bekrefte omstart av en kritisk drengr.
    #[serde(default)]
    pub bekreft: Option<String>,
}

/// Bestiller levering av et helt par. Verdiene går aldri gjennom dette kallet.
pub async fn lever(
    State(t): State<Tilstand>,
    person: Option<Extension<Person>>,
    headers: HeaderMap,
    Json(inn): Json<Lever>,
) -> Response {
    if !har_header(&headers) {
        return feil(StatusCode::FORBIDDEN, "Mangler headeren X-Bitvordr.");
    }
    let typ = match Type::fra_str(&inn.par) {
        Some(t) if t.er_lesbar() => t,
        _ => return feil(StatusCode::BAD_REQUEST, format!("Ukjent par: «{}».", inn.par)),
    };
    let lesbart = match Navn::ny(&inn.consumer, &inn.service, typ) {
        Ok(n) => n,
        Err(e) => return feil(StatusCode::BAD_REQUEST, e),
    };
    let til = match inn.til.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(til) => til,
        None if lesbart.consumer == "shared" => {
            return feil(StatusCode::BAD_REQUEST, "Velg drengen en delt hemmelighet skal leveres til.");
        }
        None => lesbart.consumer.clone(),
    };
    if Navn::ny(&til, &lesbart.service, typ).is_err() {
        return feil(StatusCode::BAD_REQUEST, format!("Ugyldig drengr: «{til}»."));
    }
    if til != lesbart.consumer && lesbart.consumer != "shared" {
        return feil(StatusCode::BAD_REQUEST, "Bare delte hemmeligheter kan leveres til en annen drengr.");
    }
    if inn.omstart && kritiske().contains(&til) && inn.bekreft.as_deref().map(str::trim) != Some(til.as_str()) {
        return (
            StatusCode::CONFLICT,
            Json(json!({
                "feil": format!("{til} er en kritisk drengr. Skriv navnet for å bekrefte at den skal startes på nytt."),
                "kritisk": true,
            })),
        )
            .into_response();
    }
    let liste = match t.liste().await {
        Ok(l) => l,
        Err(e) => return ikke_koblet(e),
    };
    let finnes = |n: &Navn| liste.iter().any(|o| o.navn == n.to_string());
    for n in [&lesbart, &lesbart.makker()] {
        if !finnes(n) {
            return feil(StatusCode::BAD_REQUEST, format!("Ufullstendig par: mangler {}.", n.typ));
        }
    }
    match t.levering().bestill(&lesbart.consumer, &lesbart.service, typ.som_str(), &til, inn.omstart) {
        Ok(o) => {
            let med = if o.omstart { " med omstart" } else { "" };
            tracing::info!("Levering{med} bestilt{}: {lesbart} til {til}.", av(&person));
            Json(json!({ "ordre": o.id, "til": o.til, "omstart": o.omstart })).into_response()
        }
        Err(e) => {
            tracing::error!("{e}");
            feil(StatusCode::INTERNAL_SERVER_ERROR, "Bestillingen ble ikke lagret.")
        }
    }
}

#[derive(Deserialize)]
pub struct Vent {
    #[serde(default)]
    pub vent: u64,
}

/// Bare på leveringssocketen: ordrene med verdiene. Venter høyst
/// `vent` sekunder (høyst 30) når køen er tom.
pub async fn leverer_ordrer(State(t): State<Tilstand>, Query(q): Query<Vent>) -> Response {
    t.levering().vent(std::time::Duration::from_secs(q.vent.min(30))).await;
    let ordrer = t.levering().ordrer();
    if ordrer.is_empty() {
        return Json(json!({ "ordrer": [] })).into_response();
    }
    let lager = match t.lager().await {
        Ok(l) => l,
        Err(e) => return ikke_koblet(e),
    };
    t.glem_liste().await;
    let liste = match t.liste().await {
        Ok(l) => l,
        Err(e) => return ikke_koblet(e),
    };
    let ov = oversikt::lag(&liste);
    let mut ut = Vec::new();
    for o in ordrer {
        let par = ov.par.iter().find(|p| p.consumer == o.consumer && p.service == o.service && p.lesbar_type == o.par);
        let Some(par) = par.filter(|p| p.lesbar.is_some() && p.hemmelig.is_some()) else {
            let _ = t.levering().kvitter(o.id, false, Some("Paret er ikke helt i Bitwarden.".into()), vec![], None);
            continue;
        };
        let ider = par.nyeste_ider();
        let verdier = match lager.verdier(ider.clone()).await {
            Ok(v) => v,
            Err(e) => return ikke_koblet(e),
        };
        let fil = |side: &oversikt::Side, typ: &str| {
            verdier.iter().find(|(id, _)| *id == side.id).map(|(_, v)| json!({ "sti": format!("{}/{typ}", o.service), "verdi": v.as_str() }))
        };
        let filer: Vec<_> = [
            fil(par.lesbar.as_ref().unwrap(), par.lesbar_type),
            fil(par.hemmelig.as_ref().unwrap(), par.hemmelig_type),
        ]
        .into_iter()
        .flatten()
        .collect();
        if filer.len() != 2 {
            let _ = t.levering().kvitter(o.id, false, Some("Bitwarden ga ikke begge verdiene.".into()), vec![], None);
            continue;
        }
        ut.push(json!({
            "id": o.id, "til": o.til, "navn": format!("{}/{}/{}", o.consumer, o.service, o.par),
            "filer": filer, "ider": ider, "omstart": o.omstart,
        }));
    }
    Json(json!({ "ordrer": ut })).into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kvittering {
    pub id: uuid::Uuid,
    pub ok: bool,
    #[serde(default)]
    pub melding: Option<String>,
    #[serde(default)]
    pub ider: Vec<uuid::Uuid>,
    #[serde(default)]
    pub omstart: Option<Omstart>,
}

pub async fn leverer_kvitter(State(t): State<Tilstand>, Json(k): Json<Kvittering>) -> Response {
    if k.omstart.as_ref().is_some_and(|o| !HELSER.contains(&o.helse.as_str())) {
        return feil(StatusCode::BAD_REQUEST, "Ukjent helse.");
    }
    // Det som lå hos drengen før denne ordren. Trengs når den forrige verdien er satt tilbake.
    let forrige = t.levering().ordre(k.id).and_then(|o| t.levering().levert(&o));
    let rullet = !k.ok && k.omstart.as_ref().is_some_and(|o| o.helse == "rullet_tilbake");
    match t.levering().kvitter(k.id, k.ok, k.melding.clone(), k.ider, k.omstart.clone()) {
        Ok(o) => {
            let navn = format!("{}/{}/{}", o.consumer, o.service, o.par);
            let helse = k.omstart.as_ref().map(|x| format!(" ({})", x.helse)).unwrap_or_default();
            if k.ok {
                tracing::info!("Levert: {navn} til {}{helse}.", o.til);
            } else {
                tracing::warn!("Levering feilet: {navn} til {}{helse}: {}", o.til, k.melding.clone().unwrap_or_default());
            }
            if rullet {
                rull_tilbake(&t, &o, forrige.map(|l| l.ider), k.melding, k.omstart).await;
            }
            Json(json!({ "ok": true })).into_response()
        }
        Err(e) => feil(StatusCode::BAD_REQUEST, e),
    }
}

/// Leveringsskriptet har satt den forrige verdien tilbake hos drengen.
/// Da skal den forrige også gjelde i lageret: den legges inn på nytt som
/// nyeste oppføring (ingenting overskrives), og det som ligger hos
/// drengen, er igjen det som gjelder. Delte hemmeligheter røres ikke:
/// de andre mottakerne kan ha tatt den nye verdien i bruk.
async fn rull_tilbake(t: &Tilstand, o: &Ordre, forrige: Option<Vec<uuid::Uuid>>, melding: Option<String>, omstart: Option<Omstart>) {
    let navn = format!("{}/{}/{}", o.consumer, o.service, o.par);
    let grunn = melding.unwrap_or_else(|| "Drengen ble ikke frisk med den nye verdien.".into());
    let ferdig = |tekst: String| {
        t.levering().sett_utfall(o.id, Utfall { ok: false, melding: Some(format!("{grunn} {tekst}")), omstart: omstart.clone() });
    };
    if o.consumer == "shared" {
        return ferdig("Den forrige verdien er satt tilbake hos denne drengen. Bitwarden har fortsatt den nye som nyeste.".into());
    }
    let svar = async {
        let forrige = forrige.ok_or("ukjent hva som lå hos drengen")?;
        let lager = t.lager().await?;
        t.glem_liste().await;
        let liste = t.liste().await?;
        let nyeste = finn_par(&liste, o).map(|p| p.nyeste_ider()).unwrap_or_default();
        for id in forrige.iter().filter(|id| !nyeste.contains(id)) {
            let oppforing = liste.iter().find(|x| x.id == *id).ok_or("den forrige oppføringen finnes ikke lenger")?;
            let navn = Navn::tolk(&oppforing.navn)?;
            let (_, verdi) = lager.verdier(vec![*id]).await?.into_iter().next().ok_or("Bitwarden ga ikke den forrige verdien")?;
            lager.lag(&navn, verdi).await?;
        }
        t.glem_liste().await;
        let liste = t.liste().await?;
        let ider = finn_par(&liste, o).map(|p| p.nyeste_ider()).ok_or("paret finnes ikke")?;
        let helse = Omstart { containere: omstart.as_ref().map(|x| x.containere.clone()).unwrap_or_default(), helse: "rullet_tilbake".into() };
        t.levering().sett_levert(o, ider, Some(helse))
    };
    let svar: Result<(), String> = svar.await;
    match svar {
        Ok(()) => {
            tracing::warn!("Rullet tilbake: {navn} hos {}. Den forrige verdien gjelder igjen.", o.til);
            ferdig("Den forrige verdien er satt tilbake og gjelder igjen.".into());
        }
        Err(e) => {
            tracing::error!("Rullet tilbake hos {}, men ikke i lageret: {navn}: {e}", o.til);
            ferdig("Den forrige verdien er satt tilbake hos drengen, men Bitwarden har fortsatt den nye som nyeste.".into());
        }
    }
}

fn finn_par(liste: &[crate::lager::Oppforing], o: &Ordre) -> Option<oversikt::Par> {
    oversikt::lag(liste).par.into_iter().find(|p| p.consumer == o.consumer && p.service == o.service && p.lesbar_type == o.par)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Steg {
    pub id: uuid::Uuid,
    pub steg: String,
    #[serde(default)]
    pub containere: Vec<String>,
}

/// Bare på leveringssocketen: hvor langt skriptet er kommet med en ordre.
pub async fn leverer_steg(State(t): State<Tilstand>, Json(s): Json<Steg>) -> Response {
    match t.levering().steg(s.id, &s.steg, s.containere) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => feil(StatusCode::BAD_REQUEST, e),
    }
}

/// Hvor langt en bestilt levering er kommet. Uten verdier, som oversikten.
pub async fn ordre(State(t): State<Tilstand>, Path(id): Path<uuid::Uuid>) -> Response {
    match t.levering().fremdrift(id) {
        Some(f) => ([(axum::http::header::CACHE_CONTROL, "no-store")], Json(f)).into_response(),
        None => feil(StatusCode::NOT_FOUND, "Ukjent ordre."),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Angre {
    pub consumer: String,
    pub service: String,
    pub par: String,
    /// Typene som skal tilbake til forrige versjon, for eksempel `["PASS"]`.
    pub sider: Vec<String>,
}

/// Angrer et bytte: den nest nyeste versjonen legges inn på nytt som
/// nyeste. Ingenting overskrives eller slettes. Levering bestilles for seg.
pub async fn angre(
    State(t): State<Tilstand>,
    person: Option<Extension<Person>>,
    headers: HeaderMap,
    Json(inn): Json<Angre>,
) -> Response {
    if !har_header(&headers) {
        return feil(StatusCode::FORBIDDEN, "Mangler headeren X-Bitvordr.");
    }
    let typ = match Type::fra_str(&inn.par) {
        Some(t) if t.er_lesbar() => t,
        _ => return feil(StatusCode::BAD_REQUEST, format!("Ukjent par: «{}».", inn.par)),
    };
    let lesbart = match Navn::ny(inn.consumer.trim(), inn.service.trim(), typ) {
        Ok(n) => n,
        Err(e) => return feil(StatusCode::BAD_REQUEST, e),
    };
    let mut navn = Vec::new();
    for side in &inn.sider {
        match Type::fra_str(side) {
            Some(s) if s == typ => navn.push(lesbart.clone()),
            Some(s) if s == typ.makker() => navn.push(lesbart.makker()),
            _ => return feil(StatusCode::BAD_REQUEST, format!("{side} hører ikke til paret.")),
        }
    }
    navn.sort();
    navn.dedup();
    if navn.is_empty() {
        return feil(StatusCode::BAD_REQUEST, "Velg hva som skal angres.");
    }
    let lager = match t.lager().await {
        Ok(l) => l,
        Err(e) => return ikke_koblet(e),
    };
    t.glem_liste().await;
    let liste = match t.liste().await {
        Ok(l) => l,
        Err(e) => return ikke_koblet(e),
    };
    // Finn den nest nyeste av hver før noe lagres, så det blir alt eller ingenting.
    let mut forrige = Vec::new();
    for n in &navn {
        let mut versjoner: Vec<_> = liste.iter().filter(|o| o.navn == n.to_string()).collect();
        versjoner.sort_by_key(|o| std::cmp::Reverse(o.opprettet));
        match versjoner.get(1) {
            Some(o) => forrige.push((n.clone(), o.id)),
            None => return feil(StatusCode::BAD_REQUEST, format!("{n} har ingen tidligere versjon å gå tilbake til.")),
        }
    }
    let mut lagret = Vec::new();
    for (n, id) in forrige {
        let verdi = match lager.verdier(vec![id]).await {
            Ok(v) => v.into_iter().next().map(|(_, v)| v),
            Err(e) => return ikke_koblet(e),
        };
        let Some(verdi) = verdi else {
            return feil(StatusCode::BAD_GATEWAY, format!("Bitwarden ga ikke den forrige versjonen av {n}."));
        };
        let svar = lager.lag(&n, verdi).await;
        t.glem_liste().await;
        if let Err(e) = svar {
            tracing::warn!("{e}");
            return feil(StatusCode::BAD_GATEWAY, format!("Bitwarden lagret ikke {n}."));
        }
        tracing::info!("Angret: forrige versjon av {n} gjelder igjen{}.", av(&person));
        lagret.push(n.to_string());
    }
    Json(json!({ "lagret": lagret })).into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lagre {
    pub consumer: String,
    pub service: String,
    /// Parets lesbare type, for eksempel `USER`.
    pub par: String,
    /// Ny lesbar verdi. Mangler den, gjelder den som ligger der.
    #[serde(default)]
    pub lesbar: Option<String>,
    #[serde(default)]
    pub verdi: Option<Zeroizing<String>>,
    #[serde(default)]
    pub generer: bool,
}

fn generer() -> Zeroizing<String> {
    Zeroizing::new(OsRng.sample_iter(&Alphanumeric).take(GENERERT_LENGDE).map(char::from).collect())
}

/// Lagrer den hemmelige verdien og, når den er med, den lesbare.
/// Det lages alltid nye oppføringer. Ingenting overskrives.
pub async fn lagre(
    State(t): State<Tilstand>,
    person: Option<Extension<Person>>,
    headers: HeaderMap,
    Json(inn): Json<Lagre>,
) -> Response {
    if !har_header(&headers) {
        return feil(StatusCode::FORBIDDEN, "Mangler headeren X-Bitvordr.");
    }
    let Lagre { consumer, service, par, lesbar, verdi, generer: skal_generere } = inn;

    let typ = match Type::fra_str(&par) {
        Some(t) if t.er_lesbar() => t,
        _ => return feil(StatusCode::BAD_REQUEST, format!("Ukjent par: «{par}».")),
    };
    let lesbart = match Navn::ny(consumer.trim(), service.trim(), typ) {
        Ok(n) => n,
        Err(e) => return feil(StatusCode::BAD_REQUEST, e),
    };
    let hemmelig = lesbart.makker();

    let lesbar = lesbar.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(l) = &lesbar {
        if l.len() > LESBAR_MAKS || l.contains(['\n', '\r']) {
            return feil(StatusCode::BAD_REQUEST, format!("{} må være én linje på høyst {LESBAR_MAKS} tegn.", lesbart.typ));
        }
    }

    let verdi = verdi.filter(|v| !v.trim().is_empty());
    let verdi = match (verdi, skal_generere) {
        (Some(_), true) => return feil(StatusCode::BAD_REQUEST, "Lim inn verdien eller generer den, ikke begge."),
        (None, true) if hemmelig.typ == Type::KeyFile => {
            return feil(StatusCode::BAD_REQUEST, "En nøkkelfil kan ikke genereres. Lim inn innholdet.");
        }
        (None, true) => generer(),
        (None, false) => return feil(StatusCode::BAD_REQUEST, "Lim inn verdien."),
        (Some(v), false) if hemmelig.typ == Type::KeyFile => v,
        (Some(v), false) => Zeroizing::new(v.trim().to_string()),
    };
    if verdi.len() > VERDI_MAKS {
        return feil(StatusCode::BAD_REQUEST, format!("Verdien er lengre enn {VERDI_MAKS} tegn."));
    }

    let lager = match t.lager().await {
        Ok(l) => l,
        Err(e) => return ikke_koblet(e),
    };

    if lesbar.is_none() {
        let finnes = match t.liste().await {
            Ok(l) => l.iter().any(|o| o.navn == lesbart.to_string()),
            Err(e) => return ikke_koblet(e),
        };
        if !finnes {
            return feil(StatusCode::BAD_REQUEST, format!("Ufullstendig par: mangler {}.", lesbart.typ));
        }
    }

    let mut lagret = Vec::new();
    let svar = lager.lag(&hemmelig, verdi).await;
    t.glem_liste().await;
    if let Err(e) = svar {
        tracing::warn!("{e}");
        return feil(StatusCode::BAD_GATEWAY, format!("Bitwarden lagret ikke {hemmelig}."));
    }
    tracing::info!("Lagret {hemmelig}{}.", av(&person));
    lagret.push(hemmelig.to_string());

    if let Some(l) = lesbar {
        let svar = lager.lag(&lesbart, Zeroizing::new(l)).await;
        t.glem_liste().await;
        if let Err(e) = svar {
            tracing::warn!("{e}");
            return feil(
                StatusCode::BAD_GATEWAY,
                format!("{hemmelig} er lagret, men ikke {lesbart}. Lagre {} på nytt.", lesbart.typ),
            );
        }
        tracing::info!("Lagret {lesbart}{}.", av(&person));
        lagret.push(lesbart.to_string());
    }

    Json(json!({ "lagret": lagret, "generert": skal_generere })).into_response()
}
