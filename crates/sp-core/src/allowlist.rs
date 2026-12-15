//! The allowlist: which addresses a run may reach.
//!
//! A run may reach exactly one origin, the project's base URL (scheme, host and
//! port). The worker blocks everything else while the run is going; the core
//! checks the URLs it reports, because what the browser did is the only proof.

use url::Url;

/// The one origin a run may reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowlist {
    origin: url::Origin,
}

impl Allowlist {
    pub fn for_base_url(base_url: &Url) -> Self {
        Self {
            origin: base_url.origin(),
        }
    }

    /// The origin as text, such as `http://localhost:5173`.
    pub fn origin(&self) -> String {
        self.origin.ascii_serialization()
    }

    /// Whether a request to `url` stays inside the allowlist.
    ///
    /// Addresses that never leave the browser, such as `data:` and `about:`, are
    /// fine. Text that is not a URL is not.
    pub fn allows(&self, url: &str) -> bool {
        let Ok(mut url) = Url::parse(url) else {
            return false;
        };
        match url.scheme() {
            "data" | "blob" | "about" => true,
            // A WebSocket belongs to the same origin as the page that opens it.
            "ws" => url
                .set_scheme("http")
                .is_ok_and(|()| url.origin() == self.origin),
            "wss" => url
                .set_scheme("https")
                .is_ok_and(|()| url.origin() == self.origin),
            _ => url.origin() == self.origin,
        }
    }
}

/// Hides the values in a URL's query string and drops its fragment and any
/// login, because those can hold tokens. The names stay, so the URL is still
/// useful in a report.
pub fn redact_url(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return String::from("(not a valid URL)");
    };
    if !matches!(parsed.scheme(), "http" | "https" | "ws" | "wss") {
        return format!("{}:...", parsed.scheme());
    }
    let names: Vec<String> = parsed
        .query_pairs()
        .map(|(name, _)| name.into_owned())
        .collect();
    parsed.set_query(None);
    if !names.is_empty() {
        parsed
            .query_pairs_mut()
            .extend_pairs(names.iter().map(|name| (name, "REDACTED")));
    }
    parsed.set_fragment(None);
    // These only fail for URLs without a host, which were handled above.
    let _ = parsed.set_username("");
    let _ = parsed.set_password(None);
    parsed.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowlist() -> Allowlist {
        Allowlist::for_base_url(&Url::parse("http://localhost:5173/app").unwrap())
    }

    #[test]
    fn allows_the_project_origin_only() {
        let list = allowlist();
        assert_eq!(list.origin(), "http://localhost:5173");
        assert!(list.allows("http://localhost:5173/quiz?x=1"));
        assert!(list.allows("ws://localhost:5173/live"));
        assert!(list.allows("data:text/plain,hi"));
        for outside in [
            "http://localhost:5174/widget.js",
            "https://localhost:5173/",
            "http://127.0.0.1:5173/",
            "http://localhost.example.com:5173/",
            "http://localhost:5173@example.com/",
            "wss://localhost:5173/live",
            "file:///C:/secret.txt",
            "not a url",
        ] {
            assert!(!list.allows(outside), "{outside}");
        }
    }

    #[test]
    fn redacts_values_but_keeps_names() {
        assert_eq!(
            redact_url("http://user:pw@localhost:5173/a?token=secret&page=2#frag"),
            "http://localhost:5173/a?token=REDACTED&page=REDACTED"
        );
        assert_eq!(
            redact_url("http://localhost:5173/a"),
            "http://localhost:5173/a"
        );
        assert_eq!(redact_url("data:text/plain,secret"), "data:...");
    }
}
