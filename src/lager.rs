//! Lageret er Bitwarden Secrets Manager. `Minne` er prøvelageret for
//! prøvene og prøveutgaven.
//!
//! Lageret kan bare liste og lage. Det finnes ingen kode som overskriver
//! eller sletter en hemmelighet.

use std::sync::Mutex;

use bitwarden::secrets_manager::{
    AccessTokenLoginRequest, ClientSettings, SecretsManagerClient,
    projects::ProjectsListRequest,
    secrets::{SecretCreateRequest, SecretIdentifiersByProjectRequest, SecretsGetRequest},
};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::navn::Navn;

/// Én oppføring i lageret. Verdien er bare med når typen er lesbar.
#[derive(Debug, Clone)]
pub struct Oppforing {
    pub id: Uuid,
    pub navn: String,
    pub opprettet: DateTime<Utc>,
    pub lesbar: Option<String>,
}

pub enum Lager {
    Bitwarden(Bitwarden),
    Minne(Minne),
}

impl Lager {
    pub fn beskrivelse(&self) -> &'static str {
        match self {
            Lager::Bitwarden(_) => "Bitwarden Secrets Manager",
            Lager::Minne(_) => "Prøvelager i minnet",
        }
    }

    pub async fn list(&self) -> Result<Vec<Oppforing>, String> {
        match self {
            Lager::Bitwarden(b) => b.list().await,
            Lager::Minne(m) => Ok(m.list()),
        }
    }

    /// Verdiene til oppføringene, for levering. Brukes bare av leverings-
    /// kanalen.
    pub async fn verdier(&self, ids: Vec<Uuid>) -> Result<Vec<(Uuid, Zeroizing<String>)>, String> {
        match self {
            Lager::Bitwarden(b) => b.verdier(ids).await,
            Lager::Minne(m) => Ok(m.verdier(&ids)),
        }
    }

    pub async fn lag(&self, navn: &Navn, verdi: Zeroizing<String>) -> Result<(), String> {
        match self {
            Lager::Bitwarden(b) => b.lag(navn, verdi).await,
            Lager::Minne(m) => {
                m.lag(navn, verdi);
                Ok(())
            }
        }
    }
}

fn tolk_oppforing(id: Uuid, navn: String, opprettet: DateTime<Utc>, mut verdi: String) -> Oppforing {
    let lesbar = match Navn::tolk(&navn) {
        Ok(n) if n.typ.er_lesbar() => Some(verdi),
        _ => {
            verdi.zeroize();
            None
        }
    };
    Oppforing { id, navn, opprettet, lesbar }
}

pub struct Bitwarden {
    klient: SecretsManagerClient,
    organisasjon: Uuid,
    prosjekt: Uuid,
}

impl Bitwarden {
    /// Logger inn med tilgangstokenet og finner prosjektet ved navn.
    /// SDK-en fornyer innloggingen selv.
    pub async fn koble(token: Zeroizing<String>, prosjektnavn: &str) -> Result<Bitwarden, String> {
        let klient = SecretsManagerClient::new(Some(ClientSettings {
            user_agent: "Bitvordr (KODE15)".into(),
            ..ClientSettings::default()
        }));
        let mut forespørsel = AccessTokenLoginRequest { access_token: token.to_string(), state_file: None };
        let svar = klient.auth().login_access_token(&forespørsel).await;
        forespørsel.access_token.zeroize();
        drop(token);
        match svar {
            Ok(s) if s.authenticated => {}
            Ok(_) => return Err("Bitwarden godtok ikke tilgangstokenet.".into()),
            Err(e) => return Err(format!("Innloggingen mot Bitwarden feilet: {e}")),
        }
        let organisasjon: Uuid = klient
            .get_access_token_organization()
            .ok_or("Tilgangstokenet hører ikke til en organisasjon.")?
            .into();
        let prosjekter = klient
            .projects()
            .list(&ProjectsListRequest { organization_id: organisasjon })
            .await
            .map_err(|e| format!("Fant ikke prosjektene: {e}"))?;
        let prosjekt = prosjekter
            .data
            .iter()
            .find(|p| p.name == prosjektnavn)
            .map(|p| p.id)
            .ok_or_else(|| format!("Maskinkontoen har ikke tilgang til prosjektet «{prosjektnavn}»."))?;
        tracing::info!("Koblet til Bitwarden. Prosjekt «{prosjektnavn}»: {prosjekt}");
        Ok(Bitwarden { klient, organisasjon, prosjekt })
    }

    /// `list_by_project` gir bare id og navn. Opprettelsesdatoen kommer bare
    /// med verdien, så hemmelige verdier nullstilles straks de er hentet.
    async fn list(&self) -> Result<Vec<Oppforing>, String> {
        let ider = self
            .klient
            .secrets()
            .list_by_project(&SecretIdentifiersByProjectRequest { project_id: self.prosjekt })
            .await
            .map_err(|e| format!("Listen fra Bitwarden feilet: {e}"))?;
        let ids: Vec<Uuid> = ider.data.into_iter().map(|s| s.id).collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let fulle = self
            .klient
            .secrets()
            .get_by_ids(SecretsGetRequest { ids })
            .await
            .map_err(|e| format!("Oppføringene fra Bitwarden feilet: {e}"))?;
        Ok(fulle
            .data
            .into_iter()
            .map(|mut s| {
                s.note.zeroize();
                tolk_oppforing(s.id, s.key, s.creation_date, s.value)
            })
            .collect())
    }

    async fn verdier(&self, ids: Vec<Uuid>) -> Result<Vec<(Uuid, Zeroizing<String>)>, String> {
        let svar = self
            .klient
            .secrets()
            .get_by_ids(SecretsGetRequest { ids })
            .await
            .map_err(|e| format!("Verdiene fra Bitwarden feilet: {e}"))?;
        Ok(svar
            .data
            .into_iter()
            .map(|mut s| {
                s.note.zeroize();
                s.key.zeroize();
                (s.id, Zeroizing::new(std::mem::take(&mut s.value)))
            })
            .collect())
    }

    async fn lag(&self, navn: &Navn, verdi: Zeroizing<String>) -> Result<(), String> {
        let mut forespørsel = SecretCreateRequest {
            organization_id: self.organisasjon,
            key: navn.to_string(),
            value: verdi.to_string(),
            note: "Lagt inn av Bitvordr.".into(),
            project_ids: Some(vec![self.prosjekt]),
        };
        drop(verdi);
        let svar = self.klient.secrets().create(&forespørsel).await;
        forespørsel.value.zeroize();
        match svar {
            Ok(mut s) => {
                s.value.zeroize();
                Ok(())
            }
            Err(e) => Err(format!("Bitwarden lagret ikke {navn}: {e}")),
        }
    }
}

/// Prøvelageret. Holder verdiene i minnet slik Bitwarden ville gjort.
#[derive(Default)]
pub struct Minne {
    oppforinger: Mutex<Vec<(Uuid, String, DateTime<Utc>, Zeroizing<String>)>>,
}

impl Minne {
    fn list(&self) -> Vec<Oppforing> {
        self.oppforinger
            .lock()
            .unwrap()
            .iter()
            .map(|(id, n, t, v)| tolk_oppforing(*id, n.clone(), *t, v.to_string()))
            .collect()
    }

    fn verdier(&self, ids: &[Uuid]) -> Vec<(Uuid, Zeroizing<String>)> {
        self.oppforinger
            .lock()
            .unwrap()
            .iter()
            .filter(|(id, ..)| ids.contains(id))
            .map(|(id, _, _, v)| (*id, v.clone()))
            .collect()
    }

    fn lag(&self, navn: &Navn, verdi: Zeroizing<String>) {
        let mut liste = self.oppforinger.lock().unwrap();
        // Strengt stigende tider, så «nyeste gjelder» er entydig også i prøvene.
        let mut tid = Utc::now();
        if let Some(siste) = liste.iter().map(|(_, _, t, _)| *t).max() {
            if tid <= siste {
                tid = siste + chrono::Duration::milliseconds(1);
            }
        }
        liste.push((Uuid::new_v4(), navn.to_string(), tid, verdi));
    }

    /// Bare for prøvene: verdien til den nyeste oppføringen med navnet.
    pub fn nyeste_verdi(&self, navn: &str) -> Option<String> {
        self.oppforinger
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, n, _, _)| n == navn)
            .max_by_key(|(_, _, t, _)| *t)
            .map(|(_, _, _, v)| v.to_string())
    }

    pub fn antall(&self) -> usize {
        self.oppforinger.lock().unwrap().len()
    }
}
