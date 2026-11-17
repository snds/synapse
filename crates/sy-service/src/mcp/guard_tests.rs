//! Exit test X4 and LS2 (Stage L item L1.6): a destructive tool never runs without asking a person
//! in the app, and the answer can't come from the agent's own channel. Each test runs a real
//! service API on a socket of its own, with the app known from a registry of its own.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sy_access::daemon::{Registry, Role};

use super::*;
use crate::api::Shared;
use crate::guard::{self, Guards};
use crate::server::{self, Client};

const LAYOUT: &str = r#"{"name": "t", "layout": [{"match": "AGENTS.md", "type": "workspace"},
    {"match": "_archive/**", "type": "archive"}, {"match": "notes/**/*.md", "type": "note"}]}"#;
const PLAN_MD: &str = "notes/plan.md";
const OLD_MD: &str = "notes/old.md";

struct World {
    ws: tempfile::TempDir,
    data: tempfile::TempDir,
    /// The access process's folder: its registry says which program is the app.
    access: PathBuf,
    socket: PathBuf,
    _server: server::Server,
    surface: Surface,
}

/// A workspace, a service serving it with asks that wait `wait`, and the MCP surface asking it.
fn world(wait: Duration) -> World {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    std::fs::create_dir_all(r.join("notes")).unwrap();
    std::fs::write(r.join("AGENTS.md"), "# Rules\n").unwrap();
    std::fs::write(r.join(PLAN_MD), "# Plan\n\nShip on Friday.\n").unwrap();
    std::fs::write(r.join(OLD_MD), "# Old\n").unwrap();
    let data = tempfile::tempdir().unwrap();
    let access = data.path().join("access");
    std::fs::create_dir_all(&access).unwrap();
    let layout = Layout::from_json(LAYOUT).unwrap();
    let mut ix = Index::open_in_memory(r, layout.clone()).unwrap();
    ix.refresh().unwrap();
    let shared =
        Shared::new(Arc::new(Mutex::new(ix))).with_guard(Guards::new(wait, Some(access.clone())));
    // The service starts locked only with a key provider; this one has none, so it is open.
    let socket = data.path().join("run").join("s.sock");
    let srv = server::start(Arc::new(shared), &socket).unwrap();
    let surface = Surface {
        root: r.to_path_buf(),
        layout,
        db: data.path().join("ix.sqlite"),
        store: Store::at(&data.path().join("proposals")),
        runs: data.path().join("runs"),
        records: None,
        contract: "AGENTS.md".to_owned(),
        now: || "2026-11-16T10:00:00Z".to_owned(),
        guard: Box::new(AppGuard {
            socket: socket.clone(),
        }),
    };
    World {
        ws,
        data,
        access,
        socket,
        _server: srv,
        surface,
    }
}

/// This test program, as the access process's caller check sees it.
fn me() -> PathBuf {
    std::env::current_exe().unwrap().canonicalize().unwrap()
}

/// The app: watches what's waiting, as the service's `ui` caller, and sends each ask it sees.
/// Returns once it has watched once (so the service knows an app is there), with the asks.
fn app_watching(socket: &Path) -> Receiver<Value> {
    let (tx, rx) = channel::<Value>();
    let (ready_tx, ready) = channel::<()>();
    let socket = socket.to_path_buf();
    std::thread::spawn(move || {
        let mut c = Client::connect(&socket, "app").unwrap();
        let mut after = c.call("guard_watch", json!({})).unwrap()["version"]
            .as_u64()
            .unwrap();
        let _ = ready_tx.send(());
        loop {
            let Ok(v) = c.call("guard_watch", json!({"after": after, "wait_s": 1})) else {
                return;
            };
            after = v["version"].as_u64().unwrap_or(after);
            for a in v["waiting"].as_array().into_iter().flatten() {
                if tx.send(a.clone()).is_err() {
                    return;
                }
            }
        }
    });
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    rx
}

/// The rule and the effect Synapse's harness asks of every proposal (L1.4), so a call reaches the
/// guard.
fn gated(mut args: Value) -> Value {
    args["rule"] = json!("AGENTS.md#rules");
    args["effect"] = json!({"guess": "The roadmap replaces the old plan notes.", "test": {"type": "repeat", "pattern": "old-plan"}, "window_days": 30});
    args
}

/// The agent's destructive call, on its own thread (it waits for the person).
fn retire(w: &World, args: Value) -> std::thread::JoinHandle<Outcome> {
    let args = gated(args);
    let s = Surface {
        root: w.surface.root.clone(),
        layout: w.surface.layout.clone(),
        db: w.surface.db.clone(),
        store: Store::at(w.surface.store.dir()),
        runs: w.surface.runs.clone(),
        records: None,
        contract: w.surface.contract.clone(),
        now: w.surface.now,
        guard: Box::new(AppGuard {
            socket: w.socket.clone(),
        }),
    };
    std::thread::spawn(move || s.call("propose_retire", &args, Some("claude-code")))
}

fn answer(socket: &Path, n: u64, yes: bool, plan: &str) -> Result<Value, String> {
    Client::connect(socket, "app")?.call("guard_answer", json!({"n": n, "yes": yes, "plan": plan}))
}

fn nothing_proposed(w: &World) {
    assert!(w.surface.store.list().unwrap().is_empty(), "nothing saved");
    assert!(w.ws.path().join(PLAN_MD).exists(), "nothing moved");
}

#[test]
fn x4_with_no_app_it_refuses_at_once() {
    let w = world(Duration::from_secs(30));
    let start = Instant::now();
    let (text, err) = w.surface.call(
        "propose_retire",
        &gated(json!({"paths": [PLAN_MD], "why": "done"})),
        Some("claude-code"),
    );
    assert!(err, "{text}");
    assert_eq!(text, guard::NO_APP);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "no wait for no one"
    );
    nothing_proposed(&w);
    // And with no service at all.
    let mut gone = world(Duration::from_secs(30));
    gone.surface.guard = Box::new(AppGuard {
        socket: gone.data.path().join("nowhere.sock"),
    });
    let (text, err) = gone.surface.call(
        "propose_retire",
        &gated(json!({"paths": [PLAN_MD], "why": "done"})),
        None,
    );
    assert!(err && text == guard::NO_APP, "{text}");
    nothing_proposed(&gone);
}

#[test]
fn x4_no_answer_in_time_is_a_no() {
    let w = world(Duration::from_secs(1));
    Registry::register(&w.access, &me(), Role::Ui).unwrap();
    let asks = app_watching(&w.socket);
    let call = retire(&w, json!({"paths": [PLAN_MD], "why": "done"}));
    let seen = asks.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(seen["refused_in"].as_u64().unwrap() <= 1);
    let (text, err) = call.join().unwrap();
    assert!(err, "{text}");
    assert_eq!(text, guard::TIMED_OUT);
    // An answer after the time is up counts for nothing.
    let late = answer(
        &w.socket,
        seen["n"].as_u64().unwrap(),
        true,
        seen["plan"].as_str().unwrap(),
    )
    .unwrap();
    assert_eq!(late["answered"], false);
    nothing_proposed(&w);
}

#[test]
fn x4_a_no_in_the_app_stops_it() {
    let w = world(Duration::from_secs(30));
    Registry::register(&w.access, &me(), Role::Ui).unwrap();
    let asks = app_watching(&w.socket);
    let call = retire(&w, json!({"paths": [PLAN_MD], "why": "done"}));
    let seen = asks.recv_timeout(Duration::from_secs(5)).unwrap();
    let n = seen["n"].as_u64().unwrap();
    assert_eq!(answer(&w.socket, n, false, "").unwrap()["answered"], true);
    let (text, err) = call.join().unwrap();
    assert!(err, "{text}");
    assert_eq!(text, guard::DECLINED);
    nothing_proposed(&w);
}

#[test]
fn x4_the_agent_cant_answer_through_mcp() {
    let w = world(Duration::from_secs(1));
    Registry::register(&w.access, &me(), Role::Ui).unwrap();
    let _asks = app_watching(&w.socket);
    // An argument that claims a yes is refused before anyone is asked.
    let (text, err) = w.surface.call(
        "propose_retire",
        &json!({"paths": [PLAN_MD], "why": "done", "confirmed": true}),
        Some("claude-code"),
    );
    assert!(err && text.contains("no argument"), "{text}");
    // No MCP tool answers an ask: none names the guard, an answer or a confirmation, and none
    // takes an ask's number.
    for spec in catalog::specs() {
        for word in ["guard", "answer", "confirm", "approve"] {
            assert!(!spec.name.contains(word), "{}", spec.name);
        }
        assert!(
            !spec.takes("n") && !spec.takes("plan") && !spec.takes("yes"),
            "{}",
            spec.name
        );
    }
    // The agent asking again, through the service itself, gets only its own wait and a no.
    let mut c = Client::connect(&w.socket, "agent").unwrap();
    let plan = "0".repeat(64);
    let a = c
        .call(
            "guard_ask",
            json!({"tool": "propose_retire", "agent": "x", "title": "t", "why": "w",
                   "removes": [PLAN_MD], "creates": ["_archive/notes/plan.md"], "plan": plan}),
        )
        .unwrap();
    assert_eq!(a["answer"], "no");
    nothing_proposed(&w);
}

#[test]
fn x4_the_agent_cant_answer_from_its_shell() {
    let w = world(Duration::from_secs(3));
    Registry::register(&w.access, &me(), Role::Ui).unwrap();
    let asks = app_watching(&w.socket);
    let call = retire(&w, json!({"paths": [PLAN_MD], "why": "done"}));
    let seen = asks.recv_timeout(Duration::from_secs(5)).unwrap();
    let (n, plan) = (
        seen["n"].as_u64().unwrap(),
        seen["plan"].as_str().unwrap().to_owned(),
    );
    // A program running as you that isn't the app (another program from the agent's shell),
    // through the same socket: refused, whatever it sends.
    if let Some(said) = shell_answer(&w.socket, n, &plan) {
        assert!(said.contains("only the app answers"), "{said}");
    }
    // The agent's `sy`, registered as a helper: refused to watch and to answer.
    Registry::register(&w.access, &me(), Role::Helper).unwrap();
    let e = answer(&w.socket, n, true, &plan).unwrap_err();
    assert!(
        e.contains("only the app answers") && e.contains("helper"),
        "{e}"
    );
    let e = Client::connect(&w.socket, "sy")
        .unwrap()
        .call("guard_watch", json!({}))
        .unwrap_err();
    assert!(e.contains("only the app answers"), "{e}");
    // A program that was never registered at all.
    std::fs::remove_file(sy_access::daemon::helpers_path(&w.access)).unwrap();
    let e = answer(&w.socket, n, true, &plan).unwrap_err();
    assert!(e.contains("isn't a registered helper"), "{e}");
    // So no one answered, and it ran out: a no.
    let (text, err) = call.join().unwrap();
    assert!(err && text == guard::TIMED_OUT, "{text}");
    nothing_proposed(&w);
}

/// A yes sent by another program (python, as an agent's shell could run it) on the service's
/// socket: what the service said, or None when python isn't on this machine.
fn shell_answer(socket: &Path, n: u64, plan: &str) -> Option<String> {
    let script = r#"
import json, socket, sys
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); f = s.makefile("rw")
for i, (m, p) in enumerate([("hello", {"api": 1}), ("guard_answer", {"n": int(sys.argv[2]), "yes": True, "plan": sys.argv[3]})]):
    f.write(json.dumps({"jsonrpc": "2.0", "id": i, "method": m, "params": p}) + "\n"); f.flush()
    line = f.readline()
print(line)
"#;
    let out = std::process::Command::new("python3")
        .args(["-I", "-c", script])
        .arg(socket)
        .arg(n.to_string())
        .arg(plan)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn x4_a_yes_saves_exactly_the_plan_shown() {
    let w = world(Duration::from_secs(30));
    Registry::register(&w.access, &me(), Role::Ui).unwrap();
    let asks = app_watching(&w.socket);
    let before = snapshot(w.ws.path());
    let call = retire(
        &w,
        json!({"paths": [PLAN_MD, OLD_MD], "why": "replaced by the roadmap"}),
    );
    let seen = asks.recv_timeout(Duration::from_secs(5)).unwrap();
    // The app sees exactly what goes, where its text is kept, who asks and why.
    assert_eq!(seen["tool"], "propose_retire");
    assert_eq!(seen["agent"], "claude-code");
    assert_eq!(seen["title"], "Retire 2 items");
    assert_eq!(seen["why"], "replaced by the roadmap");
    assert_eq!(seen["removes"], json!([PLAN_MD, OLD_MD]));
    assert_eq!(
        seen["creates"],
        json!(["_archive/notes/plan.md", "_archive/notes/old.md"])
    );
    let (n, plan) = (
        seen["n"].as_u64().unwrap(),
        seen["plan"].as_str().unwrap().to_owned(),
    );
    // A yes for any other plan is refused, and the ask still waits.
    let e = answer(&w.socket, n, true, &"f".repeat(64)).unwrap_err();
    assert!(e.contains("isn't the plan"), "{e}");
    assert_eq!(answer(&w.socket, n, true, &plan).unwrap()["answered"], true);
    assert_eq!(
        answer(&w.socket, n, true, &plan).unwrap()["answered"],
        false,
        "an answer counts once"
    );
    let (text, err) = call.join().unwrap();
    assert!(!err, "{text}");
    assert_eq!(
        snapshot(w.ws.path()),
        before,
        "a yes proposes; nothing is written yet"
    );
    let saved = &w.surface.store.list().unwrap()[0];
    let proposal = saved.proposal().unwrap();
    assert_eq!(plan_hash(&proposal), plan, "saved exactly as shown");
    let removed: Vec<&str> = proposal
        .changes
        .iter()
        .filter(|c| c.removes)
        .map(|c| c.path.as_str())
        .collect();
    assert_eq!(removed, [PLAN_MD, OLD_MD]);
    // Accepted, it does exactly that: the two files go, their bytes kept in the archive, and
    // nothing else changes. Undo puts every byte back.
    let applied = sy_write::apply(w.ws.path(), &proposal, Duration::ZERO).unwrap();
    let mut expected = before.clone();
    for (from, to) in [
        (PLAN_MD, "_archive/notes/plan.md"),
        (OLD_MD, "_archive/notes/old.md"),
    ] {
        let bytes = expected.remove(from).unwrap();
        expected.insert(to.to_owned(), bytes);
    }
    let after: std::collections::BTreeMap<_, _> = snapshot(w.ws.path());
    assert_eq!(after, expected);
    sy_write::undo(w.ws.path(), &applied).unwrap();
    assert_eq!(snapshot(w.ws.path()), before, "byte for byte");
}

/// Every file in the workspace and its bytes.
fn snapshot(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out);
    out
}
