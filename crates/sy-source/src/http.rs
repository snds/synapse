//! How the registry adapter reaches the network. Tests pass their own [`Http`] that answers from
//! fixture files, so nothing in the test suite touches the internet.

/// A GET that returns the body of a 200 answer.
pub trait Http: Send + Sync {
    fn get(&self, url: &str) -> Result<Vec<u8>, String>;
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
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(30)))
            .user_agent("sy-source")
            .build()
            .into();
        let mut r = agent
            .get(url)
            .call()
            .map_err(|e| format!("couldn't reach {url} ({e})"))?;
        let status = r.status().as_u16();
        if status != 200 {
            return Err(format!("{url} answered {status}"));
        }
        r.body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_vec()
            .map_err(|e| format!("{url}: {e}"))
    }
}
