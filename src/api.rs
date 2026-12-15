//! API-et. Ingen svar inneholder en hemmelig verdi.

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use axum::response::{IntoResponse, Response};
use rand::Rng;
use rand::distributions::Alphanumeric;
use rand::rngs::OsRng;
use serde::Deserialize;
use serde_json::json;
use zeroize::Zeroizing;

use crate::innlogging::Person;
use crate::navn::{Navn, Type};
use crate::oversikt::Leveringsstatus;
use crate::{Tilstand, oversikt};

/// Lengden på genererte verdier (A–Z, a–z, 0–9: om lag 238 bit).
pub const GENERERT_LENGDE: usize = 40;
const LESBAR_MAKS: usize = 500;
const VERDI_MAKS: usize = 25_000;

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
    Json(json!({ "modus": modus, "lager": lager, "koblet": koblet })).into_response()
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

pub async fn oversikt(State(t): State<Tilstand>) -> Response {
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
            let status = if data.ordrer.iter().any(|o| o.nokkel() == n) {
                Leveringsstatus { til: mottaker.into(), tilstand: "i_ko", tid: levert.map(|l| l.tid), gjeldende, melding: None }
            } else if let Some(f) = data.feilet.get(&n) {
                Leveringsstatus { til: mottaker.into(), tilstand: "feilet", tid: Some(f.tid), gjeldende: false, melding: Some(f.melding.clone()) }
            } else {
                Leveringsstatus { til: mottaker.into(), tilstand: "levert", tid: levert.map(|l| l.tid), gjeldende, melding: None }
            };
            p.leveringer.push(status);
        }
    }
    Json(ov).into_response()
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
    match t.levering().bestill(&lesbart.consumer, &lesbart.service, typ.som_str(), &til) {
        Ok(o) => {
            tracing::info!("Levering bestilt{}: {lesbart} til {til}.", av(&person));
            Json(json!({ "ordre": o.id, "til": o.til })).into_response()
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
            let _ = t.levering().kvitter(o.id, false, Some("Paret er ikke helt i Bitwarden.".into()), vec![]);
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
            let _ = t.levering().kvitter(o.id, false, Some("Bitwarden ga ikke begge verdiene.".into()), vec![]);
            continue;
        }
        ut.push(json!({ "id": o.id, "til": o.til, "navn": format!("{}/{}/{}", o.consumer, o.service, o.par), "filer": filer, "ider": ider }));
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
}

pub async fn leverer_kvitter(State(t): State<Tilstand>, Json(k): Json<Kvittering>) -> Response {
    match t.levering().kvitter(k.id, k.ok, k.melding.clone(), k.ider) {
        Ok(o) => {
            let navn = format!("{}/{}/{}", o.consumer, o.service, o.par);
            if k.ok {
                tracing::info!("Levert: {navn} til {}.", o.til);
            } else {
                tracing::warn!("Levering feilet: {navn} til {}: {}", o.til, k.melding.unwrap_or_default());
            }
            Json(json!({ "ok": true })).into_response()
        }
        Err(e) => feil(StatusCode::BAD_REQUEST, e),
    }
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
