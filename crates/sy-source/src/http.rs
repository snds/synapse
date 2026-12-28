//! How the registry adapter reaches the network. Tests pass their own [`Http`] that answers from
//! fixture files, so nothing in the test suite touches the internet.

/// How the reason starts when no answer came back at all.
pub(crate) const UNREACHED: &str = "couldn't reach";

/// How the end of the reason starts when the service asked to be left alone for a while, in seconds.
pub(crate) const WAIT: &str = "; asks to wait ";

/// A GET that returns the body of a 200 answer.
pub trait Http: Send + Sync {
    fn get(&self, url: &str) -> Result<Vec<u8>, String>;

    /// A POST of JSON that returns the body of a 200 answer. Only the look inside a repository
    /// uses it, to ask OSV about published packages.
    fn post_json(&self, url: &str, _body: &serde_json::Value) -> Result<Vec<u8>, String> {
        Err(format!("{url}: this reader only reads"))
    }
}

/// HTTPS through `ureq`, checking certificates against the operating system's trust store. It
/// sends no credentials: every source a connector reads over HTTP is public.
pub struct Https;

/// The largest answer read: a registry page is far smaller.
const MAX_BODY: u64 = 16 * 1024 * 1024;

impl Http for Https {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        if !url.starts_with("https://") {
            return Err(format!("{url}: only https:// addresses are read"));
        }
        body(url, agent().get(url).call())
    }

    fn post_json(&self, url: &str, json: &serde_json::Value) -> Result<Vec<u8>, String> {
        if !url.starts_with("https://") {
            return Err(format!("{url}: only https:// addresses are read"));
        }
        body(
            url,
            agent()
                .post(url)
                .header("content-type", "application/json")
                .send(json.to_string()),
        )
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .user_agent("sy-source")
        // The computer's own trusted certificates, so it works behind a company proxy too.
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn body(
    url: &str,
    answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Vec<u8>, String> {
    let mut r = answer.map_err(|e| format!("{UNREACHED} {url} ({e})"))?;
    let status = r.status().as_u16();
    if status != 200 {
        let wait = wait(r.headers()).filter(|_| matches!(status, 403 | 429 | 503));
        let wait = wait.map_or_else(String::new, |s| format!("{WAIT}{s}"));
        return Err(format!("{url} answered {status}{wait}"));
    }
    r.body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))
}

/// The seconds a service asked to be left alone: `retry-after`, or GitHub's reset time once its
/// limit is used up.
fn wait(h: &ureq::http::HeaderMap) -> Option<i64> {
    let n = |k: &str| h.get(k)?.to_str().ok()?.trim().parse::<i64>().ok();
    n("retry-after")
        .or_else(|| {
            let reset = n("x-ratelimit-reset").filter(|_| n("x-ratelimit-remaining") == Some(0))?;
            Some(reset - chrono::Utc::now().timestamp())
        })
        .map(|s| s.max(1))
}
