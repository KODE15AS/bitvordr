//! API-et. Ingen svar inneholder en hemmelig verdi.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use rand::Rng;
use rand::distributions::Alphanumeric;
use rand::rngs::OsRng;
use serde::Deserialize;
use serde_json::json;
use zeroize::Zeroizing;

use crate::navn::{Navn, Type};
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

pub async fn modus_les(State(t): State<Tilstand>) -> Response {
    modus(&t, "les").await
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
    match t.liste().await {
        Ok(l) => Json(oversikt::lag(&l)).into_response(),
        Err(e) => ikke_koblet(e),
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
pub async fn lagre(State(t): State<Tilstand>, headers: HeaderMap, Json(inn): Json<Lagre>) -> Response {
    // Et skjema på en annen side kan ikke sette egne headere uten CORS.
    if headers.get("x-bitvordr").map(|v| v.as_bytes()) != Some(b"1") {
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
    tracing::info!("Lagret {hemmelig}.");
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
        tracing::info!("Lagret {lesbart}.");
        lagret.push(lesbart.to_string());
    }

    Json(json!({ "lagret": lagret, "generert": skal_generere })).into_response()
}
