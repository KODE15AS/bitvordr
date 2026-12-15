//! Bitvordr: veien en hemmelighet går fra tjenesten den kommer fra, til
//! drengen som bruker den. Bitvordr viser aldri en verdi.
//!
//! Lytteren et kall kommer inn på, avgjør hva det får lov til, ikke en
//! header. `web` (port 8000) er den åpne siden: alle kan lese, og bare en
//! person som er logget inn gjennom Kontakter, kan lagre og levere
//! (`innlogging`). `full` finnes bare i prøveutgaven og skriver uten
//! innlogging. `leverer` er socketen leveringsskriptet bruker.

pub mod api;
pub mod innlogging;
pub mod lager;
pub mod levering;
pub mod navn;
pub mod oversikt;
pub mod register;
pub mod web;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::middleware;
use axum::routing::{get, post};
use tokio::sync::{Mutex, RwLock};

use crate::lager::{Lager, Oppforing};
use crate::levering::Levering;
use crate::register::Register;

/// Hvor lenge listen fra lageret gjenbrukes før den hentes på nytt.
pub const LISTE_GYLDIG: Duration = Duration::from_secs(60);
/// Registeret er filer på disk, så det leses ofte.
pub const REGISTER_GYLDIG: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modus {
    /// Den åpne siden. Skriving krever innlogging gjennom Kontakter.
    Web,
    /// Skriver uten innlogging. Bare prøveutgaven lytter i denne modusen.
    Full,
    /// Unix-socketen leveringsskriptet på verten bruker. Gir verdier.
    Leverer,
}

#[derive(Clone)]
pub struct Tilstand {
    inner: Arc<Indre>,
}

struct Indre {
    lager: RwLock<Result<Arc<Lager>, String>>,
    levering: Levering,
    liste: Mutex<Option<(Instant, Arc<Vec<Oppforing>>)>>,
    inn: innlogging::Delt,
    register_mappe: PathBuf,
    register: std::sync::Mutex<Option<(Instant, Arc<Register>)>>,
}

impl Tilstand {
    /// Til prøvene: leveringskø i minnet og innlogging etter miljøet.
    pub fn ny(lager: Result<Lager, String>) -> Tilstand {
        Tilstand::med_levering(lager, Levering::i_minnet())
    }

    /// Til prøvene: innlogging etter miljøet.
    pub fn med_levering(lager: Result<Lager, String>, levering: Levering) -> Tilstand {
        let inn = innlogging::Innlogging::fra_miljo().expect("OIDC-oppsettet i miljøet");
        Tilstand::bygg(lager, levering, inn)
    }

    /// Registeret leses fra mappen i `REGISTER` (standard `/register`).
    pub fn bygg(lager: Result<Lager, String>, levering: Levering, inn: innlogging::Delt) -> Tilstand {
        let mappe = std::env::var("REGISTER").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/register".into());
        Tilstand::bygg_med_register(lager, levering, inn, mappe.into())
    }

    pub fn bygg_med_register(
        lager: Result<Lager, String>,
        levering: Levering,
        inn: innlogging::Delt,
        register_mappe: PathBuf,
    ) -> Tilstand {
        Tilstand {
            inner: Arc::new(Indre {
                lager: RwLock::new(lager.map(Arc::new)),
                levering,
                liste: Mutex::new(None),
                inn,
                register_mappe,
                register: std::sync::Mutex::new(None),
            }),
        }
    }

    /// Registeret fra disk, gjenbrukt i `REGISTER_GYLDIG`.
    pub fn register(&self) -> Arc<Register> {
        let mut r = self.inner.register.lock().unwrap();
        if let Some((lest, reg)) = r.as_ref() {
            if lest.elapsed() < REGISTER_GYLDIG {
                return reg.clone();
            }
        }
        let ny = Arc::new(register::les(&self.inner.register_mappe));
        *r = Some((Instant::now(), ny.clone()));
        ny
    }

    pub fn inn(&self) -> &innlogging::Innlogging {
        &self.inner.inn
    }

    pub fn levering(&self) -> &Levering {
        &self.inner.levering
    }

    pub async fn sett_lager(&self, lager: Result<Lager, String>) {
        *self.inner.lager.write().await = lager.map(Arc::new);
        *self.inner.liste.lock().await = None;
    }

    pub async fn lager(&self) -> Result<Arc<Lager>, String> {
        self.inner.lager.read().await.clone()
    }

    /// Listen fra lageret, gjenbrukt i `LISTE_GYLDIG`.
    pub async fn liste(&self) -> Result<Arc<Vec<Oppforing>>, String> {
        let mut liste = self.inner.liste.lock().await;
        if let Some((hentet, l)) = liste.as_ref() {
            if hentet.elapsed() < LISTE_GYLDIG {
                return Ok(l.clone());
            }
        }
        let ny = Arc::new(self.lager().await?.list().await?);
        *liste = Some((Instant::now(), ny.clone()));
        Ok(ny)
    }

    pub async fn glem_liste(&self) {
        *self.inner.liste.lock().await = None;
    }
}

pub fn app(tilstand: Tilstand, modus: Modus) -> Router {
    if modus == Modus::Leverer {
        return Router::new()
            .route("/healthz", get(api::healthz))
            .route("/lever/ordrer", get(api::leverer_ordrer))
            .route("/lever/kvitter", post(api::leverer_kvitter))
            .route("/lever/steg", post(api::leverer_steg))
            .with_state(tilstand);
    }
    let mut r = Router::new()
        .route("/healthz", get(api::healthz))
        .route("/api/struktur", get(api::struktur))
        .route("/api/ordre/{id}", get(api::ordre));
    let skriv = Router::new()
        .route("/api/lagre", post(api::lagre))
        .route("/api/lever", post(api::lever))
        .route("/api/angre", post(api::angre));
    r = match modus {
        Modus::Web => r
            .route("/api/modus", get(api::modus_web))
            .route("/api/oversikt", get(api::oversikt_web))
            .route("/api/meg", get(innlogging::meg))
            .route("/oidc/logg-inn", get(innlogging::logg_inn))
            .route("/oidc/tilbake", get(innlogging::tilbake))
            .route("/oidc/logg-ut", get(innlogging::logg_ut))
            .merge(skriv.route_layer(middleware::from_fn_with_state(tilstand.clone(), innlogging::vakt)))
            // Veiviseren i Kontakter kaller API-et fra sitt eget opphav.
            .layer(middleware::from_fn_with_state(tilstand.clone(), innlogging::cors)),
        Modus::Full => r.route("/api/modus", get(api::modus_full)).route("/api/oversikt", get(api::oversikt)).merge(skriv),
        Modus::Leverer => unreachable!(),
    };
    r.fallback(web::tjen).with_state(tilstand)
}
