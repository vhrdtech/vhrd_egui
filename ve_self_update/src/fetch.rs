//! The two requests an update makes: a small file (a manifest, its signature) and a release download, over HTTPS
//! through rustls, each with timeouts and a size limit.

use std::io::{self, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use std::{error, fmt};

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ve_release::manifest::{Bytes, PayloadCheck, PayloadError};

use crate::settings::Settings;

/// Most redirects followed: a release host such as GitHub redirects a download once, to its storage.
const REDIRECTS_MAX: u32 = 5;

/// Bytes read from a download at a time, between two looks at the stop flag.
const CHUNK_BYTES: usize = 64 << 10;

/// Hosts a plain `http://` URL may name: the own machine, for tests and local mirrors.
const LOOPBACK: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// An HTTPS client with the updater's timeouts.
pub(crate) struct Fetch {
    agent: Agent,
    manifest_timeout: Duration,
    stall_timeout: Duration,
}

/// Why a request failed.
#[derive(Debug)]
pub enum FetchError {
    /// The URL is not `https://`, or `http://` to a loopback host.
    NotHttps(String),
    /// The request failed: no connection, a timeout, a TLS error, an error status.
    Http {
        /// The URL.
        url: String,
        /// The cause.
        source: ureq::Error,
    },
    /// The body was larger than its limit.
    TooLarge {
        /// The URL.
        url: String,
        /// The limit.
        max: Bytes,
    },
    /// The body could not be read to its end.
    Read {
        /// The URL.
        url: String,
        /// The cause.
        source: io::Error,
    },
}

/// Why a download did not end in a payload that matches its manifest entry.
#[derive(Debug)]
pub enum DownloadError {
    /// The request failed.
    Fetch(FetchError),
    /// The body differs from the manifest's entry: longer, shorter, or another SHA-256.
    Payload(PayloadError),
    /// The downloaded file could not be written.
    Write(io::Error),
    /// The updater stopped.
    Stopped,
}

impl Fetch {
    /// A client with the timeouts of `settings`.
    #[expect(
        deprecated,
        reason = "ring lacks post-quantum key exchange; the manifest's signature carries the trust, not TLS, and \
                  aws-lc-rs, the provider that has it, builds C with cmake"
    )]
    pub(crate) fn new(settings: &Settings) -> Self {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::WebPki)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let connect = settings.connect_timeout.duration();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .max_redirects(REDIRECTS_MAX)
            .timeout_resolve(Some(connect))
            .timeout_connect(Some(connect))
            .build()
            .new_agent();
        Self {
            agent,
            manifest_timeout: settings.manifest_timeout.duration(),
            stall_timeout: settings.stall_timeout.duration(),
        }
    }

    /// The body at `url`, at most `max` bytes, all of it within the manifest timeout.
    pub(crate) fn small(&self, url: &str, max: Bytes) -> Result<Vec<u8>, FetchError> {
        let body = self.get(url, Some(self.manifest_timeout), None)?;
        let mut bytes = Vec::new();
        body.take(max.0.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|source| FetchError::Read {
                url: url.to_owned(),
                source,
            })?;
        if u64::try_from(bytes.len()).map_or(true, |len| len > max.0) {
            return Err(FetchError::TooLarge {
                url: url.to_owned(),
                max,
            });
        }
        Ok(bytes)
    }

    /// Downloads `url` into `to`, every chunk through `check` first, which refuses a byte past the entry's size.
    /// `progress` gets the bytes received so far; `stop` ends the download between chunks. Ends with
    /// [`PayloadCheck::finish`], so a short body or another SHA-256 is an error.
    pub(crate) fn download(
        &self,
        url: &str,
        size: Bytes,
        to: &mut impl Write,
        mut check: PayloadCheck,
        stop: &AtomicBool,
        mut progress: impl FnMut(u64),
    ) -> Result<(), DownloadError> {
        let body = self
            .get(url, None, Some(self.stall_timeout))
            .map_err(DownloadError::Fetch)?;
        let mut body = body.take(size.0.saturating_add(1));
        let mut chunk = vec![0; CHUNK_BYTES];
        let mut done = 0u64;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(DownloadError::Stopped);
            }
            let n = match body.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(source) => {
                    return Err(DownloadError::Fetch(FetchError::Read {
                        url: url.to_owned(),
                        source,
                    }));
                }
            };
            let got = chunk.get(..n).unwrap_or(&chunk);
            check.update(got).map_err(DownloadError::Payload)?;
            to.write_all(got).map_err(DownloadError::Write)?;
            done = done.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
            progress(done);
        }
        to.flush().map_err(DownloadError::Write)?;
        check.finish().map_err(DownloadError::Payload)
    }

    /// The body of a GET of `url`: `whole` bounds the request, `stall` each read.
    fn get(
        &self,
        url: &str,
        whole: Option<Duration>,
        stall: Option<Duration>,
    ) -> Result<impl Read + use<>, FetchError> {
        let loopback = loopback_http(url);
        if !loopback && !url.starts_with("https://") {
            return Err(FetchError::NotHttps(url.to_owned()));
        }
        let http = |source| FetchError::Http {
            url: url.to_owned(),
            source,
        };
        let response = self
            .agent
            .get(url)
            .config()
            // plain HTTP only to the own machine, and never redirected elsewhere from there
            .https_only(!loopback)
            .max_redirects(if loopback { 0 } else { REDIRECTS_MAX })
            .timeout_global(whole)
            .timeout_per_read(stall)
            .build()
            .call()
            .map_err(http)?;
        Ok(response.into_body().into_reader())
    }
}

/// Whether `url` is `http://` to a [`LOOPBACK`] host.
fn loopback_http(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = match authority.find(']') {
        Some(end) if authority.starts_with('[') => {
            let (host, port) = authority.split_at(end + 1);
            if !(port.is_empty() || port.starts_with(':')) {
                return false;
            }
            host
        }
        _ => authority.split(':').next().unwrap_or(authority),
    };
    LOOPBACK.contains(&host)
}

impl FetchError {
    /// The request answered 404: nothing exists at the URL, which for a channel's manifest means the channel has
    /// no release yet, not that the check failed.
    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self, Self::Http { source, .. } if matches!(source, ureq::Error::StatusCode(404)))
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotHttps(url) => write!(f, "{url} is not an HTTPS address"),
            Self::Http { url, source } => write!(f, "{url}: {source}"),
            Self::TooLarge { url, max } => write!(f, "{url} is larger than {max}"),
            Self::Read { url, source } => write!(f, "{url} could not be read to its end: {source}"),
        }
    }
}

impl error::Error for FetchError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Http { source, .. } => Some(source),
            Self::Read { source, .. } => Some(source),
            Self::NotHttps(_) | Self::TooLarge { .. } => None,
        }
    }
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fetch(e) => write!(f, "{e}"),
            Self::Payload(e) => write!(f, "the download does not match its manifest: {e}"),
            Self::Write(e) => write!(f, "the download could not be written: {e}"),
            Self::Stopped => f.write_str("the updater stopped"),
        }
    }
}

impl error::Error for DownloadError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Fetch(e) => Some(e),
            Self::Payload(e) => Some(e),
            Self::Write(e) => Some(e),
            Self::Stopped => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_only_to_the_own_machine() {
        for url in [
            "http://127.0.0.1:8080/stable.json",
            "http://localhost/stable.json",
            "http://[::1]:9/x",
            "http://localhost",
        ] {
            assert!(loopback_http(url), "{url}");
        }
        for url in [
            "https://127.0.0.1/stable.json",
            "http://example.org/stable.json",
            "http://localhost.example.org/x",
            "http://127.0.0.1.example.org/x",
            "http://[::1].example.org/x",
            "http://user@localhost/x",
        ] {
            assert!(!loopback_http(url), "{url}");
        }
    }

    #[test]
    fn a_plain_http_url_elsewhere_is_refused_before_any_request() {
        let fetch = Fetch::new(&Settings::default());
        let e = fetch
            .small("http://example.org/stable.json", Bytes(10))
            .expect_err("refused");
        assert!(matches!(e, FetchError::NotHttps(_)), "{e}");
    }
}
