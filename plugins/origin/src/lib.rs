//! Public gateway origins. Parsing never resolves a hostname or opens a socket.

mod policy;

use hexu_origin::{PUBLIC_ORIGIN, PublicOrigin};
use hexu_plugin_api::host::{Context, Exports, Plugin};
use std::{io, sync::Arc};
use url::{Host, Url};

pub struct GatewayOrigin;

impl Plugin for GatewayOrigin {
    fn id(&self) -> &'static str {
        "gateway-origin"
    }

    fn mount(&self, _: Context<'_>) -> io::Result<Exports> {
        let mut exports = Exports::default();
        exports.provide(PUBLIC_ORIGIN, Arc::new(GatewayOrigin))?;
        Ok(exports)
    }
}

impl PublicOrigin for GatewayOrigin {
    fn parse(&self, value: &str) -> Option<Url> {
        // Check the raw authority before URL normalization can discard empty
        // credentials, dot segments or control characters.
        let (_, rest) = value.split_once("://")?;
        let authority = rest.strip_suffix('/').unwrap_or(rest);
        if authority.is_empty()
            || authority.contains(['/', '\\', '@', '?', '#'])
            || authority.ends_with(':')
            || value.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return None;
        }
        let url = Url::parse(value).ok()?;
        let loopback = match url.host()? {
            Host::Domain(host) => host == "localhost",
            Host::Ipv4(ip) => ip.is_loopback(),
            Host::Ipv6(ip) => ip.is_loopback(),
        };
        policy::permits_transport(
            url.scheme() == "https",
            url.scheme() == "http",
            loopback,
            url.port() == Some(0),
        )
        .then_some(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_https_and_loopback_http_origins() {
        for (input, normalized) in [
            (
                "https://DAEMON.example.com:443/",
                "https://daemon.example.com/",
            ),
            (
                "https://daemon.example.com:9443",
                "https://daemon.example.com:9443/",
            ),
            ("http://localhost:8080", "http://localhost:8080/"),
            ("http://127.0.0.1", "http://127.0.0.1/"),
            ("http://[::1]", "http://[::1]/"),
        ] {
            assert_eq!(GatewayOrigin.parse(input).unwrap().as_str(), normalized);
        }
    }

    #[test]
    fn rejects_unsafe_and_ambiguous_origins() {
        for input in [
            "",
            "daemon.example.com",
            "ftp://daemon.example.com",
            "https:///daemon.example.com",
            "http://daemon.example.com",
            "http://localhost.example.com",
            "https://a:b@daemon.example.com",
            "https://@daemon.example.com",
            "https://daemon.example.com/?",
            "https://daemon.example.com/#",
            "https://daemon.example.com/.",
            "https://daemon.example.com/proxy",
            "https://daemon.example.com:0",
            "https://daemon.example.com:",
            "https://daemon.example.com:65536",
            "https://daemon.example.com\t",
            "https://daemon.example.com\\proxy",
        ] {
            assert!(GatewayOrigin.parse(input).is_none(), "{input:?}");
        }
    }
}
