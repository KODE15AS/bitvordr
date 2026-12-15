//! Registeret: hva hver hemmelighet brukes til, og hvor verdien kommer fra.
//!
//! Én JSON-fil per par, `register/<consumer>/<service>/<PAR>.json`, der
//! `PAR` er parets lesbare type. Filene ligger i Git og skrives av agenten
//! som trenger hemmeligheten (`scripts/bestill.py`). De inneholder aldri
//! en verdi. Et par som står i registeret uten å ligge i Bitwarden, er en
//! bestilling: det venter på at et menneske legger inn verdien.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::navn::{Navn, Type};

pub const FORMAL_MAKS: usize = 200;
pub const KILDE_MAKS: usize = 1000;
const LESBAR_MAKS: usize = 500;

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Beskrivelse {
    /// Hva drengen bruker hemmeligheten til. Én setning.
    pub formal: String,
    /// Hvor verdien kommer fra, og hvordan en ny lages.
    #[serde(default)]
    pub kilde: String,
    /// Verdien er vår egen (ikke utstedt av en tjeneste), så Bitvordr kan lage den.
    #[serde(default)]
    pub generer: bool,
    /// Forslag til den lesbare siden, for eksempel brukernavnet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lesbar: Option<String>,
    /// Bare for `shared`: drengene som skal ha filene.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub til: Vec<String>,
    /// Hvem som beskrev eller bestilte.
    #[serde(default)]
    pub av: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dato: Option<NaiveDate>,
    /// Bytte er bedt om på dette tidspunktet. Gjelder til det ligger en nyere verdi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytt: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytt_grunn: Option<String>,
}

#[derive(Default, Debug)]
pub struct Register {
    /// Nøkkelen er `<consumer>/<service>/<PAR>`.
    pub par: BTreeMap<String, Beskrivelse>,
    /// Filer som ikke kunne leses. Bare stien og grunnen, aldri innhold.
    pub feil: Vec<String>,
}

pub fn nokkel(consumer: &str, service: &str, par: &str) -> String {
    format!("{consumer}/{service}/{par}")
}

fn en_linje(s: &str) -> bool {
    !s.contains(['\n', '\r'])
}

/// Sjekker én beskrivelse mot navnet den står under.
pub fn sjekk(navn: &Navn, b: &Beskrivelse) -> Result<(), String> {
    if !navn.typ.er_lesbar() {
        return Err(format!("{} er ikke den lesbare siden i et par", navn.typ));
    }
    let formal = b.formal.trim();
    if formal.is_empty() {
        return Err("formal mangler".into());
    }
    if formal.chars().count() > FORMAL_MAKS || !en_linje(formal) {
        return Err(format!("formal må være én linje på høyst {FORMAL_MAKS} tegn"));
    }
    if b.kilde.chars().count() > KILDE_MAKS {
        return Err(format!("kilde er lengre enn {KILDE_MAKS} tegn"));
    }
    if let Some(l) = &b.lesbar {
        if l.trim().is_empty() || l.chars().count() > LESBAR_MAKS || !en_linje(l) {
            return Err(format!("lesbar må være én linje på høyst {LESBAR_MAKS} tegn"));
        }
    }
    if b.generer && navn.typ == Type::KeyName {
        return Err("en nøkkelfil kan ikke genereres".into());
    }
    if !b.til.is_empty() && navn.consumer != "shared" {
        return Err("til gjelder bare delte hemmeligheter (shared)".into());
    }
    for til in &b.til {
        if til == "shared" || Navn::ny(til, &navn.service, navn.typ).is_err() {
            return Err(format!("ugyldig drengr i til: «{til}»"));
        }
    }
    if b.bytt_grunn.as_deref().is_some_and(|g| g.chars().count() > FORMAL_MAKS || !en_linje(g)) {
        return Err(format!("bytt_grunn må være én linje på høyst {FORMAL_MAKS} tegn"));
    }
    Ok(())
}

fn mapper(sti: &Path) -> Vec<(String, std::path::PathBuf)> {
    let mut ut: Vec<_> = std::fs::read_dir(sti)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(n, _)| !n.starts_with('.'))
        .collect();
    ut.sort();
    ut
}

/// Leser hele registeret. En mappe som mangler, gir et tomt register.
pub fn les(rot: &Path) -> Register {
    let mut r = Register::default();
    for (consumer, c_sti) in mapper(rot).into_iter().filter(|(_, s)| s.is_dir()) {
        for (service, s_sti) in mapper(&c_sti).into_iter().filter(|(_, s)| s.is_dir()) {
            for (fil, f_sti) in mapper(&s_sti) {
                let vis = format!("{consumer}/{service}/{fil}");
                let Some(par) = fil.strip_suffix(".json") else {
                    r.feil.push(format!("{vis}: ikke en .json-fil"));
                    continue;
                };
                let svar = Type::fra_str(par)
                    .ok_or(format!("ukjent type «{par}»"))
                    .and_then(|typ| Navn::ny(&consumer, &service, typ))
                    .and_then(|navn| {
                        let tekst = std::fs::read_to_string(&f_sti).map_err(|e| e.kind().to_string())?;
                        // Meldingen fra serde kan gjengi innhold, så bare stedet tas med.
                        let b: Beskrivelse = serde_json::from_str(&tekst)
                            .map_err(|e| format!("ugyldig innhold (linje {}, kolonne {})", e.line(), e.column()))?;
                        sjekk(&navn, &b).map(|_| b)
                    });
                match svar {
                    Ok(b) => {
                        r.par.insert(nokkel(&consumer, &service, par), b);
                    }
                    Err(e) => r.feil.push(format!("{vis}: {e}")),
                }
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skriv(rot: &Path, sti: &str, innhold: &str) {
        let f = rot.join(sti);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, innhold).unwrap();
    }

    fn mappe(navn: &str) -> std::path::PathBuf {
        let m = std::env::temp_dir().join(format!("bitvordr-register-{navn}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&m);
        std::fs::create_dir_all(&m).unwrap();
        m
    }

    #[test]
    fn leser_gyldige_filer_og_melder_de_andre() {
        let m = mappe("les");
        skriv(&m, "kontakter/gatewayapi/TOKEN-NAME.json", r#"{"formal":"Sender kode på SMS.","kilde":"gatewayapi.com","av":"agent","dato":"2026-12-15"}"#);
        skriv(&m, "shared/opper/TOKEN-NAME.json", r#"{"formal":"Modellbroker.","til":["cadifai","ravnkodr"]}"#);
        skriv(&m, "kontakter/gatewayapi/TOKEN-VALUE.json", r#"{"formal":"Feil side."}"#);
        skriv(&m, "kontakter/postgres/USER.json", r#"{"formal":"Database.","verdi":"skal-aldri-staa-her"}"#);
        skriv(&m, "kontakter/tjeneste/TOKEN-NAME.json", r#"{"formal":""}"#);
        skriv(&m, "Kontakter/x/USER.json", r#"{"formal":"Stor bokstav i drengen."}"#);
        skriv(&m, "nokkel/hendelser/TOKEN-NAME.json", r#"{"formal":"Ikke delt.","til":["epost"]}"#);
        skriv(&m, "studio/github-app/KEY-NAME.json", r#"{"formal":"Nøkkelfil.","generer":true}"#);
        let r = les(&m);
        assert_eq!(r.par.keys().collect::<Vec<_>>(), vec!["kontakter/gatewayapi/TOKEN-NAME", "shared/opper/TOKEN-NAME"]);
        assert_eq!(r.par["kontakter/gatewayapi/TOKEN-NAME"].kilde, "gatewayapi.com");
        assert_eq!(r.par["shared/opper/TOKEN-NAME"].til, vec!["cadifai", "ravnkodr"]);
        assert_eq!(r.feil.len(), 6, "{:?}", r.feil);
        // Feilene sier hvilken fil og hvorfor, aldri innholdet.
        assert!(!r.feil.join(" ").contains("skal-aldri-staa-her"));
        std::fs::remove_dir_all(&m).unwrap();
    }

    #[test]
    fn mappe_som_mangler_gir_tomt_register() {
        let r = les(Path::new("/finnes/ikke/register"));
        assert!(r.par.is_empty() && r.feil.is_empty());
    }

    #[test]
    fn bytt_er_et_tidspunkt() {
        let m = mappe("bytt");
        skriv(&m, "kontakter/gatewayapi/TOKEN-NAME.json", r#"{"formal":"Sender kode på SMS.","bytt":"2026-12-15T12:00:00Z","bytt_grunn":"Utløper 1. januar."}"#);
        let r = les(&m);
        assert!(r.feil.is_empty(), "{:?}", r.feil);
        assert!(r.par["kontakter/gatewayapi/TOKEN-NAME"].bytt.is_some());
        std::fs::remove_dir_all(&m).unwrap();
    }
}
