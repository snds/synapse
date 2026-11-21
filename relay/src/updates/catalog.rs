//! The server apps the helper knows, built into the image: each one's channel on the shared
//! release index (`snds/releases`, U1) and its own release key (U3).
//!
//! A key is the base64 text `tauri signer generate` writes to its `.pub` file, the same form as
//! the desktop app's `updater.pub`. Until an app's key is set here, updates for it are off, and
//! Settings says so. The key is part of the image on purpose: a setting on the server could be
//! changed by anyone who can change the container, and then they could sign their own releases.

use super::AppFeed;

/// Every app the helper updates. None yet: each product updates itself through its own service app
/// (Warpcore's is `warpcore-server`), and the relay only shows their status ([`super::views`]).
/// Synapse's own server parts join here when the relay updates itself (snds/app-updates
/// docs/self-hosting-service-apps.md, "Updating itself").
pub fn apps() -> Vec<AppFeed> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key file that is there but isn't a minisign public key would turn updates on with a key
    /// nothing can match. Empty (off) or a real key; nothing in between.
    #[test]
    fn the_built_in_keys_are_empty_or_real() {
        for app in apps() {
            assert!(
                app.key.is_empty() || super::super::release::key_ok(&app.key),
                "{}'s key in relay/keys isn't a tauri signer public key",
                app.id
            );
        }
    }
}
