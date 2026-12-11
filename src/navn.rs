//! Navnestandarden `<consumer>/<service>/<TYPE>` og de ti typene.

use std::fmt;

/// Parene: lesbart navn først, hemmelig verdi sist.
pub const PAR: [(Type, Type); 5] = [
    (Type::User, Type::Pass),
    (Type::ApiKey, Type::ApiSecret),
    (Type::TokenName, Type::TokenValue),
    (Type::SecretName, Type::SecretValue),
    (Type::KeyName, Type::KeyFile),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Type {
    User,
    Pass,
    ApiKey,
    ApiSecret,
    TokenName,
    TokenValue,
    SecretName,
    SecretValue,
    KeyName,
    KeyFile,
}

impl Type {
    pub const ALLE: [Type; 10] = [
        Type::User,
        Type::Pass,
        Type::ApiKey,
        Type::ApiSecret,
        Type::TokenName,
        Type::TokenValue,
        Type::SecretName,
        Type::SecretValue,
        Type::KeyName,
        Type::KeyFile,
    ];

    pub fn som_str(self) -> &'static str {
        match self {
            Type::User => "USER",
            Type::Pass => "PASS",
            Type::ApiKey => "API-KEY",
            Type::ApiSecret => "API-SECRET",
            Type::TokenName => "TOKEN-NAME",
            Type::TokenValue => "TOKEN-VALUE",
            Type::SecretName => "SECRET-NAME",
            Type::SecretValue => "SECRET-VALUE",
            Type::KeyName => "KEY-NAME",
            Type::KeyFile => "KEY-FILE",
        }
    }

    pub fn fra_str(s: &str) -> Option<Type> {
        Type::ALLE.into_iter().find(|t| t.som_str() == s)
    }

    /// Lesbare typer vises i UI-et. Hemmelige typer vises aldri.
    pub fn er_lesbar(self) -> bool {
        PAR.iter().any(|(l, _)| *l == self)
    }

    pub fn makker(self) -> Type {
        for (l, h) in PAR {
            if l == self {
                return h;
            }
            if h == self {
                return l;
            }
        }
        unreachable!("alle typer står i PAR")
    }

    /// Parets lesbare type, uansett hvilken side `self` er.
    pub fn lesbar_side(self) -> Type {
        if self.er_lesbar() { self } else { self.makker() }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.som_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Navn {
    pub consumer: String,
    pub service: String,
    pub typ: Type,
}

impl Navn {
    pub fn ny(consumer: &str, service: &str, typ: Type) -> Result<Navn, String> {
        if !er_ledd(consumer) {
            return Err(format!("Ugyldig drengr: «{consumer}». Bruk små bokstaver, tall og bindestrek."));
        }
        if !er_ledd(service) {
            return Err(format!("Ugyldig tjeneste: «{service}». Bruk små bokstaver, tall og bindestrek."));
        }
        Ok(Navn { consumer: consumer.to_string(), service: service.to_string(), typ })
    }

    pub fn tolk(s: &str) -> Result<Navn, String> {
        let ledd: Vec<&str> = s.split('/').collect();
        let [consumer, service, typ] = ledd[..] else {
            return Err(format!("«{s}» har ikke formen <consumer>/<service>/<TYPE>."));
        };
        let typ = Type::fra_str(typ).ok_or_else(|| format!("Ukjent type: «{typ}»."))?;
        Navn::ny(consumer, service, typ)
    }

    pub fn makker(&self) -> Navn {
        Navn { consumer: self.consumer.clone(), service: self.service.clone(), typ: self.typ.makker() }
    }
}

impl fmt::Display for Navn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.consumer, self.service, self.typ)
    }
}

/// Små bokstaver og tall, med enkle bindestreker mellom ord.
fn er_ledd(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 60
        && s.split('-').all(|ord| !ord.is_empty() && ord.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

#[cfg(test)]
mod prover {
    use super::*;

    #[test]
    fn tolker_gyldige_navn() {
        let n = Navn::tolk("web-gateway/tailscale/TOKEN-VALUE").unwrap();
        assert_eq!(n.consumer, "web-gateway");
        assert_eq!(n.service, "tailscale");
        assert_eq!(n.typ, Type::TokenValue);
        assert_eq!(n.to_string(), "web-gateway/tailscale/TOKEN-VALUE");
        assert!(Navn::tolk("shared/postgres-raven/USER").is_ok());
    }

    #[test]
    fn avviser_ugyldige_navn() {
        for s in [
            "web-gateway/tailscale",
            "web-gateway/tailscale/token-value",
            "Web-gateway/tailscale/USER",
            "web_gateway/tailscale/USER",
            "drengr-/tailscale/USER",
            "a//USER",
            "a/b/USER/x",
            "web-gateway__tailscale__USER",
            "a/b/PASSWORD",
        ] {
            assert!(Navn::tolk(s).is_err(), "{s} skulle vært avvist");
        }
    }

    #[test]
    fn typene_er_i_par() {
        assert_eq!(Type::ALLE.len(), 10);
        for t in Type::ALLE {
            assert_eq!(t.makker().makker(), t);
            assert_ne!(t.er_lesbar(), t.makker().er_lesbar());
        }
        assert_eq!(Type::Pass.lesbar_side(), Type::User);
        assert_eq!(Type::KeyFile.makker(), Type::KeyName);
    }
}
