//! The relay's refusals (item 12): every way `sy mcp <service>` can be turned away reaches the
//! agent app, with the reason and a fix to paste, and the relay stays up and connects once access
//! is back, with no restart of the app.
use crate::client;
use crate::daemon::{Ctx, Registry, Role, helpers_path, policy_path, socket_path, transport};
use crate::relay::{REFUSED, Refusal, Serve, ToolCache, Upstream, WAITING_TAIL, open, serve};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");
const PERSONAL: &str = "https://github.com/snds/app.git";
const EMPLOYER: &str = "https://github.com/acme-employer/app.git";

fn this_test_program() -> std::path::PathBuf {
    std::env::current_exe().unwrap().canonicalize().unwrap()
}

/// A real access process on a socket in `data`, with the example policy.
fn start(data: &Path) {
    std::fs::write(policy_path(data), POLICY).unwrap();
    let ctx = Ctx {
        data: data.to_path_buf(),
        device: Some("personal-mbp".into()),
        hostname: String::new(),
        gh: "gh".into(),
        tokens: Default::default(),
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    };
    transport::start(ctx).unwrap();
}

fn refused(data: &Path, remote: &str) -> Refusal {
    match open(data, "linear", &[remote.to_owned()], data, "claude-code") {
        Err(r) => r,
        Ok(_) => panic!("the relay opened"),
    }
}

/// A [`Write`] that hands each finished line to a channel, so a test reads the relay's answers
/// as they come.
struct Lines(Sender<String>, Vec<u8>);

impl Write for Lines {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.1.extend_from_slice(b);
        while let Some(at) = self.1.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.1.drain(..=at).collect();
            let _ = self
                .0
                .send(String::from_utf8_lossy(&line).trim_end().to_owned());
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A relay as an agent app sees it: send lines in, read answers out.
struct App {
    to: Option<Sender<String>>,
    from: Receiver<String>,
    done: std::thread::JoinHandle<bool>,
}

impl App {
    fn send(&self, v: Value) {
        self.to.as_ref().unwrap().send(v.to_string()).unwrap();
    }
    /// The next line the relay sends the app.
    fn next(&self) -> Value {
        let l = self
            .from
            .recv_timeout(Duration::from_secs(20))
            .expect("the relay said nothing");
        serde_json::from_str(&l).unwrap()
    }
    /// Lines until the answer to `id`, which is returned; the ones before it too.
    fn answer(&self, id: Value) -> (Value, Vec<Value>) {
        let mut before = vec![];
        loop {
            let m = self.next();
            if m["id"] == id && m.get("method").is_none() {
                return (m, before);
            }
            before.push(m);
        }
    }
    fn close(mut self) -> bool {
        self.to = None;
        self.done.join().unwrap()
    }
}

fn fast(_: u32) -> Duration {
    Duration::from_millis(50)
}

fn relay_with(
    open: impl FnMut() -> Result<Upstream, Refusal> + Send + 'static,
    cache: Option<ToolCache>,
) -> App {
    let (to, app) = channel();
    let (tx, from) = channel();
    let done = std::thread::spawn(move || {
        serve(Serve {
            service: "linear",
            open: Box::new(open),
            app,
            out: Lines(tx, vec![]),
            cache,
            backoff: fast,
            note: Box::new(|_: &str| {}),
        })
    });
    App {
        to: Some(to),
        from,
        done,
    }
}

fn initialize(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "an agent app", "version": "1"}}})
}

fn call(id: u64, tool: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": {}}})
}

/// What an agent app is told while refused: `initialize` succeeds and its instructions carry the
/// whole line, and a tool call is answered with the same line as an error result. The fix comes
/// first, so an app that shows only the start still shows the command.
fn shown(r: &Refusal) -> String {
    let fixed = r.clone();
    let app = relay_with(move || Err(fixed.clone()), None);
    app.send(initialize(0));
    let (a, _) = app.answer(json!(0));
    assert!(a.get("error").is_none(), "{a}");
    assert_eq!(
        a["result"]["capabilities"]["tools"]["listChanged"], true,
        "{a}"
    );
    let said = a["result"]["instructions"].as_str().unwrap().to_owned();
    assert_eq!(said, r.waiting_line("linear"));
    app.send(call(1, "list_issues"));
    let (c, _) = app.answer(json!(1));
    assert_eq!(c["result"]["isError"], true, "{c}");
    assert_eq!(c["result"]["content"][0]["text"], said.as_str(), "{c}");
    assert!(!app.close(), "never opened");
    assert!(said.starts_with("sy mcp linear: refused. Fix: "), "{said}");
    assert!(said.ends_with(WAITING_TAIL), "{said}");
    assert!(!r.fix.is_empty(), "{r:?}");
    let (fix, reason) = (said.find(&r.fix).unwrap(), said.find(". Reason: ").unwrap());
    assert!(fix < reason, "{said}");
    assert!(said.contains(&format!(". Reason: {}.", r.reason)), "{said}");
    said
}

#[test]
fn a_stopped_access_process_is_named_with_how_to_start_it() {
    let d = tempfile::tempdir().unwrap();
    let r = refused(d.path(), PERSONAL);
    assert_eq!(r.reason, client::NOT_RUNNING);
    let said = shown(&r);
    assert!(said.contains("sy-access serve"), "{said}");
}

#[test]
fn a_blocked_socket_is_named_with_the_sandbox_fix() {
    use std::os::unix::fs::PermissionsExt;
    // A folder this user may not enter stands in for a sandbox that denies the socket.
    let d = tempfile::tempdir().unwrap();
    let run = d.path().join("run");
    std::fs::create_dir(&run).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o000)).unwrap();
    let r = refused(d.path(), PERSONAL);
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(r.reason.starts_with(client::BLOCKED), "{}", r.reason);
    let said = shown(&r);
    assert!(
        said.contains(&socket_path(d.path()).display().to_string()),
        "{said}"
    );
    assert!(
        said.contains("sandbox") && !said.contains("sy-access serve"),
        "{said}"
    );
}

#[test]
fn an_unregistered_program_is_told_the_command_that_registers_it() {
    let d = tempfile::tempdir().unwrap();
    start(d.path());
    let r = refused(d.path(), PERSONAL);
    assert!(r.reason.ends_with("isn't a registered helper"), "{r:?}");
    let said = shown(&r);
    let me = this_test_program().display().to_string();
    assert!(
        said.contains(&format!("sy-access register helper {me}`")),
        "{said}"
    );
}

#[test]
fn a_rebuilt_program_is_told_the_command_that_registers_it_again() {
    let d = tempfile::tempdir().unwrap();
    Registry::register(d.path(), &this_test_program(), Role::Helper).unwrap();
    // The registry records a different hash, as it does after a rebuild.
    let mut reg = Registry::load(d.path()).unwrap();
    reg.helpers[0].sha256 = "0".repeat(64);
    std::fs::write(helpers_path(d.path()), serde_json::to_string(&reg).unwrap()).unwrap();
    start(d.path());
    let r = refused(d.path(), PERSONAL);
    assert!(
        r.reason.ends_with("has changed since it was registered"),
        "{r:?}"
    );
    let said = shown(&r);
    let me = this_test_program().display().to_string();
    assert!(said.contains("in a plain terminal"), "{said}");
    assert!(
        said.contains(&format!("sy-access register helper {me}`")),
        "{said}"
    );
    assert!(said.contains("a rebuild changes its SHA-256"), "{said}");
}

#[test]
fn the_command_to_paste_fits_in_what_an_app_shows_first() {
    // Claude Code hands its model about the first 200 characters of a failed server's error.
    // With paths as long as a build folder's, the whole command is inside that.
    let sy = "/Users/someone/Projects/workshop/target/debug/sy";
    let access = "/Users/someone/Projects/workshop/target/debug/sy-access";
    let reason = format!("{sy} has changed since it was registered");
    let r = Refusal {
        fix: client::fix_with(&reason, access),
        reason,
    };
    let said = r.line("linear");
    let command = format!("`{access} register helper {sy}`");
    let ends = said.find(&command).unwrap() + command.len();
    assert!(ends <= 200, "{ends}: {said}");
}

#[test]
fn a_request_the_access_process_turns_down_points_at_the_audit_log() {
    let d = tempfile::tempdir().unwrap();
    // Registered, but not as a helper: the access process answers `gateway.open` with an error.
    Registry::register(d.path(), &this_test_program(), Role::Ui).unwrap();
    start(d.path());
    let r = refused(d.path(), PERSONAL);
    assert!(r.reason.contains("only for helpers"), "{r:?}");
    let said = shown(&r);
    assert!(said.contains("sy-access audit --last 5"), "{said}");
}

#[test]
fn the_access_process_own_refusals_keep_their_reason_and_fix() {
    let d = tempfile::tempdir().unwrap();
    Registry::register(d.path(), &this_test_program(), Role::Helper).unwrap();
    std::fs::write(
        d.path().join("services.toml"),
        "linear = \"https://mcp.linear.example/mcp\"\n",
    )
    .unwrap();
    start(d.path());
    // The policy routes Linear for this repo, but no token is held yet.
    let r = refused(d.path(), PERSONAL);
    let said = shown(&r);
    assert!(
        said.contains("sy-access token set linear-personal"),
        "{said}"
    );
    // In an employer repo Linear has no route: the policy's own refusal.
    let r = refused(d.path(), EMPLOYER);
    assert!(!r.reason.is_empty() && r.reason != "refused", "{r:?}");
    shown(&r);
}

#[test]
fn the_line_reads_as_one_sentence_pair_whatever_the_fix_ends_with() {
    let r = |reason: &str, fix: &str| Refusal {
        reason: reason.into(),
        fix: fix.into(),
    };
    assert_eq!(
        r("no route.", "add one.").line("jira"),
        "sy mcp jira: refused. Fix: add one. Reason: no route."
    );
    assert_eq!(
        r("no route", "").line("jira"),
        "sy mcp jira: refused. Reason: no route."
    );
}

#[test]
fn each_fix_names_sy_access_by_the_path_given() {
    let access = "/opt/tools/bin/sy-access";
    assert_eq!(
        client::fix_with(
            "/x/target/debug/sy has changed since it was registered",
            access
        ),
        "in a plain terminal, run `/opt/tools/bin/sy-access register helper /x/target/debug/sy` (a rebuild changes its SHA-256, so the program is registered again by hand)"
    );
    // A path with a space is quoted, so the command still pastes as one.
    assert!(
        client::fix_with("/x/my builds/sy isn't a registered helper", access)
            .contains("register helper '/x/my builds/sy'`")
    );
    assert!(
        client::fix_with(client::NOT_RUNNING, access).contains("`/opt/tools/bin/sy-access serve`")
    );
    assert!(
        client::fix_with("only your own user may connect", access)
            .contains("`/opt/tools/bin/sy-access audit --last 5`")
    );
    // No `sy-access` beside the test program, so the bare name stands.
    assert_eq!(client::access_program(), "sy-access");
}

#[test]
fn sy_access_is_found_beside_a_build_and_beside_an_installed_app() {
    let d = tempfile::tempdir().unwrap();
    let touch = |p: &Path| {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "").unwrap();
    };
    // A build: the two programs side by side.
    let build = d.path().join("target/debug");
    touch(&build.join("sy"));
    assert_eq!(client::access_near(&build.join("sy")), None);
    touch(&build.join("sy-access"));
    assert_eq!(
        client::access_near(&build.join("sy")),
        Some(build.join("sy-access"))
    );
    // An install: `sy` beside the service inside the app, the access process in its own bundle
    // beside the app.
    let apps = d.path().join("Applications");
    let sy = apps.join("Demo.app/Contents/Library/LoginItems/Demo Service.app/Contents/MacOS/sy");
    touch(&sy);
    assert_eq!(client::access_near(&sy), None);
    let access = apps.join("Demo Access.app/Contents/MacOS/sy-access");
    touch(&access);
    assert_eq!(client::access_near(&sy), Some(access.clone()));
    // Its path has a space, so the command quotes it and still pastes as one.
    let fix = client::fix_with(
        &format!("{} has changed since it was registered", sy.display()),
        &format!("'{}'", access.display()),
    );
    assert!(
        fix.contains(&format!(
            "`'{}' register helper '{}'`",
            access.display(),
            sy.display()
        )),
        "{fix}"
    );
}

#[test]
fn while_waiting_only_requests_are_answered() {
    let d = tempfile::tempdir().unwrap();
    let cache = ToolCache::new(d.path(), "linear").unwrap();
    cache.save(&[json!({"name": "list_issues"})]);
    let r = Refusal::of(client::NOT_RUNNING.to_owned());
    let app = relay_with(move || Err(r.clone()), Some(cache));
    let to = app.to.as_ref().unwrap();
    // Noise, a notification and an answer get nothing back.
    for l in [
        "not json",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":4,"result":{}}"#,
        r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
    ] {
        to.send(l.to_owned()).unwrap();
    }
    app.send(json!({"jsonrpc":"2.0","id":"init-1","method":"initialize","params":{}}));
    let (a, before) = app.answer(json!("init-1"));
    assert!(before.is_empty(), "{before:?}");
    assert_eq!(a["result"]["serverInfo"]["name"], "sy-linear", "{a}");
    app.send(json!({"jsonrpc":"2.0","id":5,"method":"ping"}));
    assert_eq!(app.answer(json!(5)).0["result"], json!({}));
    // The tools the service last listed are offered, so an app that never asks again has them.
    app.send(json!({"jsonrpc":"2.0","id":6,"method":"tools/list"}));
    assert_eq!(
        app.answer(json!(6)).0["result"]["tools"],
        json!([{"name": "list_issues"}])
    );
    // Anything else is a JSON-RPC error carrying the same line.
    app.send(json!({"jsonrpc":"2.0","id":7,"method":"resources/list"}));
    let e = app.answer(json!(7)).0;
    assert_eq!(e["error"]["code"], REFUSED, "{e}");
    assert!(
        e["error"]["message"]
            .as_str()
            .unwrap()
            .ends_with(WAITING_TAIL)
    );
    assert!(!app.close());
}

/// A stand-in access process end: what the relay sends it, and a way to answer.
struct Far {
    lines: BufReader<std::os::unix::net::UnixStream>,
    write: std::os::unix::net::UnixStream,
}

impl Far {
    fn pair() -> (Upstream, Self) {
        let (near, far) = std::os::unix::net::UnixStream::pair().unwrap();
        (
            Upstream {
                lines: Box::new(BufReader::new(near.try_clone().unwrap())),
                write: Box::new(near),
            },
            Self {
                lines: BufReader::new(far.try_clone().unwrap()),
                write: far,
            },
        )
    }
    fn read(&mut self) -> Value {
        let mut l = String::new();
        self.lines.read_line(&mut l).unwrap();
        serde_json::from_str(&l).unwrap()
    }
    fn reply(&mut self, id: &Value, result: Value) {
        writeln!(
            self.write,
            "{}",
            json!({"jsonrpc":"2.0","id":id,"result":result})
        )
        .unwrap();
    }
}

#[test]
fn a_relay_that_started_refused_connects_without_a_restart_and_says_so() {
    let d = tempfile::tempdir().unwrap();
    let cache = ToolCache::new(d.path(), "linear").unwrap();
    // Refused twice, then open: as after a rebuild is carried forward, or a sign-in.
    let (up, mut far) = Far::pair();
    let mut tries = vec![
        Ok(up),
        Err(Refusal::of("x".into())),
        Err(Refusal::of("x".into())),
    ];
    let app = relay_with(move || tries.pop().unwrap(), Some(cache.clone()));
    app.send(initialize(1));
    let (a, _) = app.answer(json!(1));
    assert!(a["result"]["instructions"].as_str().is_some(), "{a}");
    app.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    // The relay replays the app's own `initialize` upstream under its own id, then finishes the
    // handshake, then tells the app the tools changed.
    let init = far.read();
    assert_eq!(init["method"], "initialize");
    assert_eq!(init["params"]["clientInfo"]["name"], "an agent app");
    assert_ne!(init["id"], json!(1), "never the app's id");
    far.reply(&init["id"], json!({"capabilities": {}}));
    assert_eq!(far.read()["method"], "notifications/initialized");
    let changed = app.next();
    assert_eq!(
        changed["method"], "notifications/tools/list_changed",
        "{changed}"
    );
    // From here it only relays, and a fresh list refreshes the cache.
    app.send(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
    let l = far.read();
    assert_eq!(
        (l["method"].as_str(), l["id"].clone()),
        (Some("tools/list"), json!(2))
    );
    far.reply(&json!(2), json!({"tools": [{"name": "create_issue"}]}));
    let (list, _) = app.answer(json!(2));
    assert_eq!(list["result"]["tools"][0]["name"], "create_issue");
    assert_eq!(cache.load(), vec![json!({"name": "create_issue"})]);
    assert!(app.close(), "it opened");
}

#[test]
fn a_dropped_access_process_is_reconnected_and_open_calls_are_answered() {
    let (up1, mut far1) = Far::pair();
    let (up2, mut far2) = Far::pair();
    let mut tries = vec![Ok(up2), Ok(up1)];
    let app = relay_with(move || tries.pop().unwrap(), None);
    app.send(initialize(1));
    let i = far1.read();
    assert_eq!(
        i["id"],
        json!(1),
        "a first connection passes the app's own lines"
    );
    far1.reply(&json!(1), json!({"capabilities": {"tools": {}}}));
    app.answer(json!(1));
    app.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    far1.read();
    app.send(call(2, "list_issues"));
    far1.read();
    // The access process restarts with the call still open: the app gets an answer, not silence.
    drop(far1);
    let (c, _) = app.answer(json!(2));
    assert_eq!(c["result"]["isError"], true, "{c}");
    assert!(
        c["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .ends_with(WAITING_TAIL)
    );
    // It connects again on its own, replaying the session, and calls go through.
    let init = far2.read();
    assert_eq!(init["method"], "initialize");
    far2.reply(&init["id"], json!({}));
    assert_eq!(far2.read()["method"], "notifications/initialized");
    assert_eq!(app.next()["method"], "notifications/tools/list_changed");
    app.send(call(3, "list_issues"));
    assert_eq!(far2.read()["id"], json!(3));
    far2.reply(&json!(3), json!({"content": []}));
    assert_eq!(app.answer(json!(3)).0["result"], json!({"content": []}));
    assert!(app.close());
}

/// The regression the 2026-12-14 break asked for (D272), end to end through a real access
/// process: a `sy` swapped in by anything but a carried-forward update stays refused however often
/// the relay asks, and the same relay connects on its own once the update's hash is recorded.
#[test]
fn an_update_that_changes_sy_keeps_the_gateway_and_any_other_swap_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let (url, seen) = crate::gateway_tests::stand_in();
    std::fs::write(
        d.path().join("services.toml"),
        format!("linear = \"{url}\"\n"),
    )
    .unwrap();
    std::fs::write(policy_path(d.path()), POLICY).unwrap();
    // Registered once by hand; then this program changed without the update recording it.
    let me = this_test_program();
    Registry::register(d.path(), &me, Role::Helper).unwrap();
    let mut reg = Registry::load(d.path()).unwrap();
    reg.helpers[0].sha256 = "0".repeat(64);
    std::fs::write(helpers_path(d.path()), serde_json::to_string(&reg).unwrap()).unwrap();
    let tokens: crate::daemon::Tokens = Default::default();
    tokens
        .keep(
            "linear-personal",
            None,
            crate::daemon::Held {
                token: crate::signin::Secret::new(b"lin_HELD".to_vec()),
                expires_at: None,
                renewal: None,
            },
        )
        .unwrap();
    transport::start(Ctx {
        data: d.path().to_path_buf(),
        device: Some("personal-mbp".into()),
        hostname: String::new(),
        gh: "gh".into(),
        tokens,
        approvals: Default::default(),
        prompt: crate::daemon::no_prompt,
    })
    .unwrap();
    let data = d.path().to_path_buf();
    let app = relay_with(
        move || {
            open(
                &data,
                "linear",
                &[PERSONAL.to_owned()],
                &data,
                "claude-code",
            )
            .map(Into::into)
        },
        None,
    );
    app.send(initialize(1));
    let (a, _) = app.answer(json!(1));
    let said = a["result"]["instructions"].as_str().unwrap().to_owned();
    assert!(
        said.contains("has changed since it was registered"),
        "{said}"
    );
    // Several tries later it is still refused, and nothing reached the service.
    std::thread::sleep(Duration::from_millis(400));
    app.send(call(2, "list_issues"));
    let (c, _) = app.answer(json!(2));
    assert_eq!(
        c["result"]["isError"], true,
        "a swapped sy gets no access: {c}"
    );
    assert!(seen.lock().unwrap().is_empty(), "nothing went upstream");
    let log = std::fs::read_to_string(crate::audit::log_path(d.path())).unwrap();
    assert!(
        log.matches("has changed since it was registered").count() >= 2,
        "{log}"
    );
    // The update is carried forward (what the rebuild's recipe step records): the same relay
    // connects, with no restart of the app.
    let mut reg = Registry::load(d.path()).unwrap();
    reg.helpers[0].next_sha256 = Some(crate::daemon::sha256_file(&me).unwrap());
    std::fs::write(helpers_path(d.path()), serde_json::to_string(&reg).unwrap()).unwrap();
    let changed = loop {
        let m = app.next();
        if m["method"] == "notifications/tools/list_changed" {
            break m;
        }
    };
    assert_eq!(changed["jsonrpc"], "2.0");
    app.send(call(3, "list_issues"));
    let (c, _) = app.answer(json!(3));
    assert_eq!(c["result"]["content"][0]["text"], "done", "{c}");
    assert!(
        seen.lock()
            .unwrap()
            .iter()
            .all(|(auth, _)| auth == "Bearer lin_HELD")
    );
    assert!(app.close());
}
