//! When Synapse's access locks (D289): the setting in Device and security. Like connecting an
//! identity, the shell asks the access process itself, as its `ui` role, so an agent can't change it.

use std::path::Path;

use serde_json::{Value, json};

use crate::approvals;

/// The choice, or why the app can't see it (`reach`, as for "ask first", with a fix). `supported`
/// is false where the access process can't tell that the computer locked.
pub fn state(data: &Path, exe: &Path) -> Value {
    match call(data, "lock.get", json!({})) {
        Ok(a) => {
            json!({"reach": "ready", "reason": null, "fix": null, "supported": a["supported"], "when": a["when"]})
        }
        Err(e) => {
            let reach = approvals::reach_of(&e);
            json!({
                "reach": reach.name(),
                "reason": e,
                "fix": approvals::fix_for(reach, &e, exe),
                // Mac only, until the access process runs on Windows (item 17).
                "supported": cfg!(target_os = "macos"),
                "when": null,
            })
        }
    }
}

/// Changes it: `sleep`, `screen` or `never`.
pub fn set(data: &Path, when: &str) -> Result<(), String> {
    call(data, "lock.set", json!({"when": when})).map(drop)
}

#[cfg(unix)]
fn call(data: &Path, method: &str, params: Value) -> Result<Value, String> {
    sy_access::client::Client::connect(data, "app")?.call(method, params)
}

#[cfg(not(unix))]
fn call(_: &Path, _: &str, _: Value) -> Result<Value, String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::Arc;
    use sy_access::daemon::{Ctx, Registry, Role, TokenStore, transport};
    use sy_access::lock::{Lock, This, When};

    #[test]
    fn the_app_reads_and_changes_it_only_as_the_ui_role() {
        let d = tempfile::tempdir().unwrap();
        let me = std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap();
        let lock = Arc::new(Lock::new(d.path(), Box::new(This)));
        // As an agent's `sy` (a helper): refused, with how to register the app.
        Registry::register(d.path(), &me, Role::Helper).unwrap();
        transport::start(Ctx {
            data: d.path().to_path_buf(),
            device: None,
            hostname: String::new(),
            gh: "gh".into(),
            tokens: Arc::new(TokenStore::default().with_lock(lock.clone())),
            approvals: Default::default(),
            prompt: sy_access::daemon::no_prompt,
        })
        .unwrap();
        assert_eq!(state(d.path(), &me)["reach"], "not_registered");
        assert!(set(d.path(), "never").is_err());
        assert_eq!(lock.when(), When::Sleep);
        // As the app's own `ui` role.
        Registry::register(d.path(), &me, Role::Ui).unwrap();
        let v = state(d.path(), &me);
        assert_eq!(
            (&v["reach"], &v["when"]),
            (&json!("ready"), &json!("sleep")),
            "{v}"
        );
        set(d.path(), "screen").unwrap();
        assert_eq!(state(d.path(), &me)["when"], "screen");
    }
}
