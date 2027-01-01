//! Connected apps (tray design G4, approved 2026-11-28): the service finds Warpcore on the same
//! computer with no config. Warpcore's desktop app keeps its data under its identifier,
//! `design.snds.warpcore`, in the system's app-data folder; the folder being there means Warpcore
//! is installed for this person. Its server, on another machine, is paired through the remote
//! listener instead (`remote_context_listen` set), so that's reported too. From Warpcore's folder
//! only one file is read: `endpoint.json`, where its desktop app says which address it opens
//! (tray design G9: Ask hands a question to a new Warpcore chat). With its server only on this
//! computer that is [`APP_LINK`], which the system hands to the app. A `warpcore_url` in
//! `settings.json` overrides it, for a Warpcore that's only a server.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Warpcore's app identifier (its tauri.conf.json).
pub const WARPCORE_ID: &str = "design.snds.warpcore";

/// What Settings › Connected apps shows for Warpcore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warpcore {
    /// Installed on this computer.
    pub here: bool,
    /// A Warpcore elsewhere may reach this one: the remote listener is set up.
    pub remote: bool,
    /// The address Warpcore opens at, when it's known: Ask opens a new chat there.
    pub url: Option<String>,
}

/// The settings key that names Warpcore's address by hand.
pub const URL_KEY: &str = "warpcore_url";

/// The address of a Warpcore that runs only on this computer: a link the system hands to its app,
/// since its server lets in no browser. Only this exact link, and only from `endpoint.json`.
pub const APP_LINK: &str = "warpcore://open";

/// An address Ask may open: http or https, no spaces or quotes, no trailing slash.
pub fn clean_url(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let scheme = url.starts_with("https://") || url.starts_with("http://");
    let clean = !url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '"');
    (scheme && clean && url.len() > 8 && url.len() <= 512).then(|| url.to_owned())
}

/// The address in a Warpcore folder's `endpoint.json` (`{"url": "…"}`), if it holds a clean one or
/// [`APP_LINK`].
pub fn endpoint_url(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let url = value.get("url")?.as_str()?;
    if url == APP_LINK {
        return Some(url.to_owned());
    }
    clean_url(url)
}

/// Where Warpcore's desktop app keeps its data: Tauri's app-data folder, by identifier.
pub fn warpcore_dirs(data: Option<&Path>, local: Option<&Path>) -> Vec<PathBuf> {
    [data, local]
        .into_iter()
        .flatten()
        .map(|d| d.join(WARPCORE_ID))
        .collect()
}

/// Whether Warpcore is here, by `exists`, and whether the remote listener serves one elsewhere.
/// `set` is the `warpcore_url` setting, which wins over the folder's `endpoint.json`.
pub fn warpcore(
    dirs: &[PathBuf],
    exists: &dyn Fn(&Path) -> bool,
    remote: bool,
    set: Option<&str>,
) -> Warpcore {
    let found: Vec<&PathBuf> = dirs.iter().filter(|d| exists(d)).collect();
    let url = set.and_then(clean_url).or_else(|| {
        found.iter().find_map(|d| {
            let text = std::fs::read_to_string(d.join("endpoint.json")).ok()?;
            endpoint_url(&text)
        })
    });
    Warpcore {
        here: !found.is_empty(),
        remote,
        url,
    }
}

/// The real look: this person's app-data folders, and the remote settings.
pub fn current() -> Warpcore {
    let base = directories::BaseDirs::new();
    let dirs = warpcore_dirs(
        base.as_ref().map(directories::BaseDirs::data_dir),
        base.as_ref().map(directories::BaseDirs::data_local_dir),
    );
    let remote = crate::settings::data_dir()
        .is_some_and(|d| matches!(crate::remote::Config::load(&d), Ok(Some(_))));
    let set = crate::settings::data_dir()
        .and_then(|d| std::fs::read_to_string(d.join("settings.json")).ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get(URL_KEY)?.as_str().map(str::to_owned));
    warpcore(&dirs, &|p| p.is_dir(), remote, set.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warpcore_is_found_by_its_app_folder_and_nothing_else() {
        let d = tempfile::tempdir().unwrap();
        let dirs = warpcore_dirs(Some(d.path()), None);
        assert_eq!(dirs, vec![d.path().join("design.snds.warpcore")]);
        let real = |p: &Path| p.is_dir();
        assert!(!warpcore(&dirs, &real, false, None).here);
        std::fs::create_dir(&dirs[0]).unwrap();
        assert_eq!(
            warpcore(&dirs, &real, true, None),
            Warpcore {
                here: true,
                remote: true,
                url: None
            }
        );
    }

    #[test]
    fn the_address_comes_from_the_setting_then_the_desktop_apps_file() {
        let d = tempfile::tempdir().unwrap();
        let dirs = warpcore_dirs(Some(d.path()), None);
        std::fs::create_dir(&dirs[0]).unwrap();
        std::fs::write(
            dirs[0].join("endpoint.json"),
            r#"{"url":"https://warpcore.example.com/"}"#,
        )
        .unwrap();
        let real = |p: &Path| p.is_dir();
        assert_eq!(
            warpcore(&dirs, &real, false, None).url.as_deref(),
            Some("https://warpcore.example.com")
        );
        assert_eq!(
            warpcore(&dirs, &real, false, Some("http://10.0.0.2:8080"))
                .url
                .as_deref(),
            Some("http://10.0.0.2:8080")
        );
        // A setting that isn't an address falls back to the file.
        assert_eq!(
            warpcore(&dirs, &real, false, Some("javascript:alert(1)"))
                .url
                .as_deref(),
            Some("https://warpcore.example.com")
        );
    }

    #[test]
    fn only_clean_web_addresses_are_kept() {
        assert_eq!(endpoint_url(r#"{"url":"file:///etc"}"#), None);
        assert_eq!(endpoint_url(r#"{"url":"https://a b"}"#), None);
        assert_eq!(endpoint_url("not json"), None);
        assert_eq!(clean_url("https://x.y/").as_deref(), Some("https://x.y"));
    }

    #[test]
    fn warpcores_own_link_is_taken_from_its_file_and_nowhere_else() {
        assert_eq!(
            endpoint_url(r#"{"url":"warpcore://open"}"#).as_deref(),
            Some(APP_LINK)
        );
        for no in [
            "warpcore://",
            "warpcore://elsewhere",
            "warpcore://open/settings",
            "warpcore://open?q=x",
            "warpcore://opened",
            "other://open",
        ] {
            let text = serde_json::json!({ "url": no }).to_string();
            assert_eq!(endpoint_url(&text), None, "{no}");
        }
        assert_eq!(clean_url(APP_LINK), None);
    }
}
