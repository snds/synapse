//! The destructive-tool guard in the window (Stage L item L1.6, SY-05, LS2, X4): an agent's
//! `propose_retire` waits in the service for a person's yes, and this shell is the one place it
//! can come from.
//!
//! - **Who answers:** this shell, through the service's `guard_watch` and `guard_answer`. The
//!   service lets only the program registered as the access process's `ui` role call them (D110),
//!   so the window never gets these methods on its list, and an agent's `sy` or shell can't call
//!   them either.
//! - **Live:** one watch at a time; the service answers when what's waiting changes, or after
//!   [`WATCH_S`] seconds. While the shell watches, the service knows an app is there to ask;
//!   without it, every destructive tool is refused at once.
//! - **A yes names the plan** the window showed, so the service saves exactly that.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use sy_service::server::Client;

/// The event every change in what's waiting is sent to the window on.
pub const EVENT: &str = "sy:guard";
/// The event that opens the dialog (a click on the notification).
pub const OPEN_EVENT: &str = "sy:guard-open";
/// The link a notification opens.
pub const LINK: &str = "sy-app://guard";
/// How long one watch waits for news.
pub const WATCH_S: u64 = sy_service::guard::WATCH_MAX_S;

/// What the window gets: whether the shell can answer, why not, and the asks waiting.
pub fn view(reason: Option<&str>, version: u64, waiting: Value) -> Value {
    json!({
        "reach": if reason.is_none() { "ready" } else if reason.is_some_and(|r| r.contains("only the app answers")) { "not_registered" } else { "off" },
        "reason": reason,
        "version": version,
        "waiting": if waiting.is_array() { waiting } else { json!([]) },
    })
}

/// The person's answer to ask `n`, for the plan they saw. False when it's no longer waiting.
pub fn answer(socket: &Path, n: u64, yes: bool, plan: &str) -> Result<bool, String> {
    let a = Client::connect(socket, "app")?
        .call("guard_answer", json!({"n": n, "yes": yes, "plan": plan}))?;
    Ok(a["answered"].as_bool().unwrap_or(false))
}

/// A notification's words for a new ask: never the files (it can show on a locked screen, T3).
pub fn notice(w: &Value) -> (String, String) {
    let agent = w["agent"].as_str().unwrap_or("An agent");
    (
        format!("{agent} wants to archive files"),
        "Open the app to confirm or cancel. No answer in 2 minutes is a no.".to_owned(),
    )
}

/// Follows what's waiting for the window: `send` gets every view that differs from the last.
/// Between tries it waits with `pause`. Returns only when `stop` says so.
pub fn follow(
    socket: &Path,
    mut send: impl FnMut(&Value),
    pause: impl Fn(Duration),
    stop: impl Fn() -> bool,
) {
    let mut last = Value::Null;
    let mut put = |v: Value| {
        if v != last {
            send(&v);
            last = v;
        }
    };
    while !stop() {
        let refused = watch(socket, &mut put, &stop);
        if !stop() {
            // A program the service doesn't know as the app tries rarely; a stopped service soon.
            pause(if refused {
                Duration::from_secs(60)
            } else {
                Duration::from_secs(2)
            });
        }
    }
}

/// One connection's watches, until it fails. True when the service refused this program.
fn watch(socket: &Path, put: &mut impl FnMut(Value), stop: &impl Fn() -> bool) -> bool {
    let mut c = match Client::connect(socket, "app-guard") {
        Ok(c) => c,
        Err(e) => {
            put(view(Some(&e), 0, json!([])));
            return false;
        }
    };
    let mut after: Option<u64> = None;
    while !stop() {
        let params = match after {
            Some(v) => json!({"after": v, "wait_s": WATCH_S}),
            None => json!({}),
        };
        match c.call("guard_watch", params) {
            Ok(a) => {
                let v = a["version"].as_u64().unwrap_or(0);
                after = Some(v);
                put(view(None, v, a["waiting"].clone()));
            }
            Err(e) => {
                let refused = e.contains("only the app answers");
                put(view(Some(&e), 0, json!([])));
                return refused;
            }
        }
    }
    false
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use sy_access::daemon::{Registry, Role};
    use sy_service::api::Shared;
    use sy_service::guard::Guards;

    fn me() -> std::path::PathBuf {
        std::env::current_exe().unwrap().canonicalize().unwrap()
    }

    /// A real service API in a folder of its own, its app known from `access`.
    fn service(dir: &Path, access: &Path) -> (std::path::PathBuf, sy_service::server::Server) {
        let ws = dir.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(ws.join("AGENTS.md"), "# A\n").unwrap();
        let layout = sy_model::layout::Layout::from_json(
            r#"{"name": "t", "layout": [{"match": "AGENTS.md", "type": "workspace"}]}"#,
        )
        .unwrap();
        let mut ix = sy_index::Index::open_in_memory(&ws, layout).unwrap();
        ix.refresh().unwrap();
        let shared = Shared::new(Arc::new(Mutex::new(ix))).with_guard(Guards::new(
            Duration::from_secs(30),
            Some(access.to_path_buf()),
        ));
        let socket = dir.join("run").join("s.sock");
        let srv = sy_service::server::start(Arc::new(shared), &socket).unwrap();
        (socket, srv)
    }

    fn ask(socket: &Path) -> std::thread::JoinHandle<Value> {
        let socket = socket.to_path_buf();
        std::thread::spawn(move || {
            Client::connect(&socket, "mcp-guard")
                .unwrap()
                .call(
                    "guard_ask",
                    json!({"tool": "propose_retire", "agent": "claude-code", "title": "Retire notes/a.md",
                           "why": "done", "removes": ["notes/a.md"], "creates": ["_archive/notes/a.md"],
                           "plan": "a".repeat(64)}),
                )
                .unwrap()
        })
    }

    #[test]
    fn a_program_that_isnt_the_app_is_told_so() {
        let d = tempfile::tempdir().unwrap();
        let access = d.path().join("access");
        std::fs::create_dir_all(&access).unwrap();
        let (socket, _srv) = service(d.path(), &access);
        let mut sent = Vec::new();
        assert!(watch(&socket, &mut |v| sent.push(v), &|| false));
        assert_eq!(sent[0]["reach"], "not_registered", "{}", sent[0]);
        // With no app watching, an ask is a no at once.
        assert_eq!(ask(&socket).join().unwrap()["answer"], "no");
    }

    #[test]
    fn the_app_follows_the_asks_and_answers_with_the_plan() {
        let d = tempfile::tempdir().unwrap();
        let access = d.path().join("access");
        std::fs::create_dir_all(&access).unwrap();
        Registry::register(&access, &me(), Role::Ui).unwrap();
        let (socket, _srv) = service(d.path(), &access);
        let (tx, rx) = std::sync::mpsc::channel::<Value>();
        let stop = Arc::new(AtomicBool::new(false));
        let (s, st) = (socket.clone(), stop.clone());
        std::thread::spawn(move || {
            follow(
                &s,
                |v| {
                    let _ = tx.send(v.clone());
                },
                std::thread::sleep,
                || st.load(Ordering::SeqCst),
            );
        });
        let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(first["reach"], "ready");
        assert_eq!(first["waiting"], json!([]));
        let waiting = ask(&socket);
        // The follower may send a view from before the ask landed (the watch reconnects, or the
        // view was taken in between): the one to check is the first that lists it.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let next = loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let v = rx.recv_timeout(left).unwrap();
            if v["waiting"].as_array().is_some_and(|a| !a.is_empty()) {
                break v;
            }
        };
        let w = &next["waiting"][0];
        assert_eq!(w["removes"], json!(["notes/a.md"]));
        assert_eq!(w["creates"], json!(["_archive/notes/a.md"]));
        let (title, body) = notice(w);
        assert!(title.contains("claude-code") && !body.contains("notes/a.md"));
        let n = w["n"].as_u64().unwrap();
        assert!(answer(&socket, n, true, &"a".repeat(64)).unwrap());
        assert_eq!(waiting.join().unwrap()["answer"], "yes");
        assert!(!answer(&socket, n, true, &"a".repeat(64)).unwrap(), "once");
        stop.store(true, Ordering::SeqCst);
    }
}
