//! Serverer flaten fra `frontend/dist`, bygget inn i programmet.

use axum::http::{Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "frontend/dist"]
struct Flate;

fn innholdstype(sti: &str) -> &'static str {
    match sti.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

pub async fn tjen(metode: Method, uri: Uri) -> Response {
    if metode != Method::GET && metode != Method::HEAD {
        return (StatusCode::METHOD_NOT_ALLOWED, "Ikke tillatt.").into_response();
    }
    let sti = uri.path().trim_start_matches('/');
    let sti = if sti.is_empty() { "index.html" } else { sti };
    match Flate::get(sti) {
        Some(fil) => {
            let cache = if sti.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, innholdstype(sti)),
                    (header::CACHE_CONTROL, cache),
                    (header::REFERRER_POLICY, "no-referrer"),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                    (header::X_FRAME_OPTIONS, "DENY"),
                ],
                fil.data.into_owned(),
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "Finnes ikke.").into_response(),
    }
}
