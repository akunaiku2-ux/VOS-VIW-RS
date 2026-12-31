//! RES-HC-11 and master §22.3: the validated fetch pipeline for scholarly APIs.
//!
//! The security-critical sequence is:
//! 1. validate the request URL with [`netguard::validate_url`];
//! 2. resolve the host through [`Resolver`] and pin one public address with
//!    [`netguard::pin_addresses`] (every resolved address must be public);
//! 3. send the request through [`Transport`], which must connect only to the
//!    pinned address and use the original host for TLS (SNI and certificate);
//! 4. on a redirect, validate the target with [`netguard::check_redirect`],
//!    then repeat steps 2 and 3 for the new host (re-resolve and re-pin);
//! 5. reject responses above the size limit and any non-200 status.
//!
//! [`TlsTransport`] is the production transport (ADR-0206): it opens a plain
//! TCP connection only to the pinned address on port 443, negotiates TLS with
//! SNI and certificate verification against the original host, and speaks a
//! minimal defensive HTTP/1.1. It never consults proxy environment variables.
//! [`fetch_validated_retry`] adds the §22.3 retry rule (429 and 5xx only,
//! honouring `Retry-After` through [`crate::enrich::backoff_ms`]) with an
//! injectable [`Sleeper`] and cooperative cancellation.

use crate::enrich::backoff_ms;
use crate::netguard::{SafeUrl, check_redirect, pin_addresses, validate_url};
use res_model::{CancellationToken, ModelError, ModelResult};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Default TCP connect timeout for [`TlsTransport`].
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Default read/write timeout for [`TlsTransport`].
pub const DEFAULT_IO_TIMEOUT: Duration = Duration::from_secs(30);
/// Maximum accepted response header block, including the status line.
pub const MAX_HEADER_BYTES: usize = 64 * 1024;

const READ_CHUNK: usize = 8 * 1024;
const USER_AGENT: &str = "VOS-VIW-RS-research/1.0";

/// Answers the DNS lookup for a host name.
pub trait Resolver {
    /// All addresses for `host`. An empty list is rejected by the pipeline.
    fn resolve(&self, host: &str) -> ModelResult<Vec<IpAddr>>;
}

/// Resolve hosts with the operating system resolver (`std` DNS).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemResolver;

impl Resolver for SystemResolver {
    fn resolve(&self, host: &str) -> ModelResult<Vec<IpAddr>> {
        let addresses = (host, 443u16)
            .to_socket_addrs()
            .map_err(|e| io_transport_err(&format!("DNS resolution failed for {host}"), &e))?;
        Ok(addresses.map(|a| a.ip()).collect())
    }
}

/// One HTTP response as seen by the pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpReply {
    /// HTTP status code.
    pub status: u16,
    /// Value of the `Location` header, when present.
    pub location: Option<String>,
    /// `Retry-After` delta-seconds, when the server sent one.
    pub retry_after_s: Option<u64>,
    /// Response body. Implementations should stop reading past the limit.
    pub body: Vec<u8>,
}

/// Sends one GET request to `pinned`, using `url.host` for TLS and the Host header.
pub trait Transport {
    /// Perform the request. Must not follow redirects itself.
    fn get(&self, url: &SafeUrl, pinned: IpAddr) -> ModelResult<HttpReply>;
}

/// Waits between retry attempts. Injectable so tests never really sleep.
pub trait Sleeper {
    /// Sleep for `ms` milliseconds.
    fn sleep_ms(&self, ms: u64);
}

/// Production [`Sleeper`] backed by `std::thread::sleep`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemSleeper;

impl Sleeper for SystemSleeper {
    fn sleep_ms(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// OpenAlex request ceiling without an API key (requests/second), as
/// documented for the public API; stay polite by construction (§22.2).
pub const OPENALEX_UNAUTHENTICATED_RPS: f64 = 10.0;
/// OpenAlex request ceiling with a user API key (requests/second).
pub const OPENALEX_AUTHENTICATED_RPS: f64 = 30.0;

/// Minimum-interval rate limiter (§22.2): successive [`Self::wait`] calls
/// are spaced by at least `1 / requests_per_second`. The slot is reserved
/// before sleeping, so sequential callers queue instead of bunching.
/// Sleeping goes through the injectable [`Sleeper`], and cancellation is
/// checked before and after the wait.
#[derive(Debug)]
pub struct PoliteRateLimiter {
    min_interval: Duration,
    last_slot: Mutex<Option<Instant>>,
}

impl PoliteRateLimiter {
    /// Create a limiter for `requests_per_second` (must be finite, `0 < rps <= 1000`).
    pub fn new(requests_per_second: f64) -> ModelResult<Self> {
        if !requests_per_second.is_finite()
            || requests_per_second <= 0.0
            || requests_per_second > 1000.0
        {
            return Err(ModelError::InvalidInput(
                "requests per second must be finite and within (0, 1000]".into(),
            ));
        }
        Ok(Self::from_interval(Duration::from_secs_f64(
            1.0 / requests_per_second,
        )))
    }

    /// Create a limiter with an explicit minimum interval between requests.
    pub fn from_interval(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_slot: Mutex::new(None),
        }
    }

    /// The configured minimum interval between requests.
    pub fn min_interval(&self) -> Duration {
        self.min_interval
    }

    /// Wait until this caller's reserved slot arrives.
    pub fn wait(&self, cancel: &CancellationToken, sleeper: &dyn Sleeper) -> ModelResult<()> {
        cancel.checkpoint()?;
        let delay = {
            let mut guard = self
                .last_slot
                .lock()
                .map_err(|_| rejected("rate limiter lock poisoned"))?;
            let now = Instant::now();
            let delay = guard.map_or(Duration::ZERO, |last| {
                self.min_interval.saturating_sub(now.duration_since(last))
            });
            *guard = Some(now + delay);
            delay
        };
        if !delay.is_zero() {
            sleeper.sleep_ms(delay.as_millis() as u64);
        }
        cancel.checkpoint()
    }
}

fn rejected(reason: &str) -> ModelError {
    ModelError::InvalidInput(format!("fetch rejected: {reason}"))
}

fn transport_err(reason: &str) -> ModelError {
    ModelError::InvalidInput(format!("transport failed: {reason}"))
}

/// Map a transport-layer `io` error (Bagian 27): a deadline expiry becomes
/// the distinct [`ModelError::Timeout`] instead of a validation-flavoured
/// `InvalidInput`; every other io failure keeps the transport wording.
fn io_transport_err(context: &str, err: &std::io::Error) -> ModelError {
    if err.kind() == std::io::ErrorKind::TimedOut {
        ModelError::Timeout(format!("{context}: timed out ({err})"))
    } else {
        transport_err(&format!("{context}: {err}"))
    }
}

/// A completed non-redirect response, before status classification.
struct CoreReply {
    status: u16,
    retry_after_s: Option<u64>,
    body: Vec<u8>,
}

fn fetch_core(
    url: &str,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    max_bytes: usize,
) -> ModelResult<CoreReply> {
    let mut target = validate_url(url)?;
    let mut redirects: u32 = 0;
    loop {
        let addresses = resolver.resolve(&target.host)?;
        let pinned = pin_addresses(&target.host, &addresses)?;
        let reply = transport.get(&target, pinned)?;
        match reply.status {
            200 => {
                if reply.body.len() > max_bytes {
                    return Err(rejected("response exceeds the size limit"));
                }
                return Ok(CoreReply {
                    status: reply.status,
                    retry_after_s: reply.retry_after_s,
                    body: reply.body,
                });
            }
            301 | 302 | 303 | 307 | 308 => {
                let location = reply
                    .location
                    .ok_or_else(|| rejected("redirect without a Location header"))?;
                target = check_redirect(&location, redirects)?;
                redirects += 1;
            }
            other => {
                return Ok(CoreReply {
                    status: other,
                    retry_after_s: reply.retry_after_s,
                    body: reply.body,
                });
            }
        }
    }
}

/// Fetch `url` through the validated pipeline and return the body of a 200 reply.
pub fn fetch_validated(
    url: &str,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    max_bytes: usize,
) -> ModelResult<Vec<u8>> {
    let core = fetch_core(url, resolver, transport, max_bytes)?;
    if core.status == 200 {
        Ok(core.body)
    } else {
        Err(rejected(&format!("unexpected HTTP status {}", core.status)))
    }
}

/// Fetch with the §22.3 retry rule: only 429 and 5xx are transient. The delay
/// comes from [`backoff_ms`] (honouring `Retry-After`, capped), cancellation
/// is checked before every attempt and before sleeping, and transport or DNS
/// failures fail fast instead of being retried.
pub fn fetch_validated_retry(
    url: &str,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    max_bytes: usize,
    cancel: &CancellationToken,
    sleeper: &dyn Sleeper,
) -> ModelResult<Vec<u8>> {
    let mut attempt: u32 = 0;
    loop {
        cancel.checkpoint()?;
        let core = fetch_core(url, resolver, transport, max_bytes)?;
        if core.status == 200 {
            return Ok(core.body);
        }
        let transient = core.status == 429 || (500..=599).contains(&core.status);
        if !transient {
            return Err(rejected(&format!("unexpected HTTP status {}", core.status)));
        }
        let Some(delay_ms) = backoff_ms(attempt, core.retry_after_s) else {
            return Err(rejected(&format!(
                "HTTP status {} persisted after the retry budget was exhausted",
                core.status
            )));
        };
        cancel.checkpoint()?;
        sleeper.sleep_ms(delay_ms);
        attempt += 1;
    }
}

/// Request target (path + query) for `url`, without authority or fragment.
fn request_target(url: &str) -> String {
    let rest = url.strip_prefix("https://").unwrap_or(url);
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let mut target = &rest[authority_end..];
    if let Some(fragment) = target.find('#') {
        target = &target[..fragment];
    }
    if target.is_empty() {
        return "/".to_string();
    }
    if let Some(query) = target.strip_prefix('?') {
        return format!("/?{query}");
    }
    target.to_string()
}

fn build_request(url: &SafeUrl) -> String {
    format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {USER_AGENT}\r\nAccept: application/json\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        request_target(&url.url),
        url.host
    )
}

/// Buffered reader over the TLS stream with explicit EOF handling.
struct HttpReader<R: Read> {
    inner: R,
    buf: Vec<u8>,
    pos: usize,
    eof: bool,
}

impl<R: Read> HttpReader<R> {
    fn new(inner: R) -> Self {
        Self {
            inner,
            buf: Vec::new(),
            pos: 0,
            eof: false,
        }
    }

    fn available(&self) -> usize {
        self.buf.len() - self.pos
    }

    /// Read once more from the inner stream. `Ok(false)` means EOF.
    fn fill(&mut self) -> ModelResult<bool> {
        if self.eof {
            return Ok(false);
        }
        if self.pos > 0 {
            self.buf.drain(..self.pos);
            self.pos = 0;
        }
        let mut chunk = [0u8; READ_CHUNK];
        match self.inner.read(&mut chunk) {
            Ok(0) => {
                self.eof = true;
                Ok(false)
            }
            Ok(n) => {
                self.buf.extend_from_slice(&chunk[..n]);
                Ok(true)
            }
            Err(e) => Err(io_transport_err("read failed", &e)),
        }
    }

    /// Fill until at least `n` bytes are available or EOF. Returns whether
    /// `n` bytes are available.
    fn ensure(&mut self, n: usize) -> ModelResult<bool> {
        while self.available() < n {
            if !self.fill()? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Offset of `needle` inside the available bytes, if present.
    fn find(&self, needle: &[u8]) -> Option<usize> {
        if needle.is_empty() || self.available() < needle.len() {
            return None;
        }
        let last = self.available() - needle.len();
        (0..=last).find(|&i| &self.buf[self.pos + i..self.pos + i + needle.len()] == needle)
    }

    fn take_bytes(&mut self, n: usize) -> Vec<u8> {
        let out = self.buf[self.pos..self.pos + n].to_vec();
        self.pos += n;
        out
    }
}

/// Read one CRLF-terminated line. `Ok(None)` means clean EOF at a boundary.
fn read_line<R: Read>(reader: &mut HttpReader<R>) -> ModelResult<Option<Vec<u8>>> {
    loop {
        if let Some(i) = reader.find(b"\r\n") {
            return Ok(Some(reader.take_bytes(i + 2)));
        }
        if reader.available() > READ_CHUNK {
            return Err(rejected("chunk header line is too long"));
        }
        if !reader.fill()? {
            if reader.available() == 0 {
                return Ok(None);
            }
            if let Some(i) = reader.find(b"\n") {
                return Ok(Some(reader.take_bytes(i + 1)));
            }
            return Err(transport_err("unterminated line in chunked body"));
        }
    }
}

fn read_exact_body<R: Read>(reader: &mut HttpReader<R>, len: usize) -> ModelResult<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        if reader.available() == 0 && !reader.fill()? {
            return Err(transport_err("response body ended early"));
        }
        let take = (len - out.len()).min(reader.available());
        out.extend(reader.take_bytes(take));
    }
    Ok(out)
}

fn read_close_body<R: Read>(reader: &mut HttpReader<R>, max_bytes: usize) -> ModelResult<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let available = reader.available();
        if available > 0 {
            if out.len() + available > max_bytes {
                return Err(rejected("response exceeds the size limit"));
            }
            out.extend(reader.take_bytes(available));
        }
        if !reader.fill()? {
            return Ok(out);
        }
    }
}

fn read_chunked_body<R: Read>(
    reader: &mut HttpReader<R>,
    max_bytes: usize,
) -> ModelResult<Vec<u8>> {
    let mut out: Vec<u8> = Vec::new();
    loop {
        let Some(line) = read_line(reader)? else {
            return Err(transport_err("chunked body ended inside a chunk header"));
        };
        let text = String::from_utf8_lossy(&line).into_owned();
        let size_text = text.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| transport_err("malformed chunk size"))?;
        if size == 0 {
            // Trailers end at an empty line; a missing trailer terminator at
            // EOF is tolerated because the body itself is complete.
            while let Some(trailer) = read_line(reader)? {
                if trailer.iter().all(|&b| b == b'\r' || b == b'\n') {
                    break;
                }
            }
            return Ok(out);
        }
        if out
            .len()
            .checked_add(size)
            .is_none_or(|total| total > max_bytes)
        {
            return Err(rejected("response exceeds the size limit"));
        }
        let mut remaining = size;
        while remaining > 0 {
            if reader.available() == 0 && !reader.fill()? {
                return Err(transport_err("chunked body ended inside chunk data"));
            }
            let take = remaining.min(reader.available());
            out.extend(reader.take_bytes(take));
            remaining -= take;
        }
        if !reader.ensure(2)? {
            return Err(transport_err("chunked body ended after chunk data"));
        }
        if &reader.buf[reader.pos..reader.pos + 2] != b"\r\n" {
            return Err(transport_err("missing CRLF after chunk data"));
        }
        reader.pos += 2;
    }
}

/// Parse one HTTP/1.1 response from `reader`, enforcing header and body caps
/// while reading. Supports `Content-Length`, `chunked`, and close-delimited
/// bodies; any `Content-Encoding` other than `identity` is rejected.
fn read_response<R: Read>(reader: R, max_bytes: usize) -> ModelResult<HttpReply> {
    let mut http = HttpReader::new(reader);
    let header_end = loop {
        if let Some(i) = http.find(b"\r\n\r\n") {
            break i + 4;
        }
        if http.available() > MAX_HEADER_BYTES {
            return Err(rejected("response headers exceed 64 KiB"));
        }
        if !http.fill()? {
            return Err(transport_err("response ended before headers were complete"));
        }
    };
    let header_bytes = http.take_bytes(header_end);
    let header_text = String::from_utf8_lossy(&header_bytes).into_owned();

    let mut lines = header_text.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let mut parts = status_line.split_whitespace();
    if !parts.next().unwrap_or_default().starts_with("HTTP/") {
        return Err(transport_err("malformed HTTP status line"));
    }
    let status: u16 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| transport_err("malformed HTTP status code"))?;

    let mut location: Option<String> = None;
    let mut retry_after_s: Option<u64> = None;
    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    let mut content_encoding: Option<String> = None;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        match name.as_str() {
            "location" => location = Some(value.to_string()),
            // Only the delta-seconds form is honoured; an HTTP-date is ignored
            // and the exponential back-off applies instead (ADR-0206).
            "retry-after" => retry_after_s = value.parse::<u64>().ok(),
            "content-length" => content_length = value.parse::<usize>().ok(),
            "transfer-encoding" => chunked = value.to_ascii_lowercase().contains("chunked"),
            "content-encoding" => content_encoding = Some(value.to_ascii_lowercase()),
            _ => {}
        }
    }
    if let Some(encoding) = &content_encoding
        && encoding != "identity"
    {
        return Err(rejected(&format!(
            "unsupported Content-Encoding: {encoding}"
        )));
    }

    let body = if chunked {
        read_chunked_body(&mut http, max_bytes)?
    } else if let Some(len) = content_length {
        if len > max_bytes {
            return Err(rejected("response exceeds the size limit"));
        }
        read_exact_body(&mut http, len)?
    } else {
        read_close_body(&mut http, max_bytes)?
    };

    Ok(HttpReply {
        status,
        location,
        retry_after_s,
        body,
    })
}

// `ring::default_provider` is deprecated in rustls 0.23.48+ because the ring
// provider offers no post-quantum key exchange. That limitation is accepted
// deliberately (ADR-0206): classical TLS to the allowlisted scholarly APIs is
// sufficient here, and avoiding aws-lc-rs keeps the Android/Windows builds
// free of CMake/NASM. The provider is therefore requested explicitly.
#[allow(deprecated)]
fn client_config() -> ModelResult<Arc<rustls::ClientConfig>> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| transport_err(&format!("TLS protocol versions unavailable: {e}")))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// Production [`Transport`]: TCP to the pinned address only, TLS with SNI and
/// certificate verification for the original host, minimal HTTP/1.1.
pub struct TlsTransport {
    config: Arc<rustls::ClientConfig>,
    max_bytes: usize,
    connect_timeout: Duration,
    io_timeout: Duration,
}

impl TlsTransport {
    /// Transport with the default connect/read/write timeouts.
    pub fn new(max_bytes: usize) -> ModelResult<Self> {
        Self::with_timeouts(max_bytes, DEFAULT_CONNECT_TIMEOUT, DEFAULT_IO_TIMEOUT)
    }

    /// Transport with explicit timeouts.
    pub fn with_timeouts(
        max_bytes: usize,
        connect_timeout: Duration,
        io_timeout: Duration,
    ) -> ModelResult<Self> {
        Ok(Self {
            config: client_config()?,
            max_bytes,
            connect_timeout,
            io_timeout,
        })
    }
}

impl Transport for TlsTransport {
    fn get(&self, url: &SafeUrl, pinned: IpAddr) -> ModelResult<HttpReply> {
        // DNS pin (ADR-0206): connect only to the validated address; the host
        // name is used exclusively for SNI and certificate verification.
        let addr = SocketAddr::new(pinned, 443);
        let tcp = TcpStream::connect_timeout(&addr, self.connect_timeout)
            .map_err(|e| io_transport_err(&format!("connect to {addr}"), &e))?;
        tcp.set_read_timeout(Some(self.io_timeout))
            .map_err(|e| transport_err(&format!("set read timeout failed: {e}")))?;
        tcp.set_write_timeout(Some(self.io_timeout))
            .map_err(|e| transport_err(&format!("set write timeout failed: {e}")))?;
        let server_name = rustls::pki_types::ServerName::try_from(url.host.clone())
            .map_err(|e| transport_err(&format!("invalid TLS server name {}: {e}", url.host)))?;
        let connection = rustls::ClientConnection::new(Arc::clone(&self.config), server_name)
            .map_err(|e| transport_err(&format!("TLS client initialisation failed: {e}")))?;
        let mut tls = rustls::StreamOwned::new(connection, tcp);
        let request = build_request(url);
        tls.write_all(request.as_bytes())
            .map_err(|e| io_transport_err("write failed", &e))?;
        read_response(tls, self.max_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::{HashMap, VecDeque};

    struct FakeResolver(HashMap<&'static str, Vec<IpAddr>>, RefCell<Vec<String>>);

    impl Resolver for FakeResolver {
        fn resolve(&self, host: &str) -> ModelResult<Vec<IpAddr>> {
            self.1.borrow_mut().push(host.to_string());
            Ok(self.0.get(host).cloned().unwrap_or_default())
        }
    }

    struct FakeTransport {
        replies: RefCell<Vec<HttpReply>>,
        calls: RefCell<Vec<(String, IpAddr)>>,
    }

    impl Transport for FakeTransport {
        fn get(&self, url: &SafeUrl, pinned: IpAddr) -> ModelResult<HttpReply> {
            self.calls.borrow_mut().push((url.host.clone(), pinned));
            let mut replies = self.replies.borrow_mut();
            assert!(!replies.is_empty(), "transport called more than expected");
            Ok(replies.remove(0))
        }
    }

    fn ip(s: &str) -> IpAddr {
        s.parse().expect("test address")
    }

    fn resolver() -> FakeResolver {
        let mut map = HashMap::new();
        map.insert("api.openalex.org", vec![ip("8.8.8.8"), ip("8.8.4.4")]);
        map.insert("api.crossref.org", vec![ip("1.1.1.1")]);
        map.insert("api.unpaywall.org", vec![ip("10.0.0.5")]);
        FakeResolver(map, RefCell::new(Vec::new()))
    }

    fn ok(body: &[u8]) -> HttpReply {
        HttpReply {
            status: 200,
            location: None,
            retry_after_s: None,
            body: body.to_vec(),
        }
    }

    fn reply(status: u16, retry_after_s: Option<u64>) -> HttpReply {
        HttpReply {
            status,
            location: None,
            retry_after_s,
            body: Vec::new(),
        }
    }

    fn redirect(location: &str) -> HttpReply {
        HttpReply {
            status: 302,
            location: Some(location.to_string()),
            retry_after_s: None,
            body: Vec::new(),
        }
    }

    fn transport(replies: Vec<HttpReply>) -> FakeTransport {
        FakeTransport {
            replies: RefCell::new(replies),
            calls: RefCell::new(Vec::new()),
        }
    }

    #[test]
    fn returns_body_and_pins_the_lowest_public_address() {
        let r = resolver();
        let t = transport(vec![ok(b"{}")]);
        let body = fetch_validated("https://api.openalex.org/works", &r, &t, 1024).expect("fetch");
        assert_eq!(body, b"{}".to_vec());
        let calls = t.calls.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0], ("api.openalex.org".to_string(), ip("8.8.4.4")));
    }

    #[test]
    fn invalid_url_never_reaches_resolver_or_transport() {
        let r = resolver();
        let t = transport(vec![]);
        assert!(fetch_validated("http://api.openalex.org/works", &r, &t, 1024).is_err());
        assert!(r.1.borrow().is_empty());
        assert!(t.calls.borrow().is_empty());
    }

    #[test]
    fn private_dns_answer_is_rejected_before_connecting() {
        let r = resolver();
        let t = transport(vec![]);
        assert!(fetch_validated("https://api.unpaywall.org/v2/x", &r, &t, 1024).is_err());
        assert!(t.calls.borrow().is_empty());
    }

    #[test]
    fn redirect_is_revalidated_and_repinned_to_the_new_host() {
        let r = resolver();
        let t = transport(vec![redirect("https://api.crossref.org/works"), ok(b"ok")]);
        let body = fetch_validated("https://api.openalex.org/works", &r, &t, 1024).expect("fetch");
        assert_eq!(body, b"ok".to_vec());
        let calls = t.calls.borrow();
        assert_eq!(calls[1], ("api.crossref.org".to_string(), ip("1.1.1.1")));
        assert_eq!(
            r.1.borrow().as_slice(),
            &[
                "api.openalex.org".to_string(),
                "api.crossref.org".to_string()
            ]
        );
    }

    #[test]
    fn redirect_to_plain_http_or_foreign_host_is_rejected() {
        let r = resolver();
        let t = transport(vec![redirect("http://api.crossref.org/works")]);
        assert!(fetch_validated("https://api.openalex.org/works", &r, &t, 1024).is_err());
        let t = transport(vec![redirect("https://evil.example/works")]);
        assert!(fetch_validated("https://api.openalex.org/works", &r, &t, 1024).is_err());
    }

    #[test]
    fn redirect_chain_is_capped() {
        let r = resolver();
        let hop = "https://api.crossref.org/x";
        let t = transport(vec![
            redirect(hop),
            redirect(hop),
            redirect(hop),
            redirect(hop),
            ok(b"never"),
        ]);
        assert!(fetch_validated("https://api.openalex.org/works", &r, &t, 1024).is_err());
        assert_eq!(t.calls.borrow().len(), 4);
    }

    #[test]
    fn redirect_without_location_is_rejected() {
        let r = resolver();
        let t = transport(vec![HttpReply {
            status: 301,
            location: None,
            retry_after_s: None,
            body: Vec::new(),
        }]);
        assert!(fetch_validated("https://api.openalex.org/works", &r, &t, 1024).is_err());
    }

    #[test]
    fn oversized_body_and_error_status_are_rejected() {
        let r = resolver();
        let t = transport(vec![ok(&[b'a'; 11])]);
        assert!(fetch_validated("https://api.openalex.org/works", &r, &t, 10).is_err());
        let t = transport(vec![HttpReply {
            status: 500,
            location: None,
            retry_after_s: None,
            body: Vec::new(),
        }]);
        assert!(fetch_validated("https://api.openalex.org/works", &r, &t, 10).is_err());
    }

    fn reply_from(raw: &str, max_bytes: usize) -> ModelResult<HttpReply> {
        read_response(std::io::Cursor::new(raw.as_bytes().to_vec()), max_bytes)
    }

    #[test]
    fn parses_content_length_response() {
        let r = reply_from("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello", 16)
            .expect("content-length response");
        assert_eq!(r.status, 200);
        assert_eq!(r.body, b"hello".to_vec());
    }

    #[test]
    fn chunked_huge_size_line_is_rejected_without_overflow() {
        // Bagian 28 (audit): a chunk-size line near usize::MAX must hit the
        // size cap through checked arithmetic — never wrap `out.len() + size`
        // (debug builds would panic; release builds would bypass the cap).
        let raw = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\n";
        assert!(reply_from(raw, 1024).is_err());
    }

    #[test]
    fn parses_chunked_response_with_extension_and_trailer() {
        let raw = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
                   5\r\nhello\r\n6;ext=1\r\n world\r\n0\r\nX-Trailer: v\r\n\r\n";
        let r = reply_from(raw, 64).expect("chunked response");
        assert_eq!(r.body, b"hello world".to_vec());
    }

    #[test]
    fn parses_close_delimited_response_and_retry_after() {
        let r = reply_from(
            "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 7\r\n\r\nslow",
            64,
        )
        .expect("close-delimited response");
        assert_eq!(r.status, 429);
        assert_eq!(r.retry_after_s, Some(7));
        assert_eq!(r.body, b"slow".to_vec());
    }

    #[test]
    fn rejects_non_identity_content_encoding() {
        let raw = "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 2\r\n\r\nxx";
        assert!(reply_from(raw, 64).is_err());
    }

    #[test]
    fn rejects_oversized_bodies_in_every_framing() {
        assert!(reply_from("HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nshort", 10).is_err());
        assert!(reply_from(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n5\r\n worl\r\n0\r\n\r\n",
            9
        )
        .is_err());
        assert!(reply_from("HTTP/1.1 200 OK\r\n\r\n0123456789", 9).is_err());
    }

    #[test]
    fn malformed_responses_are_rejected() {
        assert!(reply_from("garbage\r\n\r\n", 64).is_err());
        assert!(reply_from("HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nshort", 64).is_err());
        assert!(
            reply_from(
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\nhello\r\n",
                64
            )
            .is_err()
        );
    }

    #[test]
    fn request_line_uses_path_query_and_original_host() {
        let url = SafeUrl {
            host: "api.openalex.org".to_string(),
            url: "https://api.openalex.org:443/works?filter=doi:10.1000/a#frag".to_string(),
        };
        let request = build_request(&url);
        assert!(request.starts_with("GET /works?filter=doi:10.1000/a HTTP/1.1\r\n"));
        assert!(request.contains("\r\nHost: api.openalex.org\r\n"));
    }

    struct ScriptTransport {
        replies: RefCell<VecDeque<ModelResult<HttpReply>>>,
        calls: RefCell<usize>,
    }

    impl Transport for ScriptTransport {
        fn get(&self, _url: &SafeUrl, _pinned: IpAddr) -> ModelResult<HttpReply> {
            *self.calls.borrow_mut() += 1;
            self.replies
                .borrow_mut()
                .pop_front()
                .expect("scripted transport exhausted")
        }
    }

    struct RecordingSleeper {
        sleeps: RefCell<Vec<u64>>,
        cancel_on_sleep: Option<CancellationToken>,
    }

    impl RecordingSleeper {
        fn new() -> Self {
            Self {
                sleeps: RefCell::new(Vec::new()),
                cancel_on_sleep: None,
            }
        }
    }

    impl Sleeper for RecordingSleeper {
        fn sleep_ms(&self, ms: u64) {
            self.sleeps.borrow_mut().push(ms);
            if let Some(token) = &self.cancel_on_sleep {
                token.cancel();
            }
        }
    }

    fn scripted(replies: Vec<ModelResult<HttpReply>>) -> ScriptTransport {
        ScriptTransport {
            replies: RefCell::new(replies.into()),
            calls: RefCell::new(0),
        }
    }

    #[test]
    fn retry_honours_retry_after_then_succeeds() -> ModelResult<()> {
        let r = resolver();
        let t = scripted(vec![Ok(reply(429, Some(2))), Ok(ok(b"done"))]);
        let sleeper = RecordingSleeper::new();
        let body = fetch_validated_retry(
            "https://api.openalex.org/works",
            &r,
            &t,
            1024,
            &CancellationToken::new(),
            &sleeper,
        )?;
        assert_eq!(body, b"done".to_vec());
        assert_eq!(*t.calls.borrow(), 2);
        assert_eq!(*sleeper.sleeps.borrow(), [2000]);
        Ok(())
    }

    #[test]
    fn retry_uses_exponential_backoff_for_5xx() -> ModelResult<()> {
        let r = resolver();
        let t = scripted(vec![
            Ok(reply(500, None)),
            Ok(reply(503, None)),
            Ok(ok(b"x")),
        ]);
        let sleeper = RecordingSleeper::new();
        fetch_validated_retry(
            "https://api.openalex.org/works",
            &r,
            &t,
            1024,
            &CancellationToken::new(),
            &sleeper,
        )?;
        assert_eq!(*sleeper.sleeps.borrow(), [500, 1000]);
        Ok(())
    }

    #[test]
    fn retry_budget_exhaustion_is_an_error() {
        let r = resolver();
        let t = scripted((0..5).map(|_| Ok(reply(500, None))).collect());
        let sleeper = RecordingSleeper::new();
        let result = fetch_validated_retry(
            "https://api.openalex.org/works",
            &r,
            &t,
            1024,
            &CancellationToken::new(),
            &sleeper,
        );
        assert!(result.is_err());
        assert_eq!(*t.calls.borrow(), 5);
        assert_eq!(sleeper.sleeps.borrow().len(), 4);
    }

    #[test]
    fn non_transient_status_is_not_retried() {
        let r = resolver();
        let t = scripted(vec![Ok(reply(404, None))]);
        let sleeper = RecordingSleeper::new();
        let result = fetch_validated_retry(
            "https://api.openalex.org/works",
            &r,
            &t,
            1024,
            &CancellationToken::new(),
            &sleeper,
        );
        assert!(result.is_err());
        assert_eq!(*t.calls.borrow(), 1);
        assert!(sleeper.sleeps.borrow().is_empty());
    }

    #[test]
    fn transport_errors_fail_fast_without_retry() {
        let r = resolver();
        let t = scripted(vec![Err(ModelError::InvalidInput("boom".to_string()))]);
        let sleeper = RecordingSleeper::new();
        let result = fetch_validated_retry(
            "https://api.openalex.org/works",
            &r,
            &t,
            1024,
            &CancellationToken::new(),
            &sleeper,
        );
        assert!(matches!(result, Err(ModelError::InvalidInput(ref m)) if m.contains("boom")));
        assert_eq!(*t.calls.borrow(), 1);
    }

    #[test]
    fn cancellation_during_backoff_stops_retry() {
        let r = resolver();
        let t = scripted(vec![Ok(reply(429, None)), Ok(ok(b"never"))]);
        let token = CancellationToken::new();
        let sleeper = RecordingSleeper {
            sleeps: RefCell::new(Vec::new()),
            cancel_on_sleep: Some(token.clone()),
        };
        let result = fetch_validated_retry(
            "https://api.openalex.org/works",
            &r,
            &t,
            1024,
            &token,
            &sleeper,
        );
        assert_eq!(result, Err(ModelError::Cancelled));
        assert_eq!(*t.calls.borrow(), 1);
    }

    #[test]
    fn rate_limiter_spaces_reserved_slots() {
        let limiter = PoliteRateLimiter::new(10.0).expect("10 rps");
        assert_eq!(limiter.min_interval(), Duration::from_millis(100));
        let sleeper = RecordingSleeper {
            sleeps: RefCell::new(Vec::new()),
            cancel_on_sleep: None,
        };
        let token = CancellationToken::new();
        limiter
            .wait(&token, &sleeper)
            .expect("first slot is immediate");
        limiter.wait(&token, &sleeper).expect("second slot waits");
        let sleeps = sleeper.sleeps.borrow();
        assert_eq!(sleeps.len(), 1, "only the second call waits: {sleeps:?}");
        assert!((90..=100).contains(&sleeps[0]), "waited {}ms", sleeps[0]);
    }

    #[test]
    fn rate_limiter_rejects_bad_rates_and_honours_cancel() {
        assert!(PoliteRateLimiter::new(0.0).is_err());
        assert!(PoliteRateLimiter::new(-1.0).is_err());
        assert!(PoliteRateLimiter::new(f64::NAN).is_err());
        assert!(PoliteRateLimiter::new(1001.0).is_err());
        let limiter = PoliteRateLimiter::new(10.0).expect("10 rps");
        let token = CancellationToken::new();
        token.cancel();
        assert_eq!(
            limiter.wait(
                &token,
                &RecordingSleeper {
                    sleeps: RefCell::new(Vec::new()),
                    cancel_on_sleep: None,
                }
            ),
            Err(ModelError::Cancelled)
        );
    }

    #[test]
    fn transport_timeout_fails_fast_without_retry() {
        // §36.5 case 17: a transport-level timeout is not an HTTP
        // 429/5xx response, so the retry rule never engages; the error
        // surfaces after exactly one attempt with no backoff sleeps.
        let r = resolver();
        let t = scripted(vec![Err(ModelError::Timeout(
            "io timeout after 30s".to_string(),
        ))]);
        let sleeper = RecordingSleeper::new();
        let result = fetch_validated_retry(
            "https://api.openalex.org/works",
            &r,
            &t,
            1024,
            &CancellationToken::new(),
            &sleeper,
        );
        assert!(
            matches!(result, Err(ModelError::Timeout(ref m)) if m.contains("timeout")),
            "{result:?}"
        );
        assert_eq!(*t.calls.borrow(), 1);
        assert!(sleeper.sleeps.borrow().is_empty());
    }

    #[test]
    fn io_deadline_expiry_maps_to_the_timeout_variant() {
        // Bagian 27: `io` deadline expiries surface as the distinct
        // `ModelError::Timeout`; other io failures stay transport
        // `InvalidInput` (never confused with caller validation).
        let expired = std::io::Error::new(std::io::ErrorKind::TimedOut, "deadline exceeded");
        let mapped = io_transport_err("read failed", &expired);
        assert!(
            matches!(mapped, ModelError::Timeout(ref m) if m.contains("read failed")),
            "{mapped:?}"
        );
        let refused =
            std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "connection refused");
        let mapped = io_transport_err("connect failed", &refused);
        assert!(
            matches!(mapped, ModelError::InvalidInput(ref m) if m.contains("transport failed")),
            "{mapped:?}"
        );
    }
}
