//! Sending a report: one POST over HTTPS, made when the person clicks.

use std::io::{self, Read};
use std::sync::Arc;
use std::time::Duration;
use std::{error, fmt};

use ureq::http::Uri;
use ureq::http::uri::InvalidUri;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Timeout};

use crate::Packed;

/// Hosts an address may name without HTTPS: the own machine, for tests.
const LOOPBACK: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// Letters and digits of a [`Receipt`].
const RECEIPT_CHARS: usize = 10;

/// Most bytes read of an answer: a receipt and a line break.
const ANSWER_BYTES_MAX: u64 = 12;

/// Most bytes of an answer's head.
const ANSWER_HEAD_BYTES_MAX: usize = 16 << 10;

/// Where reports go, checked to be HTTPS. The app names it; there is no default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address(Uri);

/// Why an address is refused.
#[derive(Debug)]
pub enum AddressError {
    /// It is not an address.
    Malformed(InvalidUri),
    /// It is not `https://`; plain `http://` works for the own machine only.
    NotHttps,
    /// It has a user name or password in it.
    Login,
}

/// The number the server gave a report, for the person to refer to: 10 letters and digits.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Receipt(String);

/// Sends reports, each once: nothing is repeated, queued or remembered.
#[derive(Debug, Clone, Copy)]
pub struct Sender {
    /// How long the server may stay silent at any step before sending fails: 20 s by default.
    pub silence_max: Duration,
    /// How long the whole of it may take: 5 min by default, for a slow uplink.
    pub time_max: Duration,
}

/// Why a report was not sent, or is not known to have arrived. The app keeps it, the person decides what to do.
#[derive(Debug)]
pub enum SendError {
    /// No connection to the server.
    Offline(ureq::Error),
    /// No answer in time. The report may still have arrived.
    Silent(ureq::Error),
    /// The connection or its encryption failed. The report may still have arrived.
    Broken(ureq::Error),
    /// The server names another address, which is never followed.
    Redirected {
        /// The HTTP status.
        status: u16,
    },
    /// The server refused the report.
    Refused {
        /// The HTTP status.
        status: u16,
    },
    /// The server takes no more reports now, of this sender or at all.
    Full {
        /// The HTTP status.
        status: u16,
    },
    /// The report is too large for the server.
    TooLarge,
    /// The server took the report but its answer is not a receipt.
    NoReceipt,
}

impl Address {
    /// Checks `address`: `https://`, or `http://` to the own machine, and without a login.
    pub fn new(address: &str) -> Result<Self, AddressError> {
        let uri: Uri = address.parse().map_err(AddressError::Malformed)?;
        if uri.authority().is_some_and(|a| a.as_str().contains('@')) {
            return Err(AddressError::Login);
        }
        let https = uri.scheme_str() == Some("https") && uri.host().is_some_and(|h| !h.is_empty());
        if !https && !is_plain_loopback(&uri) {
            return Err(AddressError::NotHttps);
        }
        Ok(Self(uri))
    }
}

/// Whether `uri` is `http://` to a [`LOOPBACK`] host.
fn is_plain_loopback(uri: &Uri) -> bool {
    uri.scheme_str() == Some("http") && uri.host().is_some_and(|h| LOOPBACK.contains(&h))
}

impl Receipt {
    /// The number.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The receipt in an answer's body, one line break after it allowed.
    fn parse(answer: &[u8]) -> Option<Self> {
        let answer = str::from_utf8(answer).ok()?;
        let number = answer.strip_suffix('\n').unwrap_or(answer);
        let number = number.strip_suffix('\r').unwrap_or(number);
        let valid =
            number.len() == RECEIPT_CHARS && number.bytes().all(|b| b.is_ascii_alphanumeric());
        valid.then(|| Self(number.to_owned()))
    }
}

impl Default for Sender {
    fn default() -> Self {
        Self {
            silence_max: Duration::from_secs(20),
            time_max: Duration::from_secs(5 * 60),
        }
    }
}

impl Sender {
    /// Sends `report` to `address` once and waits for its receipt. Call it on a click, off the UI thread.
    pub fn send(&self, report: &Packed, address: &Address) -> Result<Receipt, SendError> {
        let response = self
            .agent(is_plain_loopback(&address.0))
            .post(&address.0)
            .content_type("application/zip")
            // a server that refuses can say so before the report is on its way
            .header("Expect", "100-continue")
            .send(report.bytes())
            .map_err(SendError::from)?;
        let status = response.status().as_u16();
        match status {
            200..=299 => {}
            300..=399 => return Err(SendError::Redirected { status }),
            413 => return Err(SendError::TooLarge),
            429 | 503 | 507 => return Err(SendError::Full { status }),
            _ => return Err(SendError::Refused { status }),
        }
        let mut answer = Vec::new();
        response
            .into_body()
            .into_reader()
            .take(ANSWER_BYTES_MAX + 1)
            .read_to_end(&mut answer)
            .map_err(|e| SendError::from(ureq::Error::from(e)))?;
        Receipt::parse(&answer).ok_or(SendError::NoReceipt)
    }

    /// A client for one request.
    #[expect(
        deprecated,
        reason = "ring lacks post-quantum key exchange; aws-lc-rs, the provider that has it, builds C with cmake"
    )]
    fn agent(&self, loopback: bool) -> Agent {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::WebPki)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let silence = Some(self.silence_max);
        let config = Agent::config_builder()
            .tls_config(tls)
            .https_only(!loopback)
            .max_redirects(0)
            .http_status_as_error(false)
            .max_idle_connections(0)
            // no header the server has no use for: the client's name and version stay here
            .user_agent("")
            .accept("")
            .max_response_header_size(ANSWER_HEAD_BYTES_MAX)
            .timeout_global(Some(self.time_max))
            .timeout_resolve(silence)
            .timeout_connect(silence)
            .timeout_send_request(silence)
            .timeout_per_write(silence)
            .timeout_recv_response(silence)
            .timeout_recv_body(silence);
        let config = if loopback {
            // a proxy has no way to this machine's own address
            config.proxy(None)
        } else {
            config
        };
        config.build().new_agent()
    }
}

impl From<ureq::Error> for SendError {
    fn from(e: ureq::Error) -> Self {
        match &e {
            ureq::Error::HostNotFound
            | ureq::Error::ConnectionFailed
            | ureq::Error::Timeout(Timeout::Resolve | Timeout::Connect) => Self::Offline(e),
            ureq::Error::Timeout(_) => Self::Silent(e),
            ureq::Error::Io(io) => match io.kind() {
                io::ErrorKind::ConnectionRefused
                | io::ErrorKind::HostUnreachable
                | io::ErrorKind::NetworkUnreachable
                | io::ErrorKind::NetworkDown
                | io::ErrorKind::AddrNotAvailable => Self::Offline(e),
                io::ErrorKind::TimedOut => Self::Silent(e),
                _ => Self::Broken(e),
            },
            _ => Self::Broken(e),
        }
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(e) => write!(f, "not an address: {e}"),
            Self::NotHttps => f.write_str("not an HTTPS address"),
            Self::Login => f.write_str("the address has a login in it"),
        }
    }
}

impl error::Error for AddressError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Malformed(e) => Some(e),
            Self::NotHttps | Self::Login => None,
        }
    }
}

impl fmt::Display for Receipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline(e) => write!(f, "no connection to the server: {e}"),
            Self::Silent(e) => write!(f, "the server did not answer in time: {e}"),
            Self::Broken(e) => write!(f, "the connection failed: {e}"),
            Self::Redirected { status } => {
                write!(f, "the server points to another address (HTTP {status})")
            }
            Self::Refused { status } => write!(f, "the server refused the report (HTTP {status})"),
            Self::Full { status } => {
                write!(f, "the server takes no more reports now (HTTP {status})")
            }
            Self::TooLarge => f.write_str("the report is too large for the server"),
            Self::NoReceipt => f.write_str("the server gave no receipt"),
        }
    }
}

impl error::Error for SendError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Offline(e) | Self::Silent(e) | Self::Broken(e) => Some(e),
            Self::Redirected { .. }
            | Self::Refused { .. }
            | Self::Full { .. }
            | Self::TooLarge
            | Self::NoReceipt => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use ureq::Timeout;

    use super::{Address, AddressError, Receipt, SendError};

    #[test]
    fn no_way_to_the_server_is_offline_and_a_late_answer_is_not() {
        for offline in [
            ureq::Error::HostNotFound,
            ureq::Error::ConnectionFailed,
            ureq::Error::Timeout(Timeout::Connect),
        ] {
            let shown = offline.to_string();
            assert!(
                matches!(SendError::from(offline), SendError::Offline(_)),
                "{shown}"
            );
        }
        for silent in [Timeout::RecvResponse, Timeout::Global, Timeout::RecvBody] {
            assert!(
                matches!(
                    SendError::from(ureq::Error::Timeout(silent)),
                    SendError::Silent(_)
                ),
                "{silent}"
            );
        }
    }

    #[test]
    fn plain_http_reaches_the_own_machine_only() {
        for good in [
            "https://reports.example/1/report",
            "http://127.0.0.1:8080/1/report",
            "http://[::1]:8080/",
            "http://localhost/",
        ] {
            assert!(Address::new(good).is_ok(), "{good}");
        }
        for bad in [
            "http://reports.example/",
            "http://127.0.0.1.reports.example/",
            "http://localhost.reports.example/",
            "ftp://127.0.0.1/",
            "/1/report",
            "reports.example",
            "",
        ] {
            assert!(Address::new(bad).is_err(), "{bad}");
        }
        for login in [
            "http://127.0.0.1@reports.example/",
            "https://a:b@reports.example/",
        ] {
            assert!(
                matches!(Address::new(login), Err(AddressError::Login)),
                "{login}"
            );
        }
    }

    #[test]
    fn a_receipt_is_ten_letters_and_digits() {
        for good in ["aB3dE6gH9j", "aB3dE6gH9j\n", "aB3dE6gH9j\r\n"] {
            let receipt = Receipt::parse(good.as_bytes()).expect("a receipt");
            assert_eq!(receipt.as_str(), "aB3dE6gH9j");
        }
        for bad in [
            "",
            "aB3dE6gH9",
            "aB3dE6gH9jk",
            "aB3dE6gH9\x1b",
            "<b>3dE6g</b",
        ] {
            assert_eq!(Receipt::parse(bad.as_bytes()), None, "{bad:?}");
        }
    }
}
