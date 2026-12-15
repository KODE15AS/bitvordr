use axum::body::Body;
use axum::http::{Request, StatusCode};
use bitvordr::lager::{Lager, Minne};
use bitvordr::{Modus, Tilstand, app};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

fn ny() -> Tilstand {
    Tilstand::ny(Ok(Lager::Minne(Minne::default())))
}

async fn minne<R>(t: &Tilstand, f: impl FnOnce(&Minne) -> R) -> R {
    match t.lager().await.unwrap().as_ref() {
        Lager::Minne(m) => f(m),
        Lager::Bitwarden(_) => unreachable!(),
    }
}

async fn kall(t: &Tilstand, modus: Modus, metode: &str, sti: &str, kropp: Option<Value>) -> (StatusCode, String) {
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
    let tekst = String::from_utf8(svar.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    (status, tekst)
}

const HEMMELIG: &str = "s3cr3t-verdi-som-aldri-skal-vises";

// Den åpne lytteren uten innlogging. Innloggingen selv prøves i tests/innlogging.rs.
#[tokio::test]
async fn apen_lytter_viser_oversikten_men_skriver_og_leverer_ikke_uten_innlogging() {
    let t = ny();
    let kropp = json!({"consumer":"kontakter","service":"gatewayapi","par":"TOKEN-NAME","lesbar":"sms","verdi":HEMMELIG});
    let (s, _) = kall(&t, Modus::Web, "POST", "/api/lagre", Some(kropp.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(minne(&t, |m| m.antall()).await, 0);

    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lagre", Some(kropp)).await.0, StatusCode::OK);
    let lever = json!({"consumer":"kontakter","service":"gatewayapi","par":"TOKEN-NAME"});
    let (s, _) = kall(&t, Modus::Web, "POST", "/api/lever", Some(lever)).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(t.levering().data().ordrer.is_empty());

    let (s, ov) = kall(&t, Modus::Web, "GET", "/api/oversikt", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(ov.contains("\"sms\"") && !ov.contains(HEMMELIG));
    let (_, m) = kall(&t, Modus::Web, "GET", "/api/modus", None).await;
    assert!(m.contains("\"web\""));
    // Innloggingen finnes bare på den åpne lytteren.
    assert_eq!(kall(&t, Modus::Full, "GET", "/api/meg", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(kall(&t, Modus::Leverer, "GET", "/api/meg", None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lagrer_par_uten_a_vise_verdien() {
    let t = ny();
    let kropp = json!({"consumer":"kontakter","service":"gatewayapi","par":"TOKEN-NAME","lesbar":"sms","verdi":HEMMELIG});
    let (s, svar) = kall(&t, Modus::Full, "POST", "/api/lagre", Some(kropp)).await;
    assert_eq!(s, StatusCode::OK, "{svar}");
    assert!(!svar.contains(HEMMELIG));
    assert_eq!(minne(&t, |m| m.nyeste_verdi("kontakter/gatewayapi/TOKEN-VALUE")).await.as_deref(), Some(HEMMELIG));

    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    assert!(!ov.contains(HEMMELIG));
    let ov: Value = serde_json::from_str(&ov).unwrap();
    let par = &ov["par"][0];
    assert_eq!(par["lesbar"]["verdi"], "sms");
    assert!(par["hemmelig"].get("verdi").is_none());

    let (_, st) = kall(&t, Modus::Web, "GET", "/api/struktur", None).await;
    assert!(!st.contains(HEMMELIG) && !st.contains("sms") && !st.contains("opprettet"));
    assert!(st.contains("kontakter/gatewayapi/TOKEN-NAME") && st.contains("kontakter/gatewayapi/TOKEN-VALUE"));
}

#[tokio::test]
async fn rotasjon_lager_ny_oppforing_og_nyeste_gjelder() {
    let t = ny();
    let forste = json!({"consumer":"kontakter","service":"postgres-raven","par":"USER","lesbar":"kontakter","verdi":"gammel"});
    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lagre", Some(forste)).await.0, StatusCode::OK);
    let roter = json!({"consumer":"kontakter","service":"postgres-raven","par":"USER","verdi":"ny"});
    let (s, svar) = kall(&t, Modus::Full, "POST", "/api/lagre", Some(roter)).await;
    assert_eq!(s, StatusCode::OK, "{svar}");
    assert_eq!(minne(&t, |m| m.antall()).await, 3);
    assert_eq!(minne(&t, |m| m.nyeste_verdi("kontakter/postgres-raven/PASS")).await.as_deref(), Some("ny"));
    let (_, ov) = kall(&t, Modus::Full, "GET", "/api/oversikt", None).await;
    let ov: Value = serde_json::from_str(&ov).unwrap();
    assert_eq!(ov["par"][0]["hemmelig"]["versjoner"], 2);
    assert_eq!(ov["par"][0]["lesbar"]["versjoner"], 1);
}

#[tokio::test]
async fn genererer_verdien_og_avviser_ufullstendige_par() {
    let t = ny();
    let uten_lesbar = json!({"consumer":"nokkel","service":"opper","par":"API-KEY","generer":true});
    let (s, svar) = kall(&t, Modus::Full, "POST", "/api/lagre", Some(uten_lesbar)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert!(svar.contains("Ufullstendig par: mangler API-KEY."), "{svar}");

    let generert = json!({"consumer":"nokkel","service":"opper","par":"API-KEY","lesbar":"nokkel-1","generer":true});
    let (s, svar) = kall(&t, Modus::Full, "POST", "/api/lagre", Some(generert)).await;
    assert_eq!(s, StatusCode::OK, "{svar}");
    let v = minne(&t, |m| m.nyeste_verdi("nokkel/opper/API-SECRET")).await.unwrap();
    assert_eq!(v.len(), bitvordr::api::GENERERT_LENGDE);
    assert!(!svar.contains(&v));

    let nokkelfil = json!({"consumer":"nokkel","service":"github","par":"KEY-NAME","lesbar":"app","generer":true});
    assert_eq!(kall(&t, Modus::Full, "POST", "/api/lagre", Some(nokkelfil)).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn avviser_feil_navn_og_manglende_header() {
    let t = ny();
    for k in [
        json!({"consumer":"Kontakter","service":"x","par":"USER","lesbar":"a","verdi":"b"}),
        json!({"consumer":"kontakter","service":"x","par":"PASS","lesbar":"a","verdi":"b"}),
        json!({"consumer":"kontakter","service":"x","par":"USER","lesbar":"a\nb","verdi":"b"}),
        json!({"consumer":"kontakter","service":"x","par":"USER","lesbar":"a","verdi":"b","generer":true}),
        json!({"consumer":"kontakter","service":"x","par":"USER","lesbar":"a"}),
    ] {
        let (s, svar) = kall(&t, Modus::Full, "POST", "/api/lagre", Some(k)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{svar}");
    }
    let req = Request::builder()
        .method("POST")
        .uri("/api/lagre")
        .header("content-type", "application/json")
        .body(Body::from(json!({"consumer":"a","service":"b","par":"USER","lesbar":"a","verdi":"b"}).to_string()))
        .unwrap();
    assert_eq!(app(t.clone(), Modus::Full).oneshot(req).await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(minne(&t, |m| m.antall()).await, 0);
}
