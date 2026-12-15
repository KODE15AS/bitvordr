use std::process::ExitCode;
use std::time::Duration;

use bitvordr::innlogging::Innlogging;
use bitvordr::lager::{Bitwarden, Lager, Minne};
use bitvordr::levering::Levering;
use bitvordr::{Modus, Tilstand, app};
use tracing_subscriber::EnvFilter;
use zeroize::Zeroizing;

/// Tilgangstokenet leveres som Compose-secret, aldri som miljøvariabel.
const TOKEN_FIL: &str = "/run/secrets/bws_token";
/// Kø og leveringsstatus, uten verdier.
const TILSTAND_FIL: &str = "/data/tilstand.json";
/// Leveringsskriptet på verten. Mappen er montert fra verten med 700.
const LEVERER_SOCKET: &str = "/run/bitvordr/leverer.sock";

#[tokio::main]
async fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false).init();

    match std::env::args().nth(1).as_deref() {
        None => tjener().await,
        Some("helse") => helse().await,
        Some(_) => {
            eprintln!("Bruk: bitvordr [helse]");
            ExitCode::from(2)
        }
    }
}

/// For healthcheck i Compose: spør den åpne lytteren.
async fn helse() -> ExitCode {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let Ok(mut s) = tokio::net::TcpStream::connect("127.0.0.1:8000").await else {
        return ExitCode::from(1);
    };
    let _ = s.write_all(b"GET /healthz HTTP/1.0\r\n\r\n").await;
    let mut svar = Vec::new();
    let _ = s.read_to_end(&mut svar).await;
    if svar.starts_with(b"HTTP/1.0 200") || svar.starts_with(b"HTTP/1.1 200") { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

async fn koble() -> Result<Lager, String> {
    let token = std::fs::read_to_string(TOKEN_FIL)
        .map(|t| Zeroizing::new(t.trim().to_string()))
        .map_err(|_| format!("Fant ikke tilgangstokenet i {TOKEN_FIL}."))?;
    if token.is_empty() {
        return Err(format!("Tilgangstokenet i {TOKEN_FIL} er tomt."));
    }
    let prosjekt = std::env::var("BWS_PROSJEKT").unwrap_or_else(|_| "Prosjekt Bitvordr".into());
    Bitwarden::koble(token, &prosjekt).await.map(Lager::Bitwarden)
}

async fn tjener() -> ExitCode {
    let prove = std::env::var("LAGER").as_deref() == Ok("minne");
    let levering = if prove {
        Levering::i_minnet()
    } else {
        match Levering::fra_fil(TILSTAND_FIL.into()) {
            Ok(l) => l,
            Err(e) => {
                tracing::error!("{e}");
                return ExitCode::from(1);
            }
        }
    };
    let inn = match Innlogging::fra_miljo() {
        Ok(i) => i,
        Err(e) => {
            tracing::error!("OIDC_TILBAKE: {e}");
            return ExitCode::from(1);
        }
    };
    let tilstand = if prove {
        tracing::warn!("LAGER=minne: prøvelager i minnet. Ingenting lagres i Bitwarden.");
        Tilstand::bygg(Ok(Lager::Minne(Minne::default())), levering, inn)
    } else {
        Tilstand::bygg(Err("Kobler til Bitwarden.".into()), levering, inn)
    };

    if !prove {
        let t = tilstand.clone();
        tokio::spawn(async move {
            let mut pause = Duration::from_secs(5);
            loop {
                match koble().await {
                    Ok(l) => {
                        t.sett_lager(Ok(l)).await;
                        break;
                    }
                    Err(e) => {
                        tracing::error!("{} Prøver igjen om {} s.", e.trim_end_matches('.').to_string() + ".", pause.as_secs());
                        t.sett_lager(Err(e)).await;
                    }
                }
                tokio::time::sleep(pause).await;
                pause = (pause * 2).min(Duration::from_secs(300));
            }
        });
    }

    let Ok(web) = tokio::net::TcpListener::bind("0.0.0.0:8000").await else {
        tracing::error!("Kunne ikke lytte på port 8000.");
        return ExitCode::from(1);
    };
    tracing::info!("Lytter på 8000 (åpen side, skriving krever innlogging gjennom Kontakter).");

    // Skriving uten innlogging finnes bare med prøvelageret.
    let full = if prove {
        let Ok(l) = tokio::net::TcpListener::bind("0.0.0.0:8001").await else {
            tracing::error!("Kunne ikke lytte på port 8001.");
            return ExitCode::from(1);
        };
        tracing::warn!("Prøveutgave: lytter på 8001 uten innlogging.");
        let app = app(tilstand.clone(), Modus::Full);
        Some(tokio::spawn(async move { axum::serve(l, app).with_graceful_shutdown(stopp()).await }))
    } else {
        None
    };

    let leverer = match leverer_socket() {
        Ok(Some(l)) => {
            tracing::info!("Leveringskanalen: {LEVERER_SOCKET}.");
            let app = app(tilstand.clone(), Modus::Leverer);
            Some(tokio::spawn(async move { axum::serve(l, app).with_graceful_shutdown(stopp()).await }))
        }
        Ok(None) => {
            tracing::warn!("Fant ikke mappen til {LEVERER_SOCKET}. Levering er av.");
            None
        }
        Err(e) => {
            tracing::error!("{e}");
            return ExitCode::from(1);
        }
    };

    let svar = axum::serve(web, app(tilstand, Modus::Web)).with_graceful_shutdown(stopp()).await;
    for l in [full, leverer].into_iter().flatten() {
        let _ = l.await;
    }
    match svar {
        Ok(_) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(1),
    }
}

fn leverer_socket() -> Result<Option<tokio::net::UnixListener>, String> {
    use std::os::unix::fs::PermissionsExt;
    let sti = std::path::Path::new(LEVERER_SOCKET);
    if !sti.parent().is_some_and(|d| d.is_dir()) {
        return Ok(None);
    }
    let _ = std::fs::remove_file(sti);
    let l = tokio::net::UnixListener::bind(sti).map_err(|e| format!("Kunne ikke lage {LEVERER_SOCKET}: {e}"))?;
    std::fs::set_permissions(sti, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    Ok(Some(l))
}

async fn stopp() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("SIGTERM");
    tokio::select! {
        _ = term.recv() => {},
        _ = tokio::signal::ctrl_c() => {},
    }
}
