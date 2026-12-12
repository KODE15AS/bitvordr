//! Oversikten over parene. Den nyeste oppføringen med et navn gjelder.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::lager::Oppforing;
use crate::navn::{Navn, Type};

#[derive(Debug, Serialize, PartialEq)]
pub struct Side {
    /// Oppføringen som gjelder. Vises ikke.
    #[serde(skip)]
    pub id: uuid::Uuid,
    /// Den lesbare verdien. Er aldri med for den hemmelige siden.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdi: Option<String>,
    pub opprettet: DateTime<Utc>,
    /// Antall oppføringer med navnet. Over 1 betyr at det ligger reserver.
    pub versjoner: usize,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Par {
    pub consumer: String,
    pub service: String,
    pub lesbar_type: &'static str,
    pub hemmelig_type: &'static str,
    pub lesbar: Option<Side>,
    pub hemmelig: Option<Side>,
    /// Fylles ut av API-et fra leveringsstatusen.
    pub leveringer: Vec<Leveringsstatus>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Leveringsstatus {
    pub til: String,
    /// `levert`, `i_ko` eller `feilet`.
    pub tilstand: &'static str,
    pub tid: Option<DateTime<Utc>>,
    /// Det som er levert, er den nyeste versjonen av begge sidene.
    pub gjeldende: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub melding: Option<String>,
}

impl Par {
    pub fn nyeste_ider(&self) -> Vec<uuid::Uuid> {
        [&self.lesbar, &self.hemmelig].iter().filter_map(|s| s.as_ref().map(|s| s.id)).collect()
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Oversikt {
    pub par: Vec<Par>,
    /// Navn i prosjektet som ikke følger standarden. Bare antallet vises.
    pub utenfor_standard: usize,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Struktur {
    pub drengir: Vec<Gruppe>,
    pub tjenester: Vec<Gruppe>,
    /// Navnene etter standarden. Uten lesbare verdier og datoer.
    pub navn: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Gruppe {
    pub navn: String,
    pub medlemmer: Vec<String>,
}

pub fn lag(oppforinger: &[Oppforing]) -> Oversikt {
    let mut utenfor_standard = 0;
    let mut per_navn: BTreeMap<Navn, Vec<&Oppforing>> = BTreeMap::new();
    for o in oppforinger {
        match Navn::tolk(&o.navn) {
            Ok(n) => per_navn.entry(n).or_default().push(o),
            Err(_) => utenfor_standard += 1,
        }
    }

    let side = |navn: &Navn| -> Option<Side> {
        let liste = per_navn.get(navn)?;
        let nyeste = liste.iter().max_by_key(|o| o.opprettet)?;
        Some(Side {
            id: nyeste.id,
            verdi: if navn.typ.er_lesbar() { nyeste.lesbar.clone() } else { None },
            opprettet: nyeste.opprettet,
            versjoner: liste.len(),
        })
    };

    let nokler: BTreeSet<(String, String, Type)> = per_navn
        .keys()
        .map(|n| (n.consumer.clone(), n.service.clone(), n.typ.lesbar_side()))
        .collect();

    let par = nokler
        .into_iter()
        .map(|(consumer, service, lesbar_type)| {
            let lesbart = Navn { consumer: consumer.clone(), service: service.clone(), typ: lesbar_type };
            let hemmelig = lesbart.makker();
            Par {
                lesbar_type: lesbar_type.som_str(),
                hemmelig_type: hemmelig.typ.som_str(),
                lesbar: side(&lesbart),
                hemmelig: side(&hemmelig),
                leveringer: Vec::new(),
                consumer,
                service,
            }
        })
        .collect();

    Oversikt { par, utenfor_standard }
}

/// Det offentlige utsnittet: hvilke drengir, tjenester og navn som finnes.
pub fn struktur(oppforinger: &[Oppforing]) -> Struktur {
    let mut drengir: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut tjenester: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut navn = BTreeSet::new();
    for n in oppforinger.iter().filter_map(|o| Navn::tolk(&o.navn).ok()) {
        navn.insert(n.to_string());
        drengir.entry(n.consumer.clone()).or_default().insert(n.service.clone());
        tjenester.entry(n.service).or_default().insert(n.consumer);
    }
    let grupper = |m: BTreeMap<String, BTreeSet<String>>| {
        m.into_iter().map(|(navn, s)| Gruppe { navn, medlemmer: s.into_iter().collect() }).collect()
    };
    Struktur { drengir: grupper(drengir), tjenester: grupper(tjenester), navn: navn.into_iter().collect() }
}

#[cfg(test)]
mod prover {
    use super::*;
    use chrono::TimeZone;

    fn o(navn: &str, sek: i64, lesbar: Option<&str>) -> Oppforing {
        Oppforing {
            id: uuid::Uuid::new_v4(),
            navn: navn.into(),
            opprettet: Utc.timestamp_opt(sek, 0).unwrap(),
            lesbar: lesbar.map(String::from),
        }
    }

    #[test]
    fn nyeste_gjelder_og_reserver_telles() {
        let liste = vec![
            o("kontakter/postgres-raven/USER", 10, Some("kontakter")),
            o("kontakter/postgres-raven/PASS", 10, None),
            o("kontakter/postgres-raven/PASS", 30, None),
            o("kontakter/postgres-raven/USER", 20, Some("kontakter2")),
        ];
        let ov = lag(&liste);
        assert_eq!(ov.par.len(), 1);
        let p = &ov.par[0];
        assert_eq!(p.lesbar_type, "USER");
        assert_eq!(p.hemmelig_type, "PASS");
        let l = p.lesbar.as_ref().unwrap();
        assert_eq!(l.verdi.as_deref(), Some("kontakter2"));
        assert_eq!(l.versjoner, 2);
        let h = p.hemmelig.as_ref().unwrap();
        assert_eq!(h.verdi, None);
        assert_eq!(h.opprettet.timestamp(), 30);
        assert_eq!(h.versjoner, 2);
    }

    #[test]
    fn ufullstendige_par_og_navn_utenfor_standarden() {
        let liste = vec![
            o("web-gateway/tailscale/TOKEN-VALUE", 1, None),
            o("nokkel/opper/API-KEY", 1, Some("nokkel-1")),
            o("drengr-gammel__ting__PASS", 1, None),
            o("rot", 1, None),
        ];
        let ov = lag(&liste);
        assert_eq!(ov.utenfor_standard, 2);
        assert_eq!(ov.par.len(), 2);
        let tok = ov.par.iter().find(|p| p.service == "tailscale").unwrap();
        assert_eq!(tok.lesbar_type, "TOKEN-NAME");
        assert!(tok.lesbar.is_none());
        assert!(tok.hemmelig.is_some());
        let api = ov.par.iter().find(|p| p.service == "opper").unwrap();
        assert!(api.hemmelig.is_none());
    }

    #[test]
    fn struktur_viser_navn_men_ikke_lesbare_verdier_eller_datoer() {
        let liste = vec![
            o("kontakter/postgres-raven/USER", 1, Some("kontakter-bruker")),
            o("kontakter/gatewayapi/TOKEN-VALUE", 1, None),
            o("kontakter/gatewayapi/TOKEN-VALUE", 2, None),
            o("nokkel/gatewayapi/TOKEN-VALUE", 1, None),
            o("drengr-gammel__ting__PASS", 1, None),
        ];
        let s = struktur(&liste);
        assert_eq!(s.drengir.len(), 2);
        assert_eq!(s.drengir[0].navn, "kontakter");
        assert_eq!(s.drengir[0].medlemmer, vec!["gatewayapi", "postgres-raven"]);
        assert_eq!(s.tjenester[0].navn, "gatewayapi");
        assert_eq!(s.tjenester[0].medlemmer, vec!["kontakter", "nokkel"]);
        assert_eq!(
            s.navn,
            vec!["kontakter/gatewayapi/TOKEN-VALUE", "kontakter/postgres-raven/USER", "nokkel/gatewayapi/TOKEN-VALUE"]
        );
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("kontakter-bruker") && !json.contains("opprettet") && !json.contains("gammel"));
    }
}
