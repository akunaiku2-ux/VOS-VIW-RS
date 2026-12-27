//! RES-HC-11 and master §22.3: the validated fetch pipeline for scholarly APIs.
//!
//! This module contains the security-critical sequence and no socket code:
//! 1. validate the request URL with [`netguard::validate_url`];
//! 2. resolve the host through [`Resolver`] and pin one public address with
//!    [`netguard::pin_addresses`] (every resolved address must be public);
//! 3. send the request through [`Transport`], which must connect only to the
//!    pinned address and use the original host for TLS (SNI and certificate);
//! 4. on a redirect, validate the target with [`netguard::check_redirect`],
//!    then repeat steps 2 and 3 for the new host (re-resolve and re-pin);
//! 5. reject responses above the size limit and any non-200 status.
//!
//! A TLS-capable [`Transport`] is not part of this crate yet: it needs an HTTP
//! client dependency that must be approved and locked first. Until then no
//! network request is made by the research crates.

use crate::netguard::{SafeUrl, check_redirect, pin_addresses, validate_url};
use res_model::{ModelError, ModelResult};
use std::net::IpAddr;

/// Answers the DNS lookup for a host name.
pub trait Resolver {
    /// All addresses for `host`. An empty list is rejected by the pipeline.
    fn resolve(&self, host: &str) -> ModelResult<Vec<IpAddr>>;
}

/// One HTTP response as seen by the pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpReply {
    /// HTTP status code.
    pub status: u16,
    /// Value of the `Location` header, when present.
    pub location: Option<String>,
    /// Response body. Implementations should stop reading past the limit.
    pub body: Vec<u8>,
}

/// Sends one GET request to `pinned`, using `url.host` for TLS and the Host header.
pub trait Transport {
    /// Perform the request. Must not follow redirects itself.
    fn get(&self, url: &SafeUrl, pinned: IpAddr) -> ModelResult<HttpReply>;
}

fn rejected(reason: &str) -> ModelError {
    ModelError::InvalidInput(format!("fetch rejected: {reason}"))
}

/// Fetch `url` through the validated pipeline and return the body of a 200 reply.
pub fn fetch_validated(
    url: &str,
    resolver: &dyn Resolver,
    transport: &dyn Transport,
    max_bytes: usize,
) -> ModelResult<Vec<u8>> {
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
                return Ok(reply.body);
            }
            301 | 302 | 303 | 307 | 308 => {
                let location = reply
                    .location
                    .ok_or_else(|| rejected("redirect without a Location header"))?;
                target = check_redirect(&location, redirects)?;
                redirects += 1;
            }
            other => return Err(rejected(&format!("unexpected HTTP status {other}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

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
            body: body.to_vec(),
        }
    }

    fn redirect(location: &str) -> HttpReply {
        HttpReply {
            status: 302,
            location: Some(location.to_string()),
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
            body: Vec::new(),
        }]);
        assert!(fetch_validated("https://api.openalex.org/works", &r, &t, 10).is_err());
    }
}
