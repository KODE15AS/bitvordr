//! Leveringskøen og leveringsstatusen. Lagres i én JSON-fil uten verdier.
//!
//! En ordre gjelder ett par (lesbar og hemmelig side) og én mottaker.
//! Leveringsskriptet på verten henter ordrene med verdiene over Unix-
//! socketen, skriver filene og kvitterer.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Ordre {
    pub id: Uuid,
    pub consumer: String,
    pub service: String,
    /// Parets lesbare type, for eksempel `USER`.
    pub par: String,
    /// Drengen filene skrives til.
    pub til: String,
    pub bestilt: DateTime<Utc>,
}

impl Ordre {
    pub fn nokkel(&self) -> String {
        nokkel(&self.consumer, &self.service, &self.par, &self.til)
    }
}

pub fn nokkel(consumer: &str, service: &str, par: &str, til: &str) -> String {
    format!("{consumer}/{service}/{par}>{til}")
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Levert {
    pub til: String,
    pub tid: DateTime<Utc>,
    /// Oppføringene i Bitwarden som ble levert.
    pub ider: Vec<Uuid>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Feilet {
    pub til: String,
    pub tid: DateTime<Utc>,
    pub melding: String,
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Data {
    #[serde(default)]
    pub ordrer: Vec<Ordre>,
    #[serde(default)]
    pub levert: BTreeMap<String, Levert>,
    #[serde(default)]
    pub feilet: BTreeMap<String, Feilet>,
}

pub struct Levering {
    fil: Option<PathBuf>,
    data: Mutex<Data>,
    varsel: Notify,
}

impl Levering {
    /// Uten fil holdes alt i minnet (prøvene og prøveutgaven).
    pub fn i_minnet() -> Levering {
        Levering { fil: None, data: Mutex::new(Data::default()), varsel: Notify::new() }
    }

    pub fn fra_fil(fil: PathBuf) -> Result<Levering, String> {
        let data = match std::fs::read_to_string(&fil) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{} er ødelagt: {e}", fil.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(format!("Kunne ikke lese {}: {e}", fil.display())),
        };
        Ok(Levering { fil: Some(fil), data: Mutex::new(data), varsel: Notify::new() })
    }

    fn lagre(&self, data: &Data) -> Result<(), String> {
        let Some(fil) = &self.fil else { return Ok(()) };
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let midl = fil.with_extension(format!("ny-{}", std::process::id()));
        let tekst = serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&midl)
            .map_err(|e| format!("Kunne ikke skrive {}: {e}", midl.display()))?;
        f.write_all(&tekst).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
        std::fs::rename(&midl, fil).map_err(|e| e.to_string())
    }

    pub fn data(&self) -> Data {
        self.data.lock().unwrap().clone()
    }

    pub fn ordrer(&self) -> Vec<Ordre> {
        self.data.lock().unwrap().ordrer.clone()
    }

    /// Legger ordren i køen. Ligger samme levering der, gjelder den.
    pub fn bestill(&self, consumer: &str, service: &str, par: &str, til: &str) -> Result<Ordre, String> {
        let mut data = self.data.lock().unwrap();
        let n = nokkel(consumer, service, par, til);
        if let Some(o) = data.ordrer.iter().find(|o| o.nokkel() == n) {
            return Ok(o.clone());
        }
        let ordre = Ordre {
            id: Uuid::new_v4(),
            consumer: consumer.into(),
            service: service.into(),
            par: par.into(),
            til: til.into(),
            bestilt: Utc::now(),
        };
        data.ordrer.push(ordre.clone());
        self.lagre(&data)?;
        drop(data);
        self.varsel.notify_waiters();
        Ok(ordre)
    }

    /// Kvitteringen fra leveringsskriptet. Ordren går ut av køen uansett,
    /// så en feil ikke gjentas i det uendelige.
    pub fn kvitter(&self, id: Uuid, ok: bool, melding: Option<String>, ider: Vec<Uuid>) -> Result<Ordre, String> {
        let mut data = self.data.lock().unwrap();
        let pos = data.ordrer.iter().position(|o| o.id == id).ok_or("Ukjent ordre.")?;
        let ordre = data.ordrer.remove(pos);
        let n = ordre.nokkel();
        if ok {
            data.feilet.remove(&n);
            data.levert.insert(n, Levert { til: ordre.til.clone(), tid: Utc::now(), ider });
        } else {
            let melding = melding.unwrap_or_else(|| "Leveringen feilet.".into());
            data.feilet.insert(n, Feilet { til: ordre.til.clone(), tid: Utc::now(), melding });
        }
        self.lagre(&data)?;
        Ok(ordre)
    }

    /// Venter til det ligger ordrer i køen, høyst `maks`.
    pub async fn vent(&self, maks: Duration) {
        let varsel = self.varsel.notified();
        tokio::pin!(varsel);
        varsel.as_mut().enable();
        if !self.ordrer().is_empty() {
            return;
        }
        let _ = tokio::time::timeout(maks, varsel).await;
    }
}
