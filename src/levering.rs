//! Leveringskøen og leveringsstatusen. Lagres i én JSON-fil uten verdier.
//!
//! En ordre gjelder ett par (lesbar og hemmelig side) og én mottaker.
//! Leveringsskriptet på verten henter ordrene med verdiene over Unix-
//! socketen, skriver filene og kvitterer.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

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
    /// Start containerne som leser filene på nytt, og sjekk at de blir friske.
    #[serde(default)]
    pub omstart: bool,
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
    /// Hvordan det gikk da drengen ble startet på nytt. Mangler uten omstart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omstart: Option<Omstart>,
}

/// Utfallet av omstarten, slik leveringsskriptet så det.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Omstart {
    /// Containerne som leser filene og ble startet på nytt.
    #[serde(default)]
    pub containere: Vec<String>,
    /// `frisk` (helsesjekken er grønn), `kjorer` (ingen helsesjekk, men
    /// den går), `usikker` (helsesjekken har ikke svart), `ingen` (ingen
    /// kjørende container leser filene), `syk` (ikke frisk, og ingen
    /// tidligere verdi å gå tilbake til) eller `rullet_tilbake`.
    pub helse: String,
}

pub const HELSER: [&str; 6] = ["frisk", "kjorer", "usikker", "ingen", "syk", "rullet_tilbake"];

/// Hvor langt en ordre er kommet. Bare i minnet, for flaten som venter.
#[derive(Serialize, Clone, Debug)]
pub struct Fremdrift {
    /// `ko`, `skriver`, `omstart`, `helse`, `tilbake` eller `ferdig`.
    pub steg: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub containere: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utfall: Option<Utfall>,
    #[serde(skip)]
    endret: Instant,
}

#[derive(Serialize, Clone, Debug)]
pub struct Utfall {
    /// Filene med den nye verdien ligger hos drengen.
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub melding: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub omstart: Option<Omstart>,
}

pub const STEG: [&str; 4] = ["skriver", "omstart", "helse", "tilbake"];
/// Så lenge kan flaten spørre om en ordre som er ferdig.
const FREMDRIFT_GYLDIG: Duration = Duration::from_secs(3600);
const FREMDRIFT_MAKS: usize = 500;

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
    fremdrift: Mutex<HashMap<Uuid, Fremdrift>>,
    varsel: Notify,
}

impl Levering {
    /// Uten fil holdes alt i minnet (prøvene og prøveutgaven).
    pub fn i_minnet() -> Levering {
        Levering::med(None, Data::default())
    }

    pub fn fra_fil(fil: PathBuf) -> Result<Levering, String> {
        let data = match std::fs::read_to_string(&fil) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{} er ødelagt: {e}", fil.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(format!("Kunne ikke lese {}: {e}", fil.display())),
        };
        Ok(Levering::med(Some(fil), data))
    }

    fn med(fil: Option<PathBuf>, data: Data) -> Levering {
        Levering { fil, data: Mutex::new(data), fremdrift: Mutex::new(HashMap::new()), varsel: Notify::new() }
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

    /// Legger ordren i køen. Ligger samme levering der, gjelder den. Ber
    /// den nye om omstart, får den som ligger der, det også.
    pub fn bestill(&self, consumer: &str, service: &str, par: &str, til: &str, omstart: bool) -> Result<Ordre, String> {
        let mut data = self.data.lock().unwrap();
        let n = nokkel(consumer, service, par, til);
        if let Some(pos) = data.ordrer.iter().position(|o| o.nokkel() == n) {
            if omstart && !data.ordrer[pos].omstart {
                data.ordrer[pos].omstart = true;
                self.lagre(&data)?;
            }
            return Ok(data.ordrer[pos].clone());
        }
        let ordre = Ordre {
            id: Uuid::new_v4(),
            consumer: consumer.into(),
            service: service.into(),
            par: par.into(),
            til: til.into(),
            bestilt: Utc::now(),
            omstart,
        };
        data.ordrer.push(ordre.clone());
        self.lagre(&data)?;
        drop(data);
        self.sett_fremdrift(ordre.id, "ko", Vec::new(), None);
        self.varsel.notify_waiters();
        Ok(ordre)
    }

    /// Kvitteringen fra leveringsskriptet. Ordren går ut av køen uansett,
    /// så en feil ikke gjentas i det uendelige.
    pub fn kvitter(
        &self,
        id: Uuid,
        ok: bool,
        melding: Option<String>,
        ider: Vec<Uuid>,
        omstart: Option<Omstart>,
    ) -> Result<Ordre, String> {
        let mut data = self.data.lock().unwrap();
        let pos = data.ordrer.iter().position(|o| o.id == id).ok_or("Ukjent ordre.")?;
        let ordre = data.ordrer.remove(pos);
        let n = ordre.nokkel();
        let melding = if ok { melding } else { Some(melding.unwrap_or_else(|| "Leveringen feilet.".into())) };
        if ok {
            data.feilet.remove(&n);
            data.levert.insert(n, Levert { til: ordre.til.clone(), tid: Utc::now(), ider, omstart: omstart.clone() });
        } else {
            data.feilet.insert(n, Feilet { til: ordre.til.clone(), tid: Utc::now(), melding: melding.clone().unwrap_or_default() });
        }
        self.lagre(&data)?;
        drop(data);
        let containere = omstart.as_ref().map(|o| o.containere.clone()).unwrap_or_default();
        self.sett_fremdrift(id, "ferdig", containere, Some(Utfall { ok, melding, omstart }));
        Ok(ordre)
    }

    /// Etter at den forrige verdien er satt tilbake hos drengen og lagt
    /// inn som nyeste i lageret: det som ligger hos drengen, gjelder igjen.
    pub fn sett_levert(&self, ordre: &Ordre, ider: Vec<Uuid>, omstart: Option<Omstart>) -> Result<(), String> {
        let mut data = self.data.lock().unwrap();
        let n = ordre.nokkel();
        data.feilet.remove(&n);
        data.levert.insert(n, Levert { til: ordre.til.clone(), tid: Utc::now(), ider, omstart });
        self.lagre(&data)
    }

    /// Det som sist ble levert til mottakeren.
    pub fn levert(&self, ordre: &Ordre) -> Option<Levert> {
        self.data.lock().unwrap().levert.get(&ordre.nokkel()).cloned()
    }

    pub fn ordre(&self, id: Uuid) -> Option<Ordre> {
        self.data.lock().unwrap().ordrer.iter().find(|o| o.id == id).cloned()
    }

    fn sett_fremdrift(&self, id: Uuid, steg: &str, containere: Vec<String>, utfall: Option<Utfall>) {
        let mut f = self.fremdrift.lock().unwrap();
        let naa = Instant::now();
        f.retain(|_, x| naa.duration_since(x.endret) < FREMDRIFT_GYLDIG);
        if f.len() >= FREMDRIFT_MAKS && !f.contains_key(&id) {
            if let Some(eldst) = f.iter().min_by_key(|(_, x)| x.endret).map(|(k, _)| *k) {
                f.remove(&eldst);
            }
        }
        f.insert(id, Fremdrift { steg: steg.into(), containere, utfall, endret: naa });
    }

    /// Leveringsskriptet sier hvor langt det er kommet med en ordre i køen.
    pub fn steg(&self, id: Uuid, steg: &str, containere: Vec<String>) -> Result<(), String> {
        if !STEG.contains(&steg) {
            return Err("Ukjent steg.".into());
        }
        self.ordre(id).ok_or("Ukjent ordre.")?;
        self.sett_fremdrift(id, steg, containere, None);
        Ok(())
    }

    /// Meldingen flaten viser når utfallet er endret etter kvitteringen.
    pub fn sett_utfall(&self, id: Uuid, utfall: Utfall) {
        let containere = utfall.omstart.as_ref().map(|o| o.containere.clone()).unwrap_or_default();
        self.sett_fremdrift(id, "ferdig", containere, Some(utfall));
    }

    pub fn fremdrift(&self, id: Uuid) -> Option<Fremdrift> {
        if let Some(f) = self.fremdrift.lock().unwrap().get(&id) {
            return Some(f.clone());
        }
        // Etter en omstart av Bitvordr: ordren ligger i køen, men fremdriften er borte.
        self.ordre(id).map(|_| Fremdrift { steg: "ko".into(), containere: Vec::new(), utfall: None, endret: Instant::now() })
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
