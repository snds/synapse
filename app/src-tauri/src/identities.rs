//! Connect, reconnect and remove identities from the window (Stage 4 item 10, D210).
//!
//! The shell asks the access process itself, as its `ui` role, like "ask first" (D199): an
//! agent's `sy` is a helper and can't, and the background service, which any program running as
//! you can call, never relays these. The access process runs each sign-in itself, so no token
//! passes through the app; its answers say only whether a token and an SSH key are here.

use std::path::Path;

use serde_json::{Value, json};
#[cfg(unix)]
use sy_access::client;

use crate::approvals;

/// Each identity's state on this device, or why the app can't see it (`reach`, as for "ask
/// first", with a fix).
pub fn state(data: &Path, exe: &Path) -> Value {
    #[cfg(unix)]
    {
        match client::Client::connect(data, "app")
            .and_then(|mut c| c.call("identities.state", json!({})))
        {
            Ok(a) => {
                json!({"reach": "ready", "reason": null, "fix": null, "identities": a["identities"]})
            }
            Err(e) => refused(&e, exe),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = data;
        refused(
            "the access process isn't built for Windows yet (item 17)",
            exe,
        )
    }
}

fn refused(reason: &str, exe: &Path) -> Value {
    let reach = approvals::reach_of(reason);
    json!({
        "reach": reach.name(),
        "reason": reason,
        "fix": approvals::fix_for(reach, reason, exe),
        "identities": [],
    })
}

/// Starts (or restarts) `identity`'s sign-in; the answer says what to do next.
pub fn connect(data: &Path, identity: &str) -> Result<Value, String> {
    call(data, "identity.connect", identity)
}

/// Forgets this device's token and SSH key for `identity`.
pub fn forget(data: &Path, identity: &str) -> Result<Value, String> {
    call(data, "identity.forget", identity)
}

#[cfg(unix)]
fn call(data: &Path, method: &str, identity: &str) -> Result<Value, String> {
    client::Client::connect(data, "app")?.call(method, json!({"identity": identity}))
}

#[cfg(not(unix))]
fn call(_: &Path, _: &str, _: &str) -> Result<Value, String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use sy_access::daemon::{Ctx, Registry, Role, policy_path, transport};

    fn serve(data: &Path) {
        std::fs::write(
            policy_path(data),
            include_str!("../../../docs/stage-4/policy.example.toml"),
        )
        .unwrap();
        transport::start(Ctx {
            data: data.to_path_buf(),
            device: Some("personal-mbp".into()),
            hostname: String::new(),
            gh: "gh".into(),
            tokens: Default::default(),
            approvals: Default::default(),
            prompt: sy_access::daemon::no_prompt,
        })
        .unwrap();
    }

    fn me() -> std::path::PathBuf {
        std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap()
    }

    #[test]
    fn the_app_sees_identities_only_as_the_ui_role() {
        let d = tempfile::tempdir().unwrap();
        // As an agent's `sy` (a helper): refused, with how to register the app.
        Registry::register(d.path(), &me(), Role::Helper).unwrap();
        serve(d.path());
        let v = state(d.path(), &me());
        assert_eq!(v["reach"], "not_registered", "{v}");
        assert!(connect(d.path(), "gh-personal").is_err());
        assert!(forget(d.path(), "gh-personal").is_err());
        // As the app's own `ui` role: every identity, and no token anywhere.
        Registry::register(d.path(), &me(), Role::Ui).unwrap();
        let v = state(d.path(), &me());
        assert_eq!(v["reach"], "ready", "{v}");
        let ids: Vec<&str> = v["identities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap())
            .collect();
        assert!(
            ids.contains(&"gh-personal") && ids.contains(&"linear-personal"),
            "{ids:?}"
        );
        // gh-personal has no GitHub App named in the example policy: the app is told how.
        let a = connect(d.path(), "gh-personal").unwrap();
        assert_eq!(a["state"], "failed", "{a}");
        assert!(a["reason"].as_str().unwrap().contains("github_app"));
        let f = forget(d.path(), "gh-personal").unwrap();
        assert_eq!(f["token"], false, "{f}");
    }
}
