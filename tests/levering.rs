use axum::body::Body;
use axum::http::{Request, StatusCode};
use bitvordr::lager::{Lager, Minne};
use bitvordr::{Modus, Tilstand, app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const HEMMELIG: &str = "pass-som-bare-leveres-til-fil";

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

async fn med_par() -> Tilstand {
    let t = Tilstand::ny(Ok(Lager::Minne(Minne::default())));
    let k = json!({"consumer":"kontakter","service":"postgres-raven","par":"USER","lesbar":"kontakter","verdi":HEMMELIG});
    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lagre", Some(k)).await.0, StatusCode::OK);
    t
}

fn levering(ov: &Value) -> &Value {
    &ov["par"][0]["leveringer"][0]
}

#[tokio::test]
async fn bestilling_henting_og_kvittering() {
    let t = med_par().await;
    let (s, svar) = kall(&t, Modus::Full, "POST", "/api/lever", Some(json!({"consumer":"kontakter","service":"postgres-raven","par":"USER"}))).await;
    assert_eq!(s, StatusCode::OK, "{svar}");
    assert!(!svar.to_string().contains(HEMMELIG));
    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    assert_eq!(levering(&ov)["tilstand"], "i_ko");
    assert!(!ov.to_string().contains(HEMMELIG));

    let (s, ordrer) = kall(&t, Modus::Leverer, "GET", "/lever/ordrer", None).await;
    assert_eq!(s, StatusCode::OK);
    let o = &ordrer["ordrer"][0];
    assert_eq!(o["til"], "kontakter");
    let filer = o["filer"].as_array().unwrap();
    assert_eq!(filer.len(), 2);
    assert!(filer.iter().any(|f| f["sti"] == "postgres-raven/PASS" && f["verdi"] == HEMMELIG));
    assert!(filer.iter().any(|f| f["sti"] == "postgres-raven/USER" && f["verdi"] == "kontakter"));

    let k = json!({"id": o["id"], "ok": true, "ider": o["ider"]});
    assert_eq!(kall(&t, Modus::Leverer, "POST", "/lever/kvitter", Some(k)).await.0, StatusCode::OK);
    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    assert_eq!(levering(&ov)["tilstand"], "levert");
    assert_eq!(levering(&ov)["gjeldende"], true);

    // Rotasjon: det leverte er ikke lenger den nyeste versjonen.
    let roter = json!({"consumer":"kontakter","service":"postgres-raven","par":"USER","generer":true});
    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lagre", Some(roter)).await.0, StatusCode::OK);
    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    assert_eq!(levering(&ov)["gjeldende"], false);
}

#[tokio::test]
async fn verdiene_finnes_bare_pa_leveringssocketen() {
    let t = med_par().await;
    kall(&t, Modus::Full, "POST", "/api/lever", Some(json!({"consumer":"kontakter","service":"postgres-raven","par":"USER"}))).await;
    for modus in [Modus::Les, Modus::Full] {
        let (s, _) = kall(&t, modus, "GET", "/lever/ordrer", None).await;
        assert_ne!(s, StatusCode::OK);
    }
    let (s, _) = kall(&t, Modus::Les, "POST", "/api/lever", Some(json!({"consumer":"kontakter","service":"postgres-raven","par":"USER"}))).await;
    assert_ne!(s, StatusCode::OK);
}

#[tokio::test]
async fn feilet_levering_og_regler_for_mottaker() {
    let t = med_par().await;
    let feil_mottaker = json!({"consumer":"kontakter","service":"postgres-raven","par":"USER","til":"nokkel"});
    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lever", Some(feil_mottaker)).await.0, StatusCode::BAD_REQUEST);
    let mangler = json!({"consumer":"kontakter","service":"opper","par":"API-KEY"});
    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lever", Some(mangler)).await.0, StatusCode::BAD_REQUEST);

    let delt = json!({"consumer":"shared","service":"gatewayapi","par":"TOKEN-NAME","lesbar":"sms","verdi":"x"});
    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lagre", Some(delt)).await.0, StatusCode::OK);
    let uten_til = json!({"consumer":"shared","service":"gatewayapi","par":"TOKEN-NAME"});
    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lever", Some(uten_til)).await.0, StatusCode::BAD_REQUEST);
    let med_til = json!({"consumer":"shared","service":"gatewayapi","par":"TOKEN-NAME","til":"nokkel"});
    let (s, b) = kall(&t, Modus::Full, "POST", "/api/lever", Some(med_til.clone())).await;
    assert_eq!(s, StatusCode::OK);
    // Samme bestilling to ganger gir én ordre.
    let (_, b2) = kall(&t, Modus::Full, "POST", "/api/lever", Some(med_til)).await;
    assert_eq!(b["ordre"], b2["ordre"]);

    let k = json!({"id": b["ordre"], "ok": false, "melding": "secrets/ er ikke utelatt fra Git."});
    assert_eq!(kall(&t, Modus::Leverer, "POST", "/lever/kvitter", Some(k)).await.0, StatusCode::OK);
    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    let delt = ov["par"].as_array().unwrap().iter().find(|p| p["consumer"] == "shared").unwrap();
    assert_eq!(delt["leveringer"][0]["tilstand"], "feilet");
    assert_eq!(delt["leveringer"][0]["til"], "nokkel");
    assert!(t.levering().ordrer().is_empty());
}

#[tokio::test]
async fn tilstandsfila_har_ingen_verdier() {
    let mappe = std::env::temp_dir().join(format!("bitvordr-prove-{}", std::process::id()));
    std::fs::create_dir_all(&mappe).unwrap();
    let fil = mappe.join("tilstand.json");
    let t = Tilstand::med_levering(
        Ok(Lager::Minne(Minne::default())),
        bitvordr::levering::Levering::fra_fil(fil.clone()).unwrap(),
    );
    let k = json!({"consumer":"kontakter","service":"postgres-raven","par":"USER","lesbar":"kontakter","verdi":HEMMELIG});
    kall(&t, Modus::Full, "POST", "/api/lagre", Some(k)).await;
    kall(&t, Modus::Full, "POST", "/api/lever", Some(json!({"consumer":"kontakter","service":"postgres-raven","par":"USER"}))).await;
    let (_, ordrer) = kall(&t, Modus::Leverer, "GET", "/lever/ordrer", None).await;
    let o = &ordrer["ordrer"][0];
    kall(&t, Modus::Leverer, "POST", "/lever/kvitter", Some(json!({"id": o["id"], "ok": true, "ider": o["ider"]}))).await;
    let tekst = std::fs::read_to_string(&fil).unwrap();
    assert!(tekst.contains("kontakter/postgres-raven/USER>kontakter"));
    assert!(!tekst.contains(HEMMELIG));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(&fil).unwrap().permissions().mode() & 0o777, 0o600);
    let lest = bitvordr::levering::Levering::fra_fil(fil).unwrap();
    assert_eq!(lest.data().levert.len(), 1);
    std::fs::remove_dir_all(mappe).unwrap();
}
