//! A window onto other products' service apps (snds/app-updates docs/self-hosting-service-apps.md,
//! section 4; X15e).
//!
//! Every self-hosted product runs its own service app, which updates that product and nothing else.
//! The relay no longer updates Warpcore. It reads each service app's status-only endpoint
//! (`GET /v1/status`, no token) over a Docker network that carries nothing else (`snds-status`), and
//! shows it in Devices → Home server with a link to the product's own Settings → Updates. It holds no
//! Docker access for other products and sends them nothing, so it can't change them.

use std::time::Duration;

use serde::Deserialize;

use super::{AppStatus, State};

/// The largest status read.
const STATUS_MAX: u64 = 256 * 1024;

/// One product's service app, from `SY_RELAY_SERVICE_APPS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceApp {
    /// The product's id (`warpcore`).
    pub id: String,
    /// Its status-only address on the shared network (`http://warpcore-server:7490`).
    pub url: String,
    /// Where its owner accepts and rolls back updates: the product's own Settings → Updates.
    pub link: Option<String>,
}

/// Reads `SY_RELAY_SERVICE_APPS`: `id|url[|link]`, several separated by `;`. The url is plain http on
/// the shared Docker network, the link https.
pub fn parse(s: &str) -> Result<Vec<ServiceApp>, String> {
    let mut out = Vec::new();
    for part in s.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let mut f = part.split('|').map(str::trim);
        let id = f.next().unwrap_or_default();
        let url = f.next().unwrap_or_default();
        let link = f.next().filter(|l| !l.is_empty());
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(format!("{part}: not id|url[|link]"));
        }
        let host = url.strip_prefix("http://").ok_or_else(|| {
            format!("{id}: its address is http:// on the shared network, such as http://warpcore-server:7490")
        })?;
        if host.is_empty() || host.contains(['@', '?', '#']) {
            return Err(format!("{id}: {url} isn't host:port"));
        }
        if let Some(l) = link
            && !l.starts_with("https://")
        {
            return Err(format!("{id}: its Settings link is https://"));
        }
        out.push(ServiceApp {
            id: id.to_owned(),
            url: url.trim_end_matches('/').to_owned(),
            link: link.map(str::to_owned),
        });
    }
    Ok(out)
}

/// The service app's own status, as snds/app-updates server-engine `Status` serves it (the fields
/// the window shows).
#[derive(Debug, Deserialize)]
struct EngineStatus {
    app: String,
    name: String,
    state: String,
    version: Option<String>,
    offered: Option<String>,
    #[serde(default)]
    downloaded: bool,
    previous: Option<String>,
    #[serde(default)]
    services: Vec<String>,
    error: Option<String>,
    off: Option<String>,
    checked: Option<u64>,
}

fn state(s: &str) -> State {
    match s {
        "not_installed" => State::NotInstalled,
        "off" => State::Off,
        "up_to_date" => State::UpToDate,
        "downloading" | "available" => State::Available,
        "waiting" | "updating" => State::Updating,
        "updated" => State::Updated,
        "rolling_back" => State::RollingBack,
        "rolled_back" => State::RolledBack,
        "failed" => State::Failed,
        _ => State::Idle,
    }
}

/// The service app's status as the Home server view reads it, marked as run by the service app.
fn shown(sa: &ServiceApp, e: EngineStatus) -> AppStatus {
    AppStatus {
        app: sa.id.clone(),
        name: e.name,
        state: state(&e.state),
        version: e.version.filter(|v| !v.is_empty()),
        offered: e.offered,
        previous: e.previous,
        services: e.services,
        error: e.error,
        off: e.off,
        checked: e.checked,
        managed: Some("service-app".into()),
        link: sa.link.clone(),
        downloaded: Some(e.downloaded),
    }
    .checked_app(&e.app)
}

impl AppStatus {
    /// A service app that answers for another product than the one it was set up for is shown as an
    /// error, not as that product.
    fn checked_app(mut self, app: &str) -> AppStatus {
        if app != self.app {
            self.state = State::Failed;
            self.error = Some(format!("its service app says it is {app}"));
        }
        self
    }
}

/// Reads one service app's status. Anything wrong is shown as that app failing, in plain words.
pub fn read(sa: &ServiceApp) -> AppStatus {
    let failed = |why: String| AppStatus {
        app: sa.id.clone(),
        name: sa.id.clone(),
        state: State::Failed,
        version: None,
        offered: None,
        previous: None,
        services: Vec::new(),
        error: Some(why),
        off: None,
        checked: None,
        managed: Some("service-app".into()),
        link: sa.link.clone(),
        downloaded: None,
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let mut resp = match agent.get(&format!("{}/v1/status", sa.url)).call() {
        Ok(r) => r,
        Err(e) => return failed(format!("its service app doesn't answer: {e}")),
    };
    if resp.status().as_u16() != 200 {
        return failed(format!(
            "its service app answered {}",
            resp.status().as_u16()
        ));
    }
    let body = match resp
        .body_mut()
        .with_config()
        .limit(STATUS_MAX)
        .read_to_vec()
    {
        Ok(b) => b,
        Err(e) => return failed(format!("its service app's answer: {e}")),
    };
    match serde_json::from_slice::<EngineStatus>(&body) {
        Ok(e) => shown(sa, e),
        Err(e) => failed(format!("its service app's answer: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_apps_are_id_url_and_an_https_link() {
        let got = parse(
            "warpcore|http://warpcore-server:7490/|https://warpcore.example.com/?settings=updates; vale|http://vale-server:7490",
        )
        .unwrap();
        assert_eq!(
            got,
            vec![
                ServiceApp {
                    id: "warpcore".into(),
                    url: "http://warpcore-server:7490".into(),
                    link: Some("https://warpcore.example.com/?settings=updates".into()),
                },
                ServiceApp {
                    id: "vale".into(),
                    url: "http://vale-server:7490".into(),
                    link: None,
                },
            ]
        );
        assert!(parse("").unwrap().is_empty());
        for bad in [
            "Warpcore|http://x:1",
            "warpcore|https://x:1",
            "warpcore|http://user@x:1",
            "warpcore|http://x:1|http://plain.example",
            "warpcore",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
