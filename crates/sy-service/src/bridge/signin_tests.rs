//! The sign-in path's tests (D274, L6.13). Each agent app is a fake program: its sign-in command
//! prints what the real one prints and leaves a mark, its status command reads the mark, and its
//! headless run prints the app's fixture output (T16). No real vendor CLI or sign-in is used.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::*;
use crate::bridge::{Bridge, Kind, Pointer};

/// A token the fake sign-in prints and leaves in its folder: it must never reach the bridge's
/// files or a flow's view.
const TOKEN: &str = "sk-ant-oat01-SIGNIN-CANARY-7f3a9c2e1d";

struct World {
    _tmp: tempfile::TempDir,
    bin: PathBuf,
    home: PathBuf,
    bridge: Bridge,
}

fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let [data, bin, home] = ["data", "bin", "home"].map(|d| root.join(d));
    for d in [&data, &bin, &home] {
        std::fs::create_dir_all(d).unwrap();
    }
    let env: Vec<(String, String)> = vec![
        ("PATH".into(), "/usr/bin:/bin".into()),
        ("HOME".into(), home.display().to_string()),
        ("ANTHROPIC_API_KEY".into(), "PARENT-CANARY-a1".into()),
    ];
    let mut bridge = Bridge::new(
        data.join("bridge"),
        PathBuf::from("/opt/sy/sy-service"),
        env,
    );
    bridge.packer = Box::new(Pointer);
    World {
        _tmp: tmp,
        bin,
        home,
        bridge,
    }
}

fn script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/bridge")
        .join(name)
}

/// How a fake app behaves.
struct Fake<'a> {
    /// The words that start its sign-in (`auth login`).
    login: &'a str,
    /// What its sign-in prints.
    login_says: &'a str,
    /// Whether its sign-in finishes (leaves the mark) or fails.
    login_ok: bool,
    /// The words of its status command (`auth status`); none for an app read by a file.
    status: Option<&'a str>,
    /// What its status command prints when signed in.
    status_says: &'a str,
    /// The file its sign-in leaves, under its folder.
    mark: &'a str,
    /// The variable that moves its folder, and its usual folder under home.
    folder_var: Option<&'a str>,
    home_folder: &'a str,
    /// The fixture its headless run prints.
    run_output: &'a str,
}

/// Text inside a shell script's single quotes.
fn q(s: &str) -> String {
    s.replace('\'', "'\\''")
}

/// Writes the fake app as `bin/<name>`.
fn fake_app(w: &World, name: &str, f: &Fake) -> PathBuf {
    let folder = match f.folder_var {
        Some(v) => format!("${{{v}:-{}/{}}}", w.home.display(), f.home_folder),
        None => format!("{}/{}", w.home.display(), f.home_folder),
    };
    let login_end = if f.login_ok {
        format!(
            "mkdir -p \"$D\"; printf '%s' '{TOKEN}' > \"$D/{}\"; exit 0",
            f.mark
        )
    } else {
        "echo 'Error: the browser was closed before the sign-in finished' >&2; exit 1".to_owned()
    };
    let status = match f.status {
        Some(s) => format!(
            "if [ \"$*\" = '{s}' ]; then if [ -f \"$D/{m}\" ]; then printf '%s\\n' '{says}'; exit 0; else echo 'Not logged in'; exit 1; fi; fi\n",
            m = f.mark,
            says = q(f.status_says)
        ),
        None => String::new(),
    };
    let p = w.bin.join(name);
    script(
        &p,
        &format!(
            "D=\"{folder}\"\nif [ \"$*\" = '{login}' ]; then printf '%s\\n' '{says}'; sleep 0.3; {login_end}; fi\n{status}cat > /dev/null\ncat '{out}'\n",
            login = f.login,
            says = q(f.login_says),
            out = fixture(f.run_output).display()
        ),
    );
    p
}

fn claude_fake() -> Fake<'static> {
    Fake {
        login: "auth login",
        login_says: "Opening browser to sign in… If the browser didn't open, visit: https://claude.ai/oauth/authorize?code=true&client_id=abc&state=xyz",
        login_ok: true,
        status: Some("auth status"),
        status_says: r#"{"loggedIn": true, "authMethod": "claude.ai", "email": "sean@example.com", "subscriptionType": "max"}"#,
        mark: ".credentials.json",
        folder_var: Some("CLAUDE_CONFIG_DIR"),
        home_folder: ".claude",
        run_output: "claude-code.jsonl",
    }
}

/// Asks how the flow stands until it leaves `while_in`, or 20 seconds pass.
fn until_past(b: &Bridge, id: &str, while_in: &[&str]) -> FlowView {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let v = b.signin_state(id).unwrap();
        let name = serde_json::to_value(&v.step).unwrap()["step"]
            .as_str()
            .unwrap()
            .to_owned();
        if !while_in.contains(&name.as_str()) {
            return v;
        }
        assert!(Instant::now() < end, "stuck at {v:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Nothing the bridge keeps holds the sign-in's token.
fn no_token_kept(w: &World) {
    for entry in walk(&w.bridge.dir) {
        let text = std::fs::read(&entry).unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&text).contains(TOKEN),
            "{} holds the token",
            entry.display()
        );
    }
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

// ---- Reading what the apps print ----

#[test]
fn a_link_is_found_and_a_local_callback_is_not() {
    assert_eq!(
        link_in(
            "If your browser did not open, navigate to this URL: https://auth.openai.com/oauth/authorize?a=1&b=2."
        ),
        Some("https://auth.openai.com/oauth/authorize?a=1&b=2".into())
    );
    assert_eq!(
        link_in("Starting local login server on https://localhost:1455"),
        None
    );
    assert_eq!(link_in("no link here"), None);
}

#[test]
fn a_device_code_is_found() {
    assert_eq!(
        code_in("! First copy your one-time code: 5D2E-9A1C"),
        Some("5D2E-9A1C".into())
    );
    assert_eq!(
        code_in("Enter WDJB-MJHT at https://github.com/login/device"),
        Some("WDJB-MJHT".into())
    );
    assert_eq!(
        code_in("version 2026-1120 and 1234-5678"),
        None,
        "digits alone aren't a code"
    );
    assert_eq!(
        code_in("To authenticate, visit https://github.com/login/device and enter code 1234-5678"),
        Some("1234-5678".into()),
        "unless the line says it is one"
    );
}

#[test]
fn status_says_who_and_never_a_key() {
    assert_eq!(
        read_status(
            Some(0),
            r#"{"loggedIn": true, "email": "a@b.co", "subscriptionType": "max"}"#
        ),
        (true, Some("a@b.co · max plan".into()))
    );
    assert_eq!(
        read_status(Some(0), r#"{"loggedIn": false}"#),
        (false, None)
    );
    assert_eq!(read_status(Some(1), "Logged in as a@b.co"), (false, None));
    assert_eq!(read_status(Some(0), "Not logged in"), (false, None));
    assert_eq!(
        read_status(Some(0), "Logged in using ChatGPT"),
        (true, Some("Your ChatGPT plan".into()))
    );
    assert_eq!(
        read_status(Some(0), "Logged in using an API key - sk-proj-***ABCD"),
        (true, Some("An API key".into()))
    );
    assert_eq!(
        read_status(
            Some(0),
            "✓ Logged in to github.com account sean (keyring)\nuser: sean@example.com"
        ),
        (true, Some("sean@example.com".into()))
    );
    // A status that prints a key as the "user" never passes it on.
    assert_eq!(
        read_status(
            Some(0),
            &format!(r#"{{"loggedIn": true, "user": "{TOKEN}"}}"#)
        ),
        (true, None)
    );
}

#[test]
fn every_sign_in_app_has_its_facts() {
    for k in APPS {
        let f = facts(k).unwrap();
        assert_eq!(f.kind, k);
        assert!(f.kind.program().is_some() && k.has_program(), "{k:?}");
        for s in [
            f.account,
            f.signs_in_at,
            f.answers_go_to,
            f.writes_with,
            f.install,
            f.download,
        ] {
            assert!(!s.is_empty(), "{k:?}");
        }
        assert_eq!(
            f.method == Method::DeviceCode,
            f.code_page.is_some(),
            "{k:?}"
        );
    }
    assert_eq!(
        facts(Kind::ClaudeCode).unwrap().shown(),
        "claude auth login"
    );
    assert_eq!(facts(Kind::Codex).unwrap().shown(), "codex login");
    assert_eq!(facts(Kind::CursorCli).unwrap().shown(), "agent login");
    assert_eq!(
        facts(Kind::CopilotCli).unwrap().shown(),
        "copilot login --device-code"
    );
    for k in [Kind::AgentSdk, Kind::Ollama, Kind::McpClient] {
        assert!(facts(k).is_none());
    }
}

// ---- The four steps ----

#[test]
fn claude_code_signs_in_checks_and_connects() {
    let w = world();
    let program = fake_app(&w, "claude", &claude_fake());
    let b = &w.bridge;
    let p = program.display().to_string();
    let v = b
        .signin_begin(Kind::ClaudeCode, None, None, Some(&p))
        .unwrap();
    assert_eq!(v.account, "claude-code@personal");
    assert_eq!(v.step, Step::Ready, "step 1 runs nothing");
    assert_eq!(v.facts.command, "claude auth login");
    assert_eq!(v.facts.answers_go_to, "Anthropic");
    assert!(b.accounts().unwrap().is_empty());

    let v = b.signin_open(&v.id).unwrap();
    assert!(matches!(v.step, Step::Browser { .. }), "{v:?}");
    let v = until_past(b, &v.id, &["browser"]);
    // The link was shown while it waited, then the check ran.
    assert!(
        matches!(v.step, Step::Checking { .. } | Step::Connected { .. }),
        "{v:?}"
    );
    let v = until_past(b, &v.id, &["checking"]);
    assert_eq!(
        v.step,
        Step::Connected {
            signed_in_as: Some("sean@example.com · max plan".into())
        }
    );
    let saved = b.accounts().unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].id, "claude-code@personal");
    assert_eq!(
        saved[0].signed_in_as.as_deref(),
        Some("sean@example.com · max plan")
    );
    assert_eq!(saved[0].program.as_deref(), Some(p.as_str()));
    no_token_kept(&w);
}

#[test]
fn the_link_shows_while_the_browser_is_open() {
    let w = world();
    let mut f = claude_fake();
    f.login = "auth login";
    // A sign-in that waits: it prints the link, then takes its time.
    let program = w.bin.join("claude");
    script(
        &program,
        &format!(
            "if [ \"$*\" = 'auth login' ]; then printf '%s\\n' '{}'; sleep 30; fi\nexit 1\n",
            q(f.login_says)
        ),
    );
    let b = &w.bridge;
    let v = b
        .signin_begin(
            Kind::ClaudeCode,
            None,
            None,
            Some(&program.display().to_string()),
        )
        .unwrap();
    let v = b.signin_open(&v.id).unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    let url = loop {
        if let Step::Browser { url: Some(u) } = b.signin_state(&v.id).unwrap().step {
            break u;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(
        url.starts_with("https://claude.ai/oauth/authorize?"),
        "{url}"
    );
    // Cancel stops the sign-in, and nothing is saved.
    assert!(b.signin_cancel(&v.id).unwrap());
    assert_eq!(b.signin_state(&v.id).unwrap().step, Step::Cancelled);
    assert!(b.accounts().unwrap().is_empty());
}

#[test]
fn an_app_that_is_not_installed_says_how_and_checks_again() {
    let w = world();
    let b = &w.bridge;
    let missing = w.bin.join("cursor-agent");
    let v = b
        .signin_begin(
            Kind::CursorCli,
            None,
            None,
            Some(&missing.display().to_string()),
        )
        .unwrap();
    assert_eq!(v.step, Step::NotInstalled);
    assert_eq!(
        v.facts.install,
        "curl https://cursor.com/install -fsS | bash"
    );
    // Check again, still not there.
    assert_eq!(b.signin_open(&v.id).unwrap().step, Step::NotInstalled);
    // Installed now: back to step 1.
    script(&missing, "exit 0\n");
    assert_eq!(b.signin_open(&v.id).unwrap().step, Step::Ready);
}

#[test]
fn a_sign_in_that_fails_saves_nothing_and_can_be_tried_again() {
    let w = world();
    let mut f = claude_fake();
    f.login_ok = false;
    let program = fake_app(&w, "claude", &f);
    let b = &w.bridge;
    let v = b
        .signin_begin(
            Kind::ClaudeCode,
            None,
            None,
            Some(&program.display().to_string()),
        )
        .unwrap();
    b.signin_open(&v.id).unwrap();
    let v = until_past(b, &v.id, &["browser"]);
    let Step::Failed { why } = &v.step else {
        panic!("{v:?}")
    };
    assert!(why.contains("claude auth login ended with code 1"), "{why}");
    assert!(why.contains("browser was closed"), "{why}");
    assert!(why.ends_with("Nothing was saved."), "{why}");
    assert!(b.accounts().unwrap().is_empty());
    // Try again runs the sign-in once more.
    let again = b.signin_open(&v.id).unwrap();
    assert!(matches!(again.step, Step::Browser { .. }), "{again:?}");
}

#[test]
fn a_connection_that_cannot_write_is_never_connected() {
    let w = world();
    let mut f = claude_fake();
    f.run_output = "claude-code-error.jsonl";
    let program = fake_app(&w, "claude", &f);
    let b = &w.bridge;
    let v = b
        .signin_begin(
            Kind::ClaudeCode,
            None,
            None,
            Some(&program.display().to_string()),
        )
        .unwrap();
    b.signin_open(&v.id).unwrap();
    let v = until_past(b, &v.id, &["browser", "checking"]);
    let Step::Failed { why } = &v.step else {
        panic!("{v:?}")
    };
    assert!(why.contains("the test suggestion failed"), "{why}");
    assert!(why.contains("Credit balance is too low"), "{why}");
    assert!(b.accounts().unwrap().is_empty(), "nothing saved");
}

#[test]
fn an_app_already_signed_in_goes_straight_to_the_check() {
    let w = world();
    let program = fake_app(
        &w,
        "codex",
        &Fake {
            login: "login",
            login_says: "",
            login_ok: true,
            status: Some("login status"),
            status_says: "Logged in using ChatGPT",
            mark: "auth.json",
            folder_var: Some("CODEX_HOME"),
            home_folder: ".codex",
            run_output: "codex.jsonl",
        },
    );
    let folder = w.home.join("work-codex");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("auth.json"), TOKEN).unwrap();
    let b = &w.bridge;
    let v = b
        .signin_begin(
            Kind::Codex,
            Some("work"),
            Some(&folder.display().to_string()),
            Some(&program.display().to_string()),
        )
        .unwrap();
    let v = b.signin_open(&v.id).unwrap();
    assert!(
        matches!(
            v.step,
            Step::Checking {
                signed_in: Mark::Passed,
                ..
            }
        ),
        "{v:?}"
    );
    let v = until_past(b, &v.id, &["checking"]);
    assert_eq!(
        v.step,
        Step::Connected {
            signed_in_as: Some("Your ChatGPT plan".into())
        }
    );
    let saved = &b.accounts().unwrap()[0];
    assert_eq!(saved.id, "codex@work");
    assert_eq!(
        saved.folder.as_deref(),
        Some(folder.display().to_string().as_str())
    );
    no_token_kept(&w);
}

#[test]
fn a_sign_in_that_would_share_another_accounts_folder_is_refused_before_it_starts() {
    let w = world();
    let program = fake_app(&w, "claude", &claude_fake());
    let b = &w.bridge;
    let p = program.display().to_string();
    let v = b
        .signin_begin(Kind::ClaudeCode, None, None, Some(&p))
        .unwrap();
    b.signin_open(&v.id).unwrap();
    until_past(b, &v.id, &["browser", "checking"]);
    // A second account on the same (usual) sign-in is one account under two names (LS9).
    let e = b
        .signin_begin(Kind::ClaudeCode, Some("again"), None, Some(&p))
        .unwrap_err();
    assert!(e.contains("would run on one account"), "{e}");
    // An app that doesn't sign in this way is refused.
    assert!(b.signin_begin(Kind::Ollama, None, None, None).is_err());
}

#[test]
fn no_sign_in_command_hears_a_key_from_the_service() {
    let w = world();
    let seen = w.home.join("seen-env");
    let program = w.bin.join("claude");
    script(&program, &format!("env > '{}'\nexit 1\n", seen.display()));
    let b = &w.bridge;
    let v = b
        .signin_begin(
            Kind::ClaudeCode,
            None,
            None,
            Some(&program.display().to_string()),
        )
        .unwrap();
    b.signin_open(&v.id).unwrap();
    until_past(b, &v.id, &["browser"]);
    let env = std::fs::read_to_string(&seen).unwrap();
    assert!(!env.contains("PARENT-CANARY"), "{env}");
    assert!(env.contains(&format!("HOME={}", w.home.display())));
}

// ---- The writer order (D274 §1) ----

fn acct(id: &str, kind: Kind) -> Account {
    Account {
        id: id.into(),
        kind,
        program: None,
        command: vec![],
        folder: None,
        identity: None,
        model: None,
        endpoint: None,
        signed_in_as: None,
    }
}

#[test]
fn writers_come_in_the_decided_order() {
    let mut ollama = acct("ollama@local", Kind::Ollama);
    ollama.model = Some("llama3.2".into());
    let all = [
        ollama,
        acct("mcp-client@any", Kind::McpClient),
        acct("copilot-cli@personal", Kind::CopilotCli),
        acct("codex@work", Kind::Codex),
        acct("claude-code@personal", Kind::ClaudeCode),
        acct("gemini-cli@personal", Kind::GeminiCli),
        acct("cursor-cli@personal", Kind::CursorCli),
    ];
    let w = writers(&all);
    let ids: Vec<&str> = w.iter().map(|w| w.account.as_str()).collect();
    assert_eq!(
        ids,
        [
            "claude-code@personal",
            "codex@work",
            "cursor-cli@personal",
            "gemini-cli@personal",
            "copilot-cli@personal",
            "ollama@local"
        ],
        "an MCP client never writes"
    );
    assert_eq!(w[0].writes_with, "Claude Haiku");
    assert_eq!(
        w[0].options(Duration::from_secs(60)).claude_model,
        Some("haiku")
    );
    assert_eq!(w[1].options(Duration::from_secs(60)).claude_model, None);
    assert_eq!(w[5].writes_with, "llama3.2");

    assert_eq!(choose(true, &w), Choice::Local, "the local model first");
    assert_eq!(choose(false, &w), Choice::Agent(w[0].clone()));
    assert_eq!(choose(false, &[]), Choice::Matching);
}

#[test]
fn the_writers_method_says_who_writes() {
    let w = world();
    let program = fake_app(&w, "claude", &claude_fake());
    let mut a = acct("claude-code@personal", Kind::ClaudeCode);
    a.program = Some(program.display().to_string());
    w.bridge.connect(a).unwrap();
    let ws = w.home.clone();
    let v = crate::bridge::api(&w.bridge, "bridge_writers", &serde_json::json!({}), &ws).unwrap();
    assert_eq!(v["choice"]["by"], "agent");
    assert_eq!(v["choice"]["account"], "claude-code@personal");
    let v = crate::bridge::api(
        &w.bridge,
        "bridge_writers",
        &serde_json::json!({"local_ready": true}),
        &ws,
    )
    .unwrap();
    assert_eq!(v["choice"]["by"], "local");
    let apps =
        crate::bridge::api(&w.bridge, "bridge_signin_apps", &serde_json::json!({}), &ws).unwrap();
    assert_eq!(apps.as_array().unwrap().len(), APPS.len());
    assert_eq!(apps[0]["facts"]["kind"], "claude-code");
    assert_eq!(apps[0]["accounts"][0]["id"], "claude-code@personal");
    assert!(
        apps[0]["signed_in"].is_null(),
        "nothing runs unless it's asked"
    );
}

#[test]
fn each_app_says_whether_it_is_signed_in_when_asked() {
    let w = world();
    let program = fake_app(&w, "claude", &claude_fake());
    let mut a = acct("claude-code@personal", Kind::ClaudeCode);
    a.program = Some(program.display().to_string());
    w.bridge.connect(a).unwrap();
    let ask = || {
        crate::bridge::api(
            &w.bridge,
            "bridge_signin_apps",
            &serde_json::json!({"status": true}),
            &w.home,
        )
        .unwrap()
    };
    assert_eq!(ask()[0]["signed_in"], false);
    let folder = w.home.join(".claude");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(".credentials.json"), "{}").unwrap();
    let v = ask();
    assert_eq!(v[0]["signed_in"], true);
    let copilot = v
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["facts"]["kind"] == "copilot-cli");
    assert!(
        copilot.unwrap()["signed_in"].is_null(),
        "it has no way to say"
    );
}

// ---- Copilot's one-time code, and Gemini's sign-in in a terminal ----

#[test]
fn copilot_shows_its_one_time_code_and_connects_when_the_sign_in_ends() {
    let w = world();
    let program = w.bin.join("copilot");
    script(
        &program,
        &format!(
            "if [ \"$*\" = 'login --device-code' ]; then echo 'To authenticate, visit https://github.com/login/device and enter code WDJB-MJHT'; echo 'Waiting for authorization...'; sleep 1; echo 'Signed in as sean@example.com'; exit 0; fi\ncat > /dev/null\ncat '{}'\n",
            fixture("copilot-cli.jsonl").display()
        ),
    );
    let b = &w.bridge;
    let v = b
        .signin_begin(
            Kind::CopilotCli,
            None,
            None,
            Some(&program.display().to_string()),
        )
        .unwrap();
    assert_eq!(v.facts.method, Method::DeviceCode);
    let v = b.signin_open(&v.id).unwrap();
    assert!(
        matches!(&v.step, Step::Code { url, .. } if url == "https://github.com/login/device"),
        "{v:?}"
    );
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Step::Code { code: Some(c), .. } = b.signin_state(&v.id).unwrap().step {
            assert_eq!(c, "WDJB-MJHT");
            break;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(50));
    }
    let v = until_past(b, &v.id, &["code", "checking"]);
    assert_eq!(
        v.step,
        Step::Connected {
            signed_in_as: Some("sean@example.com".into())
        }
    );
    assert_eq!(b.accounts().unwrap()[0].id, "copilot-cli@personal");
}

#[test]
fn gemini_waits_for_the_sign_in_made_in_a_terminal() {
    let w = world();
    let program = w.bin.join("gemini");
    script(
        &program,
        &format!(
            "cat > /dev/null\ncat '{}'\n",
            fixture("gemini-cli.jsonl").display()
        ),
    );
    let folder = w.home.join("gemini-personal");
    let b = &w.bridge;
    let v = b
        .signin_begin(
            Kind::GeminiCli,
            None,
            Some(&folder.display().to_string()),
            Some(&program.display().to_string()),
        )
        .unwrap();
    assert_eq!(v.facts.method, Method::Terminal);
    assert_eq!(v.facts.command, "gemini");
    let v = b.signin_open(&v.id).unwrap();
    assert_eq!(v.step, Step::Browser { url: None }, "nothing of ours runs");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        b.signin_state(&v.id).unwrap().step,
        Step::Browser { url: None }
    );
    // The person signs in in a terminal: the file appears under the account's own folder.
    std::fs::create_dir_all(folder.join(".gemini")).unwrap();
    std::fs::write(folder.join(".gemini/oauth_creds.json"), TOKEN).unwrap();
    let v = until_past(b, &v.id, &["browser", "checking"]);
    assert_eq!(v.step, Step::Connected { signed_in_as: None });
    no_token_kept(&w);
}
