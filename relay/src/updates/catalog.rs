//! The server apps the helper knows, built into the image: each one's channel on the shared
//! release index (`snds/releases`, U1) and its own release key (U3).
//!
//! A key is the base64 text `tauri signer generate` writes to its `.pub` file, the same form as
//! the desktop app's `updater.pub`. Until an app's key is set here, updates for it are off, and
//! Settings says so. The key is part of the image on purpose: a setting on the server could be
//! changed by anyone who can change the container, and then they could sign their own releases.

use super::AppFeed;
use super::release::GITHUB_HOSTS;

/// Warpcore's release key. Not made yet: see docs/model/server-updates.md, "Turning it on".
const WARPCORE_KEY: &str = "";

/// Every app the helper updates. Warpcore first; the Vale gateway and the Lockdown server follow
/// as their images are published (U5).
pub fn apps() -> Vec<AppFeed> {
    vec![AppFeed {
        id: "warpcore".into(),
        name: "Warpcore".into(),
        endpoint: "https://github.com/snds/releases/releases/download/warpcore-server/latest.json"
            .into(),
        key: WARPCORE_KEY.into(),
        hosts: GITHUB_HOSTS.iter().map(|h| (*h).to_owned()).collect(),
    }]
}
