//! Bitvordr: veien en hemmelighet går fra tjenesten den kommer fra, til
//! drengen som bruker den. Bitvordr viser aldri en verdi.
//!
//! To lyttere med hver sin ruter: `les` (port 8000) gir bare strukturen og
//! kan aldri skrive, `full` (port 8001) gir oversikten og skjemaet. Hvilken
//! lytter et kall kommer inn på, avgjør hva det får lov til, ikke en header.

pub mod api;
pub mod lager;
pub mod levering;
pub mod navn;
pub mod oversikt;
pub mod web;

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::routing::{get, post};
use tokio::sync::{Mutex, RwLock};

use crate::lager::{Lager, Oppforing};
use crate::levering::Levering;

/// Hvor lenge listen fra lageret gjenbrukes før den hentes på nytt.
pub const LISTE_GYLDIG: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modus {
    Les,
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
}

impl Tilstand {
    pub fn ny(lager: Result<Lager, String>) -> Tilstand {
        Tilstand::med_levering(lager, Levering::i_minnet())
    }

    pub fn med_levering(lager: Result<Lager, String>, levering: Levering) -> Tilstand {
        Tilstand {
            inner: Arc::new(Indre { lager: RwLock::new(lager.map(Arc::new)), levering, liste: Mutex::new(None) }),
        }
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
            .with_state(tilstand);
    }
    let mut r = Router::new()
        .route("/healthz", get(api::healthz))
        .route("/api/struktur", get(api::struktur));
    r = match modus {
        Modus::Les => r.route("/api/modus", get(api::modus_les)),
        Modus::Full => r
            .route("/api/modus", get(api::modus_full))
            .route("/api/oversikt", get(api::oversikt))
            .route("/api/lagre", post(api::lagre))
            .route("/api/lever", post(api::lever)),
        Modus::Leverer => unreachable!(),
    };
    r.fallback(web::tjen).with_state(tilstand)
}
