//! The two requests an update makes: a small file (a manifest, its signature) and a release download, over HTTPS
//! through rustls, each with timeouts and a size limit.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{error, fmt};

use ureq::Agent;
use ureq::http::{Response, header};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ve_release::manifest::{Bytes, PayloadCheck, PayloadError, Verified};

use crate::settings::Settings;

/// Most redirects followed: a release host such as GitHub redirects a download once, to its storage.
const REDIRECTS_MAX: u32 = 5;

/// The statuses that send a request elsewhere.
const REDIRECTS: [u16; 5] = [301, 302, 303, 307, 308];

/// The status of a body that is the whole file.
const WHOLE: u16 = 200;

/// The status of a body that is the asked part of the file.
const PARTIAL: u16 = 206;

/// The status of a refused range.
const NO_SUCH_RANGE: u16 = 416;

/// Statuses in 400..500 that may pass with time: a request timeout, too many requests.
const PASSING: [u16; 2] = [408, 429];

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
    /// The answer has a status that is neither an error nor the file asked for.
    Status {
        /// The URL.
        url: String,
        /// The status.
        status: u16,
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
            // followed by hand, see `get`
            .max_redirects(0)
            .max_redirects_will_error(false)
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
        let body = self
            .get(url, Some(self.manifest_timeout), None, Bytes(0))?
            .into_body()
            .into_reader();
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

    /// Downloads the payload of `v` into `part`, going on after the bytes `part` holds already.
    ///
    /// - The kept bytes go through the payload check again, so nothing on the disk is trusted; then every chunk
    ///   does, which refuses a byte past the entry's size, and [`PayloadCheck::finish`] ends it.
    /// - Kept bytes that turn out to belong to another file, by the SHA-256 at the end, are dropped and the
    ///   download begins again from 0, once.
    /// - `stop` ends the download between chunks; `progress` gets the bytes received so far. What arrived stays
    ///   in `part` after an error.
    pub(crate) fn download(
        &self,
        v: &Verified,
        part: &mut File,
        stop: &impl Fn() -> bool,
        mut progress: impl FnMut(u64),
    ) -> Result<(), DownloadError> {
        let mut began_again = false;
        loop {
            let (kept, check) = keep(v, part, stop)?;
            let (from, ended) = if kept == v.target().size {
                (kept, check.finish())
            } else {
                self.go_on(v, part, (kept, check), stop, &mut progress)?
            };
            match ended {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let mixed = matches!(e, PayloadError::Digest { .. }) && from.0 > 0;
                    if matches!(
                        e,
                        PayloadError::Digest { .. } | PayloadError::TooLong { .. }
                    ) {
                        part.set_len(0).map_err(DownloadError::Write)?;
                    }
                    if !mixed || began_again {
                        return Err(DownloadError::Payload(e));
                    }
                    began_again = true;
                }
            }
        }
    }

    /// Downloads what `part` lacks after its `kept` bytes, which `check` has seen, or all of it from a server that
    /// gives no parts. Says where the body began and what the payload check found.
    fn go_on(
        &self,
        v: &Verified,
        part: &mut File,
        (kept, mut check): (Bytes, PayloadCheck),
        stop: &impl Fn() -> bool,
        progress: &mut impl FnMut(u64),
    ) -> Result<(Bytes, Result<(), PayloadError>), DownloadError> {
        let target = v.target();
        let (from, body) = self
            .open(&target.url, kept, target.size)
            .map_err(DownloadError::Fetch)?;
        if from != kept {
            check = v.payload_check();
            part.set_len(0).map_err(DownloadError::Write)?;
        }
        part.seek(SeekFrom::Start(from.0))
            .map_err(DownloadError::Write)?;
        let mut done = from.0;
        progress(done);
        let mut body = body.take(target.size.0.saturating_sub(from.0).saturating_add(1));
        let mut chunk = vec![0; CHUNK_BYTES];
        loop {
            let read = body.read(&mut chunk);
            if stop() {
                return Err(DownloadError::Stopped);
            }
            let n = match read {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(source) => {
                    return Err(DownloadError::Fetch(FetchError::Read {
                        url: target.url.clone(),
                        source,
                    }));
                }
            };
            let got = chunk.get(..n).unwrap_or(&chunk);
            if let Err(e) = check.update(got) {
                return Ok((from, Err(e)));
            }
            part.write_all(got).map_err(DownloadError::Write)?;
            done = done.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
            progress(done);
        }
        Ok((from, check.finish()))
    }

    /// The body of the file at `url` from byte `kept` on, and where it begins: at `kept` only when the server says
    /// exactly that range of a file of `size` bytes; anything else is asked for again as a whole file, from 0.
    fn open(
        &self,
        url: &str,
        kept: Bytes,
        size: Bytes,
    ) -> Result<(Bytes, impl Read + use<>), FetchError> {
        if kept.0 > 0 {
            match self.get(url, None, Some(self.stall_timeout), kept) {
                Ok(r) if r.status().as_u16() == PARTIAL && is_rest(&r, kept, size) => {
                    return Ok((kept, r.into_body().into_reader()));
                }
                Ok(r) if r.status().as_u16() == WHOLE => {
                    return Ok((Bytes(0), r.into_body().into_reader()));
                }
                Ok(_) => {}
                Err(FetchError::Http {
                    source: ureq::Error::StatusCode(NO_SUCH_RANGE),
                    ..
                }) => {}
                Err(e) => return Err(e),
            }
        }
        let r = self.get(url, None, Some(self.stall_timeout), Bytes(0))?;
        match r.status().as_u16() {
            WHOLE => Ok((Bytes(0), r.into_body().into_reader())),
            status => Err(FetchError::Status {
                url: url.to_owned(),
                status,
            }),
        }
    }

    /// The answer to a GET of `url` from byte `from` on: `whole` bounds the request, `stall` each read.
    ///
    /// Redirects are followed here, so each hop is checked before it is asked and gets the range too: a release host
    /// such as GitHub redirects a download to its storage. HTTPS leads only to HTTPS, the own machine only to
    /// itself.
    fn get(
        &self,
        url: &str,
        whole: Option<Duration>,
        stall: Option<Duration>,
        from: Bytes,
    ) -> Result<Response<ureq::Body>, FetchError> {
        let started = Instant::now();
        let loopback = loopback_http(url);
        let http = |source| FetchError::Http {
            url: url.to_owned(),
            source,
        };
        let mut at = url.to_owned();
        for _ in 0..=REDIRECTS_MAX {
            let same = if loopback {
                loopback_http(&at)
            } else {
                at.starts_with("https://")
            };
            if !same {
                return Err(FetchError::NotHttps(at));
            }
            let mut request = self
                .agent
                .get(&at)
                // the bytes as they are: a range of a compressed body is no range of the file
                .header(header::ACCEPT_ENCODING, "identity");
            if from.0 > 0 {
                request = request.header(header::RANGE, format!("bytes={}-", from.0));
            }
            let response = request
                .config()
                .https_only(!loopback)
                .timeout_global(whole.map(|w| w.saturating_sub(started.elapsed())))
                .timeout_per_read(stall)
                .build()
                .call()
                .map_err(http)?;
            if !REDIRECTS.contains(&response.status().as_u16()) {
                return Ok(response);
            }
            let to = response
                .headers()
                .get(header::LOCATION)
                .and_then(|l| l.to_str().ok());
            at = match to {
                Some(to) => redirected(&at, to),
                None => {
                    return Err(FetchError::Status {
                        url: url.to_owned(),
                        status: response.status().as_u16(),
                    });
                }
            };
        }
        Err(http(ureq::Error::TooManyRedirects))
    }
}

/// Feeds the bytes `part` holds to a new payload check of `v`, and says how many they are. A file longer than the
/// payload is emptied: it is not a part of it.
fn keep(
    v: &Verified,
    part: &mut File,
    stop: &impl Fn() -> bool,
) -> Result<(Bytes, PayloadCheck), DownloadError> {
    let mut check = v.payload_check();
    let len = part.metadata().map_err(DownloadError::Write)?.len();
    if len > v.target().size.0 {
        part.set_len(0).map_err(DownloadError::Write)?;
        return Ok((Bytes(0), check));
    }
    part.seek(SeekFrom::Start(0))
        .map_err(DownloadError::Write)?;
    let mut kept = 0u64;
    let mut bytes = (&*part).take(len);
    let mut chunk = vec![0; CHUNK_BYTES];
    loop {
        if stop() {
            return Err(DownloadError::Stopped);
        }
        let n = match bytes.read(&mut chunk) {
            Ok(0) => return Ok((Bytes(kept), check)),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(DownloadError::Write(e)),
        };
        check
            .update(chunk.get(..n).unwrap_or(&chunk))
            .map_err(DownloadError::Payload)?;
        kept = kept.saturating_add(u64::try_from(n).unwrap_or(u64::MAX));
    }
}

/// Whether `response` says it holds exactly the bytes from `kept` to the end of a file of `size` bytes.
fn is_rest<B>(response: &Response<B>, kept: Bytes, size: Bytes) -> bool {
    let is = |name, want: &str| {
        let mut all = response.headers().get_all(name).iter();
        all.next().is_some_and(|v| v.as_bytes() == want.as_bytes()) && all.next().is_none()
    };
    let Some(last) = size.0.checked_sub(1) else {
        return false;
    };
    let length = size.0.saturating_sub(kept.0).to_string();
    is(
        header::CONTENT_RANGE,
        &format!("bytes {}-{last}/{}", kept.0, size.0),
    ) && (!response.headers().contains_key(header::CONTENT_LENGTH)
        || is(header::CONTENT_LENGTH, &length))
}

/// Where a redirect from `at` to `location` leads: a whole URL, or a path on the same host.
fn redirected(at: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_owned();
    }
    let (scheme, rest) = at.split_once("://").unwrap_or(("https", at));
    if let Some(host) = location.strip_prefix("//") {
        return format!("{scheme}://{host}");
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    if location.starts_with('/') {
        return format!("{scheme}://{host}{location}");
    }
    let path = rest
        .get(host.len()..)
        .and_then(|p| p.split(['?', '#']).next())
        .and_then(|p| p.rsplit_once('/'))
        .map_or("", |(folder, _)| folder);
    format!("{scheme}://{host}{path}/{location}")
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

impl DownloadError {
    /// Whether the same download may go on later: the network or the server failed, not the payload.
    pub(crate) fn may_pass(&self) -> bool {
        match self {
            Self::Fetch(FetchError::Http { source, .. }) => match source {
                ureq::Error::StatusCode(s) => *s >= 500 || PASSING.contains(s),
                _ => true,
            },
            Self::Fetch(FetchError::Read { .. }) | Self::Payload(PayloadError::Short { .. }) => {
                true
            }
            Self::Fetch(_) | Self::Payload(_) | Self::Write(_) | Self::Stopped => false,
        }
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotHttps(url) => write!(f, "{url} is not an HTTPS address"),
            Self::Http { url, source } => write!(f, "{url}: {source}"),
            Self::Status { url, status } => write!(f, "{url} answered with status {status}"),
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
            Self::NotHttps(_) | Self::Status { .. } | Self::TooLarge { .. } => None,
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
    fn a_redirect_leads_to_a_url_or_a_path_on_the_host() {
        let at = "https://example.org/a/b.tar.gz?x=/y";
        for (location, want) in [
            (
                "https://store.example/f?sig=1",
                "https://store.example/f?sig=1",
            ),
            ("http://example.org/f", "http://example.org/f"),
            ("//store.example/f", "https://store.example/f"),
            ("/f", "https://example.org/f"),
            ("c.tar.gz", "https://example.org/a/c.tar.gz"),
        ] {
            assert_eq!(redirected(at, location), want);
        }
        assert_eq!(
            redirected("https://example.org", "f"),
            "https://example.org/f"
        );
    }

    #[test]
    fn only_the_exact_rest_of_the_file_is_a_part_to_go_on_with() {
        let rest = |range: &str, length: Option<&str>| {
            let mut r = Response::builder().header(header::CONTENT_RANGE, range);
            if let Some(length) = length {
                r = r.header(header::CONTENT_LENGTH, length);
            }
            is_rest(&r.body(()).expect("a response"), Bytes(40), Bytes(100))
        };
        assert!(rest("bytes 40-99/100", Some("60")));
        assert!(rest("bytes 40-99/100", None));
        for (range, length) in [
            ("bytes 0-99/100", None),
            ("bytes 41-99/100", None),
            ("bytes 40-98/100", None),
            ("bytes 40-99/101", None),
            ("bytes 40-99/*", None),
            ("bytes 40-99/100", Some("61")),
        ] {
            assert!(!rest(range, length), "{range} {length:?}");
        }
        let none = Response::builder().body(()).expect("a response");
        assert!(!is_rest(&none, Bytes(40), Bytes(100)));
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
