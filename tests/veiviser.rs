//! Det veiviseren bygger på: omstart og helse, automatisk tilbakerulling,
//! angring, bekreftelse for kritiske drengir, og registeret med det som
//! venter. Alt mot prøvelageret, uten innlogging (`Modus::Full`).

use axum::body::Body;
use axum::http::{Request, StatusCode};
use bitvordr::innlogging::Innlogging;
use bitvordr::lager::{Lager, Minne};
use bitvordr::levering::Levering;
use bitvordr::{Modus, Tilstand, app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const GAMMEL: &str = "gammel-verdi-som-virker";
const NY: &str = "ny-verdi-som-ikke-virker";

async fn kall(t: &Tilstand, modus: Modus, metode: &str, sti: &str, kropp: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(metode).uri(sti);
    let body = match kropp {
        Some(k) => {
            req = req.header("content-type", "application/json").header("x-bitvordr", "1");
            Body::from(k.to_string())
        }
        None => Body::empty(),
    };
    let svar = app(t.clone(), modus).oneshot(req.body(body).unwrap()).await.unwrap();
    let status = svar.status();
    let b = svar.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

async fn post(t: &Tilstand, sti: &str, kropp: Value) -> (StatusCode, Value) {
    kall(t, Modus::Full, "POST", sti, Some(kropp)).await
}

async fn socket(t: &Tilstand, sti: &str, kropp: Value) -> StatusCode {
    kall(t, Modus::Leverer, "POST", sti, Some(kropp)).await.0
}

fn par(consumer: &str) -> Value {
    json!({"consumer": consumer, "service": "postgres", "par": "USER"})
}

fn med(mut v: Value, ekstra: Value) -> Value {
    v.as_object_mut().unwrap().extend(ekstra.as_object().unwrap().clone());
    v
}

async fn med_par(consumer: &str) -> Tilstand {
    let t = Tilstand::ny(Ok(Lager::Minne(Minne::default())));
    let k = med(par(consumer), json!({"lesbar": consumer, "verdi": GAMMEL}));
    assert_eq!(post(&t, "/api/lagre", k).await.0, StatusCode::OK);
    t
}

async fn nyeste(t: &Tilstand, navn: &str) -> Option<String> {
    match t.lager().await.unwrap().as_ref() {
        Lager::Minne(m) => m.nyeste_verdi(navn),
        Lager::Bitwarden(_) => unreachable!(),
    }
}

async fn antall(t: &Tilstand) -> usize {
    match t.lager().await.unwrap().as_ref() {
        Lager::Minne(m) => m.antall(),
        Lager::Bitwarden(_) => unreachable!(),
    }
}

/// Leveringsskriptet henter den ene ordren i køen.
async fn hent_ordre(t: &Tilstand) -> Value {
    let (s, ordrer) = kall(t, Modus::Leverer, "GET", "/lever/ordrer", None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(ordrer["ordrer"].as_array().unwrap().len(), 1);
    ordrer["ordrer"][0].clone()
}

async fn levering(t: &Tilstand) -> Value {
    let (_, ov) = kall(t, Modus::Full, "GET", "/api/oversikt", None).await;
    ov["par"][0]["leveringer"][0].clone()
}

#[tokio::test]
async fn omstart_folger_ordren_og_flaten_ser_fremdriften() {
    let t = med_par("nokkel").await;
    let (s, svar) = post(&t, "/api/lever", med(par("nokkel"), json!({"omstart": true}))).await;
    assert_eq!(s, StatusCode::OK, "{svar}");
    assert_eq!(svar["omstart"], true);
    let sti = format!("/api/ordre/{}", svar["ordre"].as_str().unwrap());
    // Fremdriften er åpen som oversikten, og har ingen verdier.
    let (s, f) = kall(&t, Modus::Web, "GET", &sti, None).await;
    assert_eq!((s, f["steg"].as_str()), (StatusCode::OK, Some("ko")));

    let o = hent_ordre(&t).await;
    assert_eq!(o["omstart"], true);
    assert_eq!(socket(&t, "/lever/steg", json!({"id": o["id"], "steg": "helse", "containere": ["nokkel"]})).await, StatusCode::OK);
    assert_eq!(socket(&t, "/lever/steg", json!({"id": o["id"], "steg": "ukjent"})).await, StatusCode::BAD_REQUEST);
    let (_, f) = kall(&t, Modus::Web, "GET", &sti, None).await;
    assert_eq!((f["steg"].as_str(), f["containere"][0].as_str()), (Some("helse"), Some("nokkel")));

    let k = json!({"id": o["id"], "ok": true, "ider": o["ider"], "omstart": {"containere": ["nokkel"], "helse": "frisk"}});
    assert_eq!(socket(&t, "/lever/kvitter", k).await, StatusCode::OK);
    let (_, f) = kall(&t, Modus::Web, "GET", &sti, None).await;
    assert_eq!(f["steg"], "ferdig");
    assert_eq!((f["utfall"]["ok"].as_bool(), f["utfall"]["omstart"]["helse"].as_str()), (Some(true), Some("frisk")));
    assert!(!f.to_string().contains(GAMMEL));
    let l = levering(&t).await;
    assert_eq!((l["tilstand"].as_str(), l["gjeldende"].as_bool(), l["helse"].as_str()), (Some("levert"), Some(true), Some("frisk")));

    assert_eq!(kall(&t, Modus::Web, "GET", "/api/ordre/00000000-0000-4000-8000-000000000000", None).await.0, StatusCode::NOT_FOUND);
    // En helse skriptet ikke kan ha funnet på, avvises.
    let (_, svar) = post(&t, "/api/lever", par("nokkel")).await;
    let k = json!({"id": svar["ordre"], "ok": true, "ider": [], "omstart": {"containere": [], "helse": "kanskje"}});
    assert_eq!(socket(&t, "/lever/kvitter", k).await, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn ordre_uten_omstart_far_omstart_nar_samme_levering_bestilles_med() {
    let t = med_par("nokkel").await;
    let (_, a) = post(&t, "/api/lever", par("nokkel")).await;
    assert_eq!(a["omstart"], false);
    let (_, b) = post(&t, "/api/lever", med(par("nokkel"), json!({"omstart": true}))).await;
    assert_eq!((a["ordre"].clone(), b["omstart"].as_bool()), (b["ordre"].clone(), Some(true)));
    assert_eq!(hent_ordre(&t).await["omstart"], true);
}

#[tokio::test]
async fn kritisk_drengr_startes_bare_pa_nytt_med_navnet_som_bekreftelse() {
    let t = med_par("postgres").await;
    let omstart = med(par("postgres"), json!({"omstart": true}));
    let (s, svar) = post(&t, "/api/lever", omstart.clone()).await;
    assert_eq!((s, svar["kritisk"].as_bool()), (StatusCode::CONFLICT, Some(true)));
    let (s, _) = post(&t, "/api/lever", med(omstart.clone(), json!({"bekreft": "mariadb"}))).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert!(t.levering().ordrer().is_empty());
    // Uten omstart er det bare filer, som før.
    assert_eq!(post(&t, "/api/lever", par("postgres")).await.0, StatusCode::OK);
    assert_eq!(hent_ordre(&t).await["omstart"], false);
    let (s, svar) = post(&t, "/api/lever", med(omstart, json!({"bekreft": " postgres "}))).await;
    assert_eq!((s, svar["omstart"].as_bool()), (StatusCode::OK, Some(true)));
    let (_, m) = kall(&t, Modus::Full, "GET", "/api/modus", None).await;
    assert!(m["kritiske"].as_array().unwrap().contains(&json!("postgres")));
    // En vanlig drengr trenger ingen bekreftelse.
    let v = med_par("nokkel").await;
    assert_eq!(post(&v, "/api/lever", med(par("nokkel"), json!({"omstart": true}))).await.0, StatusCode::OK);
}

/// Leverer den første verdien, bytter til en ny og bestiller den med omstart.
async fn byttet(consumer: &str) -> (Tilstand, Value) {
    let t = med_par(consumer).await;
    post(&t, "/api/lever", par(consumer)).await;
    let o = hent_ordre(&t).await;
    assert_eq!(socket(&t, "/lever/kvitter", json!({"id": o["id"], "ok": true, "ider": o["ider"]})).await, StatusCode::OK);
    assert_eq!(post(&t, "/api/lagre", med(par(consumer), json!({"verdi": NY}))).await.0, StatusCode::OK);
    let (s, _) = post(&t, "/api/lever", med(par(consumer), json!({"omstart": true}))).await;
    assert_eq!(s, StatusCode::OK);
    let o = hent_ordre(&t).await;
    assert!(o["filer"].as_array().unwrap().iter().any(|f| f["verdi"] == NY));
    (t, o)
}

#[tokio::test]
async fn blir_ikke_drengen_frisk_gjelder_den_forrige_verdien_igjen() {
    let (t, o) = byttet("nokkel").await;
    assert_eq!(nyeste(&t, "nokkel/postgres/PASS").await.as_deref(), Some(NY));
    assert_eq!(levering(&t).await["gjeldende"], false);
    let for_ = antall(&t).await;

    let k = json!({
        "id": o["id"], "ok": false, "melding": "Nokkel ble ikke frisk med den nye verdien.",
        "omstart": {"containere": ["nokkel"], "helse": "rullet_tilbake"},
    });
    assert_eq!(socket(&t, "/lever/kvitter", k).await, StatusCode::OK);

    // Den forrige verdien er lagt inn på nytt som nyeste. Ingenting er overskrevet.
    assert_eq!(nyeste(&t, "nokkel/postgres/PASS").await.as_deref(), Some(GAMMEL));
    assert_eq!(antall(&t).await, for_ + 1);
    // Brukernavnet ble ikke byttet, så det er ikke lagt inn en gang til.
    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    assert_eq!(ov["par"][0]["lesbar"]["versjoner"], 1);
    assert_eq!(ov["par"][0]["hemmelig"]["versjoner"], 3);
    let l = &ov["par"][0]["leveringer"][0];
    assert_eq!((l["tilstand"].as_str(), l["gjeldende"].as_bool(), l["helse"].as_str()), (Some("levert"), Some(true), Some("rullet_tilbake")));

    let (_, f) = kall(&t, Modus::Web, "GET", &format!("/api/ordre/{}", o["id"].as_str().unwrap()), None).await;
    assert_eq!((f["steg"].as_str(), f["utfall"]["ok"].as_bool()), (Some("ferdig"), Some(false)));
    let melding = f["utfall"]["melding"].as_str().unwrap();
    assert!(melding.contains("ble ikke frisk") && melding.contains("gjelder igjen"), "{melding}");
    assert!(!f.to_string().contains(GAMMEL) && !f.to_string().contains(NY));
}

#[tokio::test]
async fn delt_hemmelighet_rulles_ikke_tilbake_i_lageret() {
    let t = Tilstand::ny(Ok(Lager::Minne(Minne::default())));
    let delt = json!({"consumer": "shared", "service": "gatewayapi", "par": "TOKEN-NAME"});
    post(&t, "/api/lagre", med(delt.clone(), json!({"lesbar": "sms", "verdi": GAMMEL}))).await;
    post(&t, "/api/lever", med(delt.clone(), json!({"til": "nokkel"}))).await;
    let o = hent_ordre(&t).await;
    socket(&t, "/lever/kvitter", json!({"id": o["id"], "ok": true, "ider": o["ider"]})).await;
    post(&t, "/api/lagre", med(delt.clone(), json!({"verdi": NY}))).await;
    post(&t, "/api/lever", med(delt, json!({"til": "nokkel", "omstart": true}))).await;
    let o = hent_ordre(&t).await;
    let k = json!({"id": o["id"], "ok": false, "melding": "Nokkel ble ikke frisk.", "omstart": {"containere": ["nokkel"], "helse": "rullet_tilbake"}});
    assert_eq!(socket(&t, "/lever/kvitter", k).await, StatusCode::OK);
    // De andre mottakerne kan ha tatt den nye i bruk, så lageret røres ikke.
    assert_eq!(nyeste(&t, "shared/gatewayapi/TOKEN-VALUE").await.as_deref(), Some(NY));
    let l = levering(&t).await;
    assert_eq!((l["tilstand"].as_str(), l["gjeldende"].as_bool()), (Some("feilet"), Some(false)));
    let (_, f) = kall(&t, Modus::Web, "GET", &format!("/api/ordre/{}", o["id"].as_str().unwrap()), None).await;
    assert!(f["utfall"]["melding"].as_str().unwrap().contains("fortsatt den nye"));
}

#[tokio::test]
async fn angre_legger_forrige_versjon_inn_som_nyeste() {
    let t = med_par("nokkel").await;
    let angre = |sider: Value| med(par("nokkel"), json!({"sider": sider}));
    // Bare én versjon: ingenting å gå tilbake til.
    assert_eq!(post(&t, "/api/angre", angre(json!(["PASS"]))).await.0, StatusCode::BAD_REQUEST);
    post(&t, "/api/lagre", med(par("nokkel"), json!({"verdi": NY}))).await;
    assert_eq!(post(&t, "/api/angre", angre(json!(["TOKEN-VALUE"]))).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(post(&t, "/api/angre", angre(json!([]))).await.0, StatusCode::BAD_REQUEST);
    // Brukernavnet har bare én versjon. Da angres ingenting, heller ikke passordet.
    assert_eq!(post(&t, "/api/angre", angre(json!(["PASS", "USER"]))).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(nyeste(&t, "nokkel/postgres/PASS").await.as_deref(), Some(NY));

    let for_ = antall(&t).await;
    let (s, svar) = post(&t, "/api/angre", angre(json!(["PASS"]))).await;
    assert_eq!(s, StatusCode::OK, "{svar}");
    assert_eq!(svar["lagret"], json!(["nokkel/postgres/PASS"]));
    assert!(!svar.to_string().contains(GAMMEL));
    assert_eq!(nyeste(&t, "nokkel/postgres/PASS").await.as_deref(), Some(GAMMEL));
    assert_eq!(antall(&t).await, for_ + 1);
    // På den åpne lytteren krever angring innlogging, som lagring.
    let (s, _) = kall(&t, Modus::Web, "POST", "/api/angre", Some(angre(json!(["PASS"])))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
}

fn register(navn: &str, filer: &[(&str, Value)]) -> std::path::PathBuf {
    let m = std::env::temp_dir().join(format!("bitvordr-veiviser-{navn}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&m);
    for (sti, innhold) in filer {
        let f = m.join(sti);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, innhold.to_string()).unwrap();
    }
    m
}

#[tokio::test]
async fn registeret_beskriver_parene_og_viser_hva_som_venter() {
    let om_en_time = (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339();
    let mappe = register(
        "venter",
        &[
            ("kontakter/postgres/USER.json", json!({"formal": "Logger inn i databasen.", "kilde": "Drengen postgres.", "generer": true})),
            ("kontakter/gatewayapi/TOKEN-NAME.json", json!({"formal": "Sender kode på SMS.", "kilde": "gatewayapi.com", "lesbar": "kontakter", "av": "agenten i kontakter"})),
            ("nokkel/hendelser/TOKEN-NAME.json", json!({"formal": "Tar imot hendelser.", "bytt": om_en_time, "bytt_grunn": "Tokenet utløper."})),
            ("nokkel/odelagt/USER.json", json!({"formal": ""})),
        ],
    );
    let inn = Innlogging::fra_miljo().unwrap();
    let t = Tilstand::bygg_med_register(Ok(Lager::Minne(Minne::default())), Levering::i_minnet(), inn, mappe.clone());
    for (consumer, service, par) in [("kontakter", "postgres", "USER"), ("nokkel", "hendelser", "TOKEN-NAME"), ("epost", "fiken", "USER")] {
        let k = json!({"consumer": consumer, "service": service, "par": par, "lesbar": "x", "verdi": GAMMEL});
        assert_eq!(post(&t, "/api/lagre", k).await.0, StatusCode::OK);
    }
    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    let finn = |consumer: &str| ov["par"].as_array().unwrap().iter().find(|p| p["consumer"] == consumer).unwrap().clone();
    assert_eq!(finn("kontakter")["beskrivelse"]["formal"], "Logger inn i databasen.");
    assert_eq!(finn("kontakter")["beskrivelse"]["generer"], true);
    assert!(finn("epost").get("beskrivelse").is_none());

    let venter = ov["venter"].as_array().unwrap();
    assert_eq!(venter.len(), 2, "{venter:?}");
    // Bestilt, men ikke i lageret: venter på verdien.
    let ny = venter.iter().find(|v| v["hva"] == "ny").unwrap();
    assert_eq!((ny["consumer"].as_str(), ny["service"].as_str()), (Some("kontakter"), Some("gatewayapi")));
    assert_eq!((ny["lesbar_type"].as_str(), ny["hemmelig_type"].as_str()), (Some("TOKEN-NAME"), Some("TOKEN-VALUE")));
    assert_eq!(ny["beskrivelse"]["lesbar"], "kontakter");
    // Bedt byttet etter at den nyeste verdien ble lagt inn.
    let bytt = venter.iter().find(|v| v["hva"] == "bytt").unwrap();
    assert_eq!((bytt["consumer"].as_str(), bytt["beskrivelse"]["bytt_grunn"].as_str()), (Some("nokkel"), Some("Tokenet utløper.")));
    assert_eq!(ov["register_feil"].as_array().unwrap().len(), 1);
    assert!(ov["register_feil"][0].as_str().unwrap().starts_with("nokkel/odelagt/USER.json"));
    std::fs::remove_dir_all(mappe).unwrap();
}

#[tokio::test]
async fn bytte_som_er_gjort_venter_ikke_lenger() {
    let for_en_time = (chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339();
    let mappe = register("byttet", &[("nokkel/hendelser/TOKEN-NAME.json", json!({"formal": "Tar imot hendelser.", "bytt": for_en_time}))]);
    let inn = Innlogging::fra_miljo().unwrap();
    let t = Tilstand::bygg_med_register(Ok(Lager::Minne(Minne::default())), Levering::i_minnet(), inn, mappe.clone());
    let k = json!({"consumer": "nokkel", "service": "hendelser", "par": "TOKEN-NAME", "lesbar": "x", "verdi": GAMMEL});
    post(&t, "/api/lagre", k).await;
    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    assert!(ov["venter"].as_array().unwrap().is_empty());
    assert_eq!(ov["par"][0]["beskrivelse"]["formal"], "Tar imot hendelser.");
    std::fs::remove_dir_all(mappe).unwrap();
}
