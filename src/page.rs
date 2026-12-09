use axum::http::Version;

use crate::client::ClientInfo;
use crate::config::Config;

const TEMPLATE: &str = include_str!("../templates/index.html");

pub fn render(config: &Config, client: &ClientInfo, version: Version) -> String {
    let ip = client.ip.to_string();
    let ip_version = client.version().to_string();
    let protocol = describe_protocol(client, version);
    let accept_language = client.accept_language.clone().unwrap_or_else(|| "—".into());
    let user_agent = client.user_agent.clone().unwrap_or_else(|| "—".into());

    render_template(TEMPLATE, |key| match key {
        "IP" => Some(ip.as_str()),
        "IP_VERSION" => Some(ip_version.as_str()),
        "DOMAIN" => Some(config.domain.as_str()),
        "PROTOCOL" => Some(protocol.as_str()),
        "ACCEPT_LANGUAGE" => Some(accept_language.as_str()),
        "USER_AGENT" => Some(user_agent.as_str()),
        _ => None,
    })
}

fn describe_protocol(client: &ClientInfo, version: Version) -> String {
    let http = client
        .protocol
        .clone()
        .unwrap_or_else(|| format!("{version:?}"));
    let http = http.strip_suffix(".0").unwrap_or(&http).to_string();

    match client.tls.as_deref() {
        Some(tls) => format!("{http} · {}", describe_tls(tls)),
        None if client.scheme.as_deref() == Some("https") => format!("{http} · TLS"),
        None => http,
    }
}

fn describe_tls(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    match lower.strip_prefix("tls") {
        Some(rest) => format!("TLS {}", rest.trim_start_matches(['v', ' '])),
        None => raw.to_string(),
    }
}

fn render_template<'a>(template: &str, lookup: impl Fn(&str) -> Option<&'a str>) -> String {
    let mut out = String::with_capacity(template.len() + 256);
    let mut rest = template;

    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("}}") {
            Some(end) => {
                let key = after[..end].trim();
                match lookup(key) {
                    Some(value) => out.push_str(&escape_html(value)),
                    None => out.push_str(&rest[start..start + 2 + end + 2]),
                }
                rest = &after[end + 2..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_in_a_single_pass() {
        let rendered = render_template("a {{X}} b {{Y}} {{UNKNOWN}}", |key| match key {
            "X" => Some("{{Y}}"),
            "Y" => Some("<y>"),
            _ => None,
        });
        assert_eq!(rendered, "a {{Y}} b &lt;y&gt; {{UNKNOWN}}");
    }

    #[test]
    fn escapes_html() {
        assert_eq!(
            escape_html(r#"<a href="x">'&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;"
        );
    }

    #[test]
    fn describes_tls_versions() {
        assert_eq!(describe_tls("tls1.3"), "TLS 1.3");
        assert_eq!(describe_tls("TLSv1.2"), "TLS 1.2");
    }
}
