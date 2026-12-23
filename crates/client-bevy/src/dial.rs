//! Finding the server: reading the address a player types, and opening the
//! connection to it.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::rustls::crypto::aws_lc_rs;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

const PLAIN: &str = "plain://";
const PLAIN_PORT: u16 = 7070;
const TLS_PORT: u16 = 443;
/// For each address a name has: many homes have an IPv6 that leads nowhere,
/// and the next address may well answer.
const REACH_WAIT: Duration = Duration::from_secs(3);
const TLS_WAIT: Duration = Duration::from_secs(8);

/// Where a server is. A name such as `barrow.example.com` is reached over
/// TLS, and an IP address or `localhost` is not, since neither can have a
/// certificate. `plain://` ahead of a name turns TLS off for it. The game
/// never falls back to an open connection by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Address {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) tls: bool,
}

impl Address {
    pub(crate) fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let (open, rest) = match text.strip_prefix(PLAIN) {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (host, port) = if rest.parse::<IpAddr>().is_ok() {
            (rest, None)
        } else {
            match rest.rsplit_once(':') {
                Some((host, port)) => (host, Some(port.parse().ok()?)),
                None => (rest, None),
            }
        };
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let allowed = |ch: char| ch.is_ascii_alphanumeric() || "-._:".contains(ch);
        if host.is_empty() || !host.chars().all(allowed) {
            return None;
        }
        let numbered = host.parse::<IpAddr>().is_ok();
        let tls = !open && !numbered && !host.eq_ignore_ascii_case("localhost");
        let usual = if tls { TLS_PORT } else { PLAIN_PORT };
        Some(Self {
            host: host.into(),
            port: port.unwrap_or(usual),
            tls,
        })
    }
}

pub(crate) trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

pub(crate) async fn dial(text: &str) -> Result<Box<dyn Stream>, String> {
    let Some(address) = Address::read(text) else {
        return Err(format!("{text} is not a server address."));
    };
    let host = &address.host;
    let found = tokio::net::lookup_host((host.as_str(), address.port))
        .await
        .map_err(|_| format!("There is no server called {host}. Check the address."))?;
    let stream = reach(found)
        .await
        .map_err(|why| format!("Cannot reach a server at {host} ({why})."))?;
    let _ = stream.set_nodelay(true);
    if !address.tls {
        return Ok(Box::new(stream));
    }
    let name = ServerName::try_from(host.clone())
        .map_err(|_| format!("{host} is not a server address."))?;
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let config = ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|err| format!("No secure connection to {host} ({err})."))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let greeting = TlsConnector::from(Arc::new(config)).connect(name, stream);
    let stream = tokio::time::timeout(TLS_WAIT, greeting)
        .await
        .map_err(|_| format!("No answer from {host}."))?
        .map_err(|err| format!("No secure connection to {host} ({err})."))?;
    Ok(Box::new(stream))
}

/// Tries each address in turn, IPv4 first, and keeps the first that answers.
pub(crate) async fn reach(found: impl Iterator<Item = SocketAddr>) -> Result<TcpStream, String> {
    let mut places: Vec<SocketAddr> = found.collect();
    places.sort_by_key(SocketAddr::is_ipv6);
    let mut why = String::from("no address");
    for place in places {
        match tokio::time::timeout(REACH_WAIT, TcpStream::connect(place)).await {
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(err)) => why = err.to_string(),
            Err(_) => why = "no answer".into(),
        }
    }
    Err(why)
}
