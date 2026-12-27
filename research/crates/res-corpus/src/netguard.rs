//! RES-HC-11 and master §22.3: validation for every outbound scholarly request.
//!
//! This module performs no I/O. An HTTP client must follow the steps in order:
//! 1. [`validate_url`] on the request URL (https only, allowlisted host, no
//!    userinfo, default port, no IP literal);
//! 2. resolve the host and pass **all** results to [`pin_addresses`]; connect
//!    only to the returned address (DNS pin, prevents rebinding);
//! 3. for each redirect, [`check_redirect`] with the count of redirects so far.
//!
//! Response size and read timeouts are enforced by the caller (see
//! `enrich::MAX_RESPONSE_BYTES`).

use res_model::{ModelError, ModelResult};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Hosts that outbound requests may reach (OpenAlex, Crossref, Unpaywall).
pub const ALLOWED_HOSTS: &[&str] = &["api.openalex.org", "api.crossref.org", "api.unpaywall.org"];

/// Maximum number of redirects followed for one request.
pub const MAX_REDIRECTS: u32 = 3;

/// Maximum accepted URL length in bytes.
pub const MAX_URL_BYTES: usize = 2048;

/// A URL that passed [`validate_url`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeUrl {
    /// Lowercase allowlisted host name.
    pub host: String,
    /// The original URL, unchanged.
    pub url: String,
}

fn rejected(reason: &str) -> ModelError {
    ModelError::InvalidInput(format!("url rejected: {reason}"))
}

/// Validate a request URL. Only `https://` to an allowlisted host on the
/// default port is accepted; IP literals, userinfo, and control characters are
/// rejected.
pub fn validate_url(url: &str) -> ModelResult<SafeUrl> {
    if url.len() > MAX_URL_BYTES {
        return Err(rejected("too long"));
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(rejected("control or whitespace character"));
    }
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| rejected("only https is allowed"))?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.contains('@') {
        return Err(rejected("userinfo is not allowed"));
    }
    if authority.starts_with('[') {
        return Err(rejected("IP literal hosts are not allowed"));
    }
    let host = match authority.split_once(':') {
        None => authority,
        Some((host, "443")) => host,
        Some(_) => return Err(rejected("only the default https port is allowed")),
    };
    let host = host.to_ascii_lowercase();
    if !ALLOWED_HOSTS.contains(&host.as_str()) {
        return Err(rejected("host is not on the allowlist"));
    }
    Ok(SafeUrl {
        host,
        url: url.to_string(),
    })
}

/// `true` when `ip` is a globally routable address. Loopback, private, link-
/// local, multicast, unspecified, shared (CGNAT), benchmarking, documentation,
/// and reserved ranges are not public. IPv4-mapped IPv6 is judged by its IPv4.
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_public_v4(v4),
            None => is_public_v6(v6),
        },
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let documentation =
        (a, b, c) == (192, 0, 2) || (a, b, c) == (198, 51, 100) || (a, b, c) == (203, 0, 113);
    let shared = a == 100 && (b & 0xc0) == 64;
    let benchmarking = a == 198 && (b & 0xfe) == 18;
    let reserved = a >= 240;
    !(a == 0
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || documentation
        || shared
        || benchmarking
        || reserved)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let unique_local = (s[0] & 0xfe00) == 0xfc00;
    let link_local = (s[0] & 0xffc0) == 0xfe80;
    let documentation = s[0] == 0x2001 && s[1] == 0x0db8;
    let discard = s[0] == 0x0100 && s[1] == 0 && s[2] == 0 && s[3] == 0;
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || unique_local
        || link_local
        || documentation
        || discard)
}

/// DNS pin: every resolved address must be public. Returns the lowest address
/// so that the connection always uses the same, validated IP.
pub fn pin_addresses(host: &str, resolved: &[IpAddr]) -> ModelResult<IpAddr> {
    if resolved.is_empty() {
        return Err(rejected(&format!("{host} resolved to no address")));
    }
    if let Some(bad) = resolved.iter().find(|ip| !is_public_ip(**ip)) {
        return Err(rejected(&format!(
            "{host} resolves to a non-public address {bad}"
        )));
    }
    let mut sorted = resolved.to_vec();
    sorted.sort();
    Ok(sorted[0])
}

/// Validate a redirect target. `redirects_so_far` is the number of redirects
/// already followed for this request.
pub fn check_redirect(location: &str, redirects_so_far: u32) -> ModelResult<SafeUrl> {
    if redirects_so_far >= MAX_REDIRECTS {
        return Err(rejected("too many redirects"));
    }
    validate_url(location)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().expect("test address")
    }

    #[test]
    fn public_addresses_are_accepted_ipv4_and_ipv6() {
        for s in [
            "8.8.8.8",
            "1.1.1.1",
            "2001:4860:4860::8888",
            "::ffff:8.8.8.8",
        ] {
            assert!(is_public_ip(ip(s)), "{s} should be public");
        }
    }

    #[test]
    fn non_public_addresses_are_rejected_ipv4_and_ipv6() {
        for s in [
            "0.0.0.0",
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.1.1",
            "100.64.0.1",
            "192.0.2.1",
            "198.18.0.1",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
            "100::1",
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!is_public_ip(ip(s)), "{s} must not be public");
        }
    }

    #[test]
    fn accepts_allowlisted_https_urls_only() {
        assert!(validate_url("https://api.openalex.org/works?filter=doi:10.1/a").is_ok());
        assert!(validate_url("https://API.CROSSREF.ORG:443/works").is_ok());
        assert!(validate_url("https://api.unpaywall.org/v2/10.1/a").is_ok());
    }

    #[test]
    fn rejects_unsafe_urls() {
        let bad = [
            "http://api.openalex.org/works",
            "ftp://api.openalex.org/works",
            "https://user@api.openalex.org/works",
            "https://api.openalex.org:8443/works",
            "https://api.openalex.org.evil.example/works",
            "https://evil.example/works",
            "https://127.0.0.1/works",
            "https://[::1]/works",
            "https:///works",
            "https://api.openalex.org/a b",
            "https://api.openalex.org/a\nb",
        ];
        for url in bad {
            assert!(validate_url(url).is_err(), "{url} must be rejected");
        }
        let long = format!("https://api.openalex.org/{}", "a".repeat(MAX_URL_BYTES));
        assert!(validate_url(&long).is_err());
    }

    #[test]
    fn generated_openalex_batch_urls_pass_the_guard() {
        let url =
            crate::enrich::openalex_batch_url(&["10.1000/abc".to_string()]).expect("batch url");
        assert!(validate_url(&url).is_ok(), "{url}");
    }

    #[test]
    fn dns_pin_requires_every_address_public() {
        assert!(pin_addresses("api.openalex.org", &[]).is_err());
        let mixed = [ip("8.8.8.8"), ip("10.0.0.5")];
        assert!(pin_addresses("api.openalex.org", &mixed).is_err());
        let public = [ip("8.8.4.4"), ip("8.8.8.8")];
        assert_eq!(
            pin_addresses("api.openalex.org", &public).expect("pin"),
            ip("8.8.4.4")
        );
    }

    #[test]
    fn redirects_are_limited_and_revalidated() {
        assert!(check_redirect("https://api.crossref.org/x", 0).is_ok());
        assert!(check_redirect("https://api.crossref.org/x", MAX_REDIRECTS - 1).is_ok());
        assert!(check_redirect("https://api.crossref.org/x", MAX_REDIRECTS).is_err());
        assert!(check_redirect("http://api.crossref.org/x", 0).is_err());
        assert!(check_redirect("https://evil.example/x", 0).is_err());
        assert!(check_redirect("/relative/path", 0).is_err());
    }
}
