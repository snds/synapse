//! Remote context (Warpcore w6-01) over a real socket: the token, the peers, what may leave, and
//! the lock.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sy_index::Index;
use sy_model::layout::Layout;
use sy_service::api::Shared;
use sy_service::lock::{Lock, UncheckedKey};
use sy_service::remote::{self, Config};

const LAYOUT: &str = r#"{"name": "t", "default_persona": "personal", "layout": [{"match": "**/*.md", "type": "note"}, {"match": "**/*.json", "type": "data"}], "exclude": [{"match": "private/**", "reason": "kept out"}]}"#;
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A workspace whose `plan` trigger loads a personal file, a work file, a file marked to stay, a
/// file under a folder you exclude, and one the layout excludes.
fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "03-skills/skills.registry.json",
        r#"{"skills": {
            "plan": {"triggers": ["plan"]},
            "acme": {"triggers": ["plan"]},
            "stay": {"triggers": ["plan"]},
            "client": {"triggers": ["plan"], "path": "07-projects/client-x/SKILL.md"},
            "hidden": {"triggers": ["plan"], "path": "private/SKILL.md"}
        }}"#,
    );
    write(
        r,
        "03-skills/plan/SKILL.md",
        "---\nname: plan\n---\nPlan in small steps.\n",
    );
    write(
        r,
        "03-skills/acme/SKILL.md",
        "---\nname: acme\npersona: work\n---\nAcme's secrets.\n",
    );
    write(
        r,
        "03-skills/stay/SKILL.md",
        "---\nname: stay\nremote: false\n---\nStays here.\n",
    );
    write(
        r,
        "07-projects/client-x/SKILL.md",
        "---\nname: client\n---\nClient X.\n",
    );
    write(r, "private/SKILL.md", "---\nname: hidden\n---\nHidden.\n");
    dir
}

fn index(root: &Path) -> Arc<Mutex<Index>> {
    let mut ix = Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    Arc::new(Mutex::new(ix))
}

fn listen(shared: Shared, allow: &str) -> SocketAddr {
    listen_with(shared, allow, false)
}

fn listen_with(shared: Shared, allow: &str, linear: bool) -> SocketAddr {
    listen_doors(shared, allow, linear, false)
}

fn listen_doors(shared: Shared, allow: &str, linear: bool, transcripts: bool) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = Config {
        listen: listener.local_addr().unwrap(),
        allow: vec![allow.parse::<IpAddr>().unwrap()],
        token: TOKEN.into(),
        exclude: vec!["07-projects/client-*".into()],
        linear,
        transcripts,
    };
    remote::serve_on(Arc::new(shared), config, listener).address
}

fn paths(answer: &Value) -> Vec<&str> {
    answer["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect()
}

#[test]
fn sends_only_what_may_leave_and_only_with_the_token() {
    let ws = workspace();
    let at = listen(Shared::new(index(ws.path())), "127.0.0.1");

    let (status, answer) = remote::ask(at, TOKEN, "plan the week").unwrap();
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["state"], "attached");
    assert_eq!(paths(&answer), ["03-skills/plan/SKILL.md"]);
    assert_eq!(
        answer["skills"],
        json!(["plan"]),
        "withheld skills aren't named"
    );
    assert!(
        answer["files"][0]["text"]
            .as_str()
            .unwrap()
            .contains("small steps")
    );
    // Work, marked, excluded by you, and excluded by the layout.
    assert_eq!(answer["withheld"], 4, "{answer}");
    // What was held back is counted, never named.
    let text = answer.to_string();
    for word in ["acme", "Acme", "client", "Stays", "private", "Hidden"] {
        assert!(!text.contains(word), "{word} leaked: {text}");
    }

    let (status, _) = remote::ask(at, "0123456789abcdef0123456789abcdeX", "plan").unwrap();
    assert_eq!(status, 401);
    let (status, _) = remote::ask(at, "", "plan").unwrap();
    assert_eq!(status, 401);

    let (status, answer) = remote::ask(at, TOKEN, "nothing matches this").unwrap();
    assert_eq!(status, 200);
    assert_eq!(answer["state"], "none");
}

#[test]
fn other_methods_and_paths_get_nothing() {
    let ws = workspace();
    let at = listen(Shared::new(index(ws.path())), "127.0.0.1");
    let send = |raw: String| {
        let mut s = TcpStream::connect(at).unwrap();
        s.write_all(raw.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    };
    let auth = format!("Authorization: Bearer {TOKEN}\r\n");
    let got = send(format!("GET /v1/context HTTP/1.1\r\n{auth}\r\n"));
    assert!(got.starts_with("HTTP/1.1 405"), "{got}");
    let got = send(format!(
        "POST /v1/file HTTP/1.1\r\n{auth}Content-Length: 2\r\n\r\n{{}}"
    ));
    assert!(got.starts_with("HTTP/1.1 404"), "{got}");
    // Without the token, even a wrong path says only "token".
    let got = send("POST /v1/file HTTP/1.1\r\n\r\n".into());
    assert!(got.starts_with("HTTP/1.1 401"), "{got}");
    let got = send(format!(
        "POST /v1/context HTTP/1.1\r\n{auth}Content-Length: 999999\r\n\r\n"
    ));
    assert!(got.starts_with("HTTP/1.1 413"), "{got}");
}

#[test]
fn a_peer_not_allowed_is_dropped_unread() {
    let ws = workspace();
    let at = listen(Shared::new(index(ws.path())), "100.64.0.9");
    let answer = remote::ask(at, TOKEN, "plan");
    assert!(answer.is_err(), "{answer:?}");
}

#[test]
fn locked_sends_nothing() {
    let ws = workspace();
    let key = UncheckedKey(sy_write::keys::generate());
    let lock = Lock::new(
        Some(Box::new(key)),
        Duration::from_secs(900),
        Instant::now(),
    );
    assert!(lock.locked());
    let at = listen(Shared::new(index(ws.path())).with_lock(lock), "127.0.0.1");
    let (status, answer) = remote::ask(at, TOKEN, "plan").unwrap();
    assert_eq!(status, 423);
    assert_eq!(answer, json!({"state": "locked"}));
}

/// Sends one POST and gives back the status line's code.
fn post(at: SocketAddr, path: &str, token: &str, body: &str) -> u16 {
    let mut s = TcpStream::connect(at).unwrap();
    let raw = format!(
        "POST {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out.split_whitespace().nth(1).unwrap().parse().unwrap()
}

#[test]
fn the_linear_door_is_closed_unless_turned_on_and_takes_only_the_five_calls() {
    let ws = workspace();
    let off = listen(Shared::new(index(ws.path())), "127.0.0.1");
    assert_eq!(post(off, "/v1/linear/status", TOKEN, "{}"), 404);
    let on = listen_with(Shared::new(index(ws.path())), "127.0.0.1", true);
    assert_eq!(
        post(
            on,
            "/v1/linear/status",
            "wrong-token-wrong-token-wrong-token",
            "{}"
        ),
        401
    );
    assert_eq!(post(on, "/v1/linear/query", TOKEN, "{}"), 404);
    assert_eq!(post(on, "/v1/linear/status", TOKEN, "not json"), 400);
    // No sy beside the test program: the call can't be carried, and says so. On Windows cargo puts
    // one there, and it refuses, since the mirror runs on the Mac.
    let uncarried = if sy_service::keeper::sy_beside().is_some() {
        403
    } else {
        503
    };
    assert_eq!(
        post(
            on,
            "/v1/linear/status",
            TOKEN,
            r#"{"issue_id":"iss-1","status":"done"}"#
        ),
        uncarried
    );
}

#[test]
fn the_transcripts_door_is_closed_unless_turned_on_and_finds_nothing_without_a_personal_repo() {
    let ws = workspace();
    let off = listen(Shared::new(index(ws.path())), "127.0.0.1");
    assert_eq!(post(off, "/v1/transcripts/list", TOKEN, "{}"), 404);
    let on = listen_doors(Shared::new(index(ws.path())), "127.0.0.1", false, true);
    assert_eq!(
        post(
            on,
            "/v1/transcripts/list",
            "wrong-token-wrong-token-wrong-token",
            "{}"
        ),
        401
    );
    assert_eq!(post(on, "/v1/transcripts/delete", TOKEN, "{}"), 404);
    assert_eq!(post(on, "/v1/transcripts/read", TOKEN, "not json"), 400);
    assert_eq!(post(on, "/v1/transcripts/read", TOKEN, "{}"), 400);
    // No policy classes anything personal here, so no session is found by id.
    let read = post(
        on,
        "/v1/transcripts/read",
        TOKEN,
        r#"{"app":"claude-code","id":"aaaa-1111"}"#,
    );
    assert!(read == 404 || read == 503, "{read}");
}
