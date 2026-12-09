use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{ConnectInfo, State};
use axum::http::header::{
    ACCESS_CONTROL_ALLOW_ORIGIN, CACHE_CONTROL, CONTENT_TYPE, LOCATION, REFERRER_POLICY, VARY,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Version};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::client::ClientInfo;
use crate::config::Config;
use crate::page;

const TEXT_PLAIN: &str = "text/plain; charset=utf-8";
const TEXT_HTML: &str = "text/html; charset=utf-8";
const APPLICATION_JSON: &str = "application/json";

#[derive(Serialize)]
struct IpResponse {
    ip: String,
    version: u8,
}

pub async fn index(
    State(config): State<Arc<Config>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    version: Version,
    headers: HeaderMap,
) -> Response {
    let client = ClientInfo::from_request(&config, peer, &headers);

    if !client.wants_html {
        return respond(StatusCode::OK, TEXT_PLAIN, format!("{}\n", client.ip), true);
    }

    if config.https_redirect
        && client.scheme.as_deref() == Some("http")
        && let Some(host) = client.host.as_deref().filter(|host| is_valid_host(host))
        && let Ok(location) = HeaderValue::from_str(&format!("https://{host}/"))
    {
        let mut response = StatusCode::PERMANENT_REDIRECT.into_response();
        response.headers_mut().insert(LOCATION, location);
        apply_common_headers(response.headers_mut(), false);
        return response;
    }

    let html = page::render(&config, &client, version);
    let mut response = respond(StatusCode::OK, TEXT_HTML, html, false);
    response
        .headers_mut()
        .insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    response
}

pub async fn json(
    State(config): State<Arc<Config>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let client = ClientInfo::from_request(&config, peer, &headers);
    let body = IpResponse {
        ip: client.ip.to_string(),
        version: client.version(),
    };
    let body = serde_json::to_string(&body).unwrap_or_else(|_| "{}".into());
    respond(StatusCode::OK, APPLICATION_JSON, format!("{body}\n"), true)
}

pub async fn health() -> Response {
    respond(StatusCode::OK, TEXT_PLAIN, "ok\n".into(), false)
}

pub async fn not_found() -> Response {
    respond(
        StatusCode::NOT_FOUND,
        TEXT_PLAIN,
        "not found\n".into(),
        false,
    )
}

fn respond(status: StatusCode, content_type: &'static str, body: String, cors: bool) -> Response {
    let mut response = (status, body).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    apply_common_headers(headers, cors);
    response
}

fn apply_common_headers(headers: &mut HeaderMap, cors: bool) {
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(VARY, HeaderValue::from_static("Accept"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    if cors {
        headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    }
}

fn is_valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 255
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_hosts() {
        assert!(is_valid_host("ident.vn"));
        assert!(is_valid_host("4.ident.vn:8080"));
        assert!(is_valid_host("[2001:db8::1]"));
        assert!(!is_valid_host("evil.com/\r\nx"));
        assert!(!is_valid_host(""));
    }
}
