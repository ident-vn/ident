use std::net::{IpAddr, SocketAddr};

use axum::http::HeaderMap;
use axum::http::header::{ACCEPT, ACCEPT_LANGUAGE, HOST, USER_AGENT};

use crate::config::Config;

pub const REAL_IP_HEADER: &str = "x-real-ip";
pub const FORWARDED_PROTO_HEADER: &str = "x-forwarded-proto";
pub const CLIENT_PROTOCOL_HEADER: &str = "x-client-protocol";
pub const CLIENT_TLS_HEADER: &str = "x-client-tls";

#[derive(Debug, Clone)]
pub struct ClientInfo {
    pub ip: IpAddr,
    pub scheme: Option<String>,
    pub protocol: Option<String>,
    pub tls: Option<String>,
    pub user_agent: Option<String>,
    pub accept_language: Option<String>,
    pub host: Option<String>,
    pub wants_html: bool,
}

impl ClientInfo {
    pub fn from_request(config: &Config, peer: SocketAddr, headers: &HeaderMap) -> Self {
        let peer_ip = peer.ip().to_canonical();
        let trusted = config.is_trusted_proxy(peer_ip);

        let forwarded_ip = trusted
            .then(|| header(headers, REAL_IP_HEADER))
            .flatten()
            .and_then(|value| value.trim().parse::<IpAddr>().ok())
            .map(|ip| ip.to_canonical());

        let proxy_header = |name: &str| trusted.then(|| header(headers, name)).flatten();

        Self {
            ip: forwarded_ip.unwrap_or(peer_ip),
            scheme: proxy_header(FORWARDED_PROTO_HEADER).map(|v| v.to_ascii_lowercase()),
            protocol: proxy_header(CLIENT_PROTOCOL_HEADER),
            tls: proxy_header(CLIENT_TLS_HEADER).filter(|v| !v.is_empty()),
            user_agent: header(headers, USER_AGENT.as_str()),
            accept_language: header(headers, ACCEPT_LANGUAGE.as_str()),
            host: header(headers, HOST.as_str()),
            wants_html: accepts_html(headers),
        }
    }

    pub fn version(&self) -> u8 {
        if self.ip.is_ipv4() { 4 } else { 6 }
    }
}

fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn accepts_html(headers: &HeaderMap) -> bool {
    headers
        .get_all(ACCEPT)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|item| {
            let mut parts = item.split(';');
            let media = parts.next().unwrap_or("").trim();
            let rejected = parts.any(|param| {
                let param = param.trim().replace(' ', "");
                param == "q=0" || param == "q=0.0" || param == "q=0.00" || param == "q=0.000"
            });
            !rejected
                && (media.eq_ignore_ascii_case("text/html")
                    || media.eq_ignore_ascii_case("application/xhtml+xml"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Cidr;
    use axum::http::HeaderValue;

    fn config() -> Config {
        Config {
            listen_addr: "[::]:8080".parse().unwrap(),
            domain: "ident.vn".into(),
            trusted_proxies: vec![
                Cidr::parse("127.0.0.1/8").unwrap(),
                Cidr::parse("::1").unwrap(),
            ],
            https_redirect: true,
        }
    }

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.append(*name, HeaderValue::from_static(value));
        }
        map
    }

    #[test]
    fn uses_peer_address_without_proxy() {
        let info = ClientInfo::from_request(
            &config(),
            "203.0.113.7:5000".parse().unwrap(),
            &headers(&[("x-real-ip", "198.51.100.1")]),
        );
        assert_eq!(info.ip, "203.0.113.7".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn trusts_real_ip_from_trusted_proxy() {
        let info = ClientInfo::from_request(
            &config(),
            "127.0.0.1:5000".parse().unwrap(),
            &headers(&[("x-real-ip", "2001:db8::1"), ("x-forwarded-proto", "HTTPS")]),
        );
        assert_eq!(info.ip, "2001:db8::1".parse::<IpAddr>().unwrap());
        assert_eq!(info.version(), 6);
        assert_eq!(info.scheme.as_deref(), Some("https"));
    }

    #[test]
    fn unwraps_ipv4_mapped_addresses() {
        let info = ClientInfo::from_request(
            &config(),
            "[::ffff:203.0.113.9]:5000".parse().unwrap(),
            &HeaderMap::new(),
        );
        assert_eq!(info.ip, "203.0.113.9".parse::<IpAddr>().unwrap());
        assert_eq!(info.version(), 4);
    }

    #[test]
    fn detects_browsers_by_accept_header() {
        let browser = headers(&[("accept", "text/html,application/xhtml+xml,*/*;q=0.8")]);
        assert!(accepts_html(&browser));
        assert!(!accepts_html(&headers(&[("accept", "*/*")])));
        assert!(!accepts_html(&HeaderMap::new()));
        assert!(!accepts_html(&headers(&[(
            "accept",
            "text/html;q=0, text/plain"
        )])));
    }
}
