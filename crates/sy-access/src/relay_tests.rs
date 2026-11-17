//! The relay's refusals (item 12): every way `sy mcp <service>` can be turned away reaches the
//! agent app as the answer to its `initialize` request, with the reason and a fix to paste.
use crate::client;
use crate::daemon::{Ctx, Registry, Role, helpers_path, policy_path, socket_path, transport};
use crate::relay::{REFUSED, Refusal, answer, open, reply};
use serde_json::{Value, json};
use std::path::Path;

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
    match open(data, "linear", &[remote.to_owned()], "claude-code") {
        Err(r) => r,
        Ok(_) => panic!("the relay opened"),
    }
}

/// What an agent app gets back: it sends `initialize`, then would send more if it were answered.
fn initialize_answer(r: &Refusal) -> Value {
    let app = [
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "an agent app", "version": "1"}}}),
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
    ]
    .map(|m| m.to_string());
    let mut out = vec![];
    assert!(answer(app.into_iter(), &mut out, "linear", r));
    let text = String::from_utf8(out).unwrap();
    // One line, for `initialize` only: the relay is gone before anything else is read.
    assert_eq!(text.lines().count(), 1, "{text}");
    serde_json::from_str(&text).unwrap()
}

/// The answer is a JSON-RPC error for the app's own request, carrying the fix and the reason as
/// the one sentence the app shows.
fn shown(r: &Refusal) -> String {
    let a = initialize_answer(r);
    assert_eq!(a["jsonrpc"], "2.0", "{a}");
    assert_eq!(a["id"], 0, "{a}");
    assert!(a.get("result").is_none(), "{a}");
    assert_eq!(a["error"]["code"], REFUSED, "{a}");
    assert!(a["error"].get("data").is_none(), "{a}");
    let said = a["error"]["message"].as_str().unwrap().to_owned();
    assert_eq!(said, r.line("linear"));
    assert!(said.starts_with("sy mcp linear: refused. Fix: "), "{said}");
    assert!(!r.fix.is_empty(), "{r:?}");
    // The fix comes before the reason: an app may show only the start of the sentence.
    let (fix, reason) = (said.find(&r.fix).unwrap(), said.find(". Reason: ").unwrap());
    assert!(fix < reason, "{said}");
    assert!(
        said.ends_with(&format!(". Reason: {}.", r.reason)),
        "{said}"
    );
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
fn only_requests_are_answered_and_initialize_ends_it() {
    let r = Refusal::of(client::NOT_RUNNING.to_owned());
    let run = |lines: &[&str]| {
        let mut out = vec![];
        let done = answer(
            lines.iter().map(|l| (*l).to_owned()),
            &mut out,
            "linear",
            &r,
        );
        let answers: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        (done, answers)
    };
    // The app closed its side before asking anything: nothing to answer.
    assert_eq!(run(&[]), (false, vec![]));
    // Noise, a notification and an answer get nothing; a request before `initialize` gets the
    // refusal too; a string id comes back as it was sent.
    let (done, answers) = run(&[
        "not json",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":4,"result":{}}"#,
        r#"{"jsonrpc":"2.0","id":null,"method":"initialize"}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#,
        r#"{"jsonrpc":"2.0","id":"init-1","method":"initialize","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/list"}"#,
    ]);
    assert!(done);
    assert_eq!(
        answers,
        vec![
            reply(&json!(5), "linear", &r),
            reply(&json!("init-1"), "linear", &r)
        ]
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
