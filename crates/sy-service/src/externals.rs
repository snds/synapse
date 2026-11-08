//! Externals in the app (Stage 4, item 16; D108, D206): other people's MCP servers, CLIs and skill
//! packs, managed by the workspace's own `09-tools/externals.py --json`, never reimplemented here.
//!
//! - **Only a tool a person trusted runs.** The manager runs only while a person trusts the
//!   workspace's `externals` tool at its current hash (`sy harness trust-tool <ws> externals`, or
//!   Harnesses); an edited tool waits for the person again.
//! - **Arguments are checked here,** never passed through a shell: ids, npm names, https git URLs,
//!   versions and reasons each match a pattern, and none can start like an option.
//! - **A reviewed plan, applied as seen.** `plan` is the dry run: the tool's plan, the exact pin it
//!   resolved, and its `plan_sha256`. `apply` reruns the same arguments with `--yes --expect-plan
//!   <that hash>`, so the tool refuses if anything changed since the person saw it.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The workspace tool's name and its script.
pub const TOOL: &str = "externals";
const SCRIPT: &str = "09-tools/externals.py";
/// A fetch or an npm install can be slow; nothing waits longer than this.
const LIMIT: Duration = Duration::from_secs(600);

fn is_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 41
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// `name`, `@scope/name`, either with `@version`.
fn is_npm(s: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.len() <= 214
            && p.bytes().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
            })
            && !p.starts_with(['.', '_', '-'])
    };
    let (name, ver) = match s.strip_prefix('@') {
        Some(rest) => {
            let (scoped, ver) = match rest.split_once('@') {
                Some((a, v)) => (a, Some(v)),
                None => (rest, None),
            };
            let Some((scope, n)) = scoped.split_once('/') else {
                return false;
            };
            if !part(scope) || !part(n) {
                return false;
            }
            (scoped, ver)
        }
        None => match s.split_once('@') {
            Some((a, v)) => (a, Some(v)),
            None => (s, None),
        },
    };
    (s.starts_with('@') || part(name)) && ver.is_none_or(is_ref)
}

/// An https git URL with no spaces, quotes or credentials in it.
fn is_git(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    !host.is_empty()
        && !host.contains('@')
        && s.len() <= 300
        && s.bytes().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, b'/' | b':' | b'.' | b'_' | b'-' | b'~')
        })
}

/// A version, tag, branch or commit.
fn is_ref(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && !s.starts_with('-')
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'/' | b'+'))
}

/// A reason or purpose: one line of ordinary text that can't be read as an option.
fn is_text(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty() && t.len() <= 500 && !t.starts_with('-') && !t.chars().any(char::is_control)
}

fn get<'a>(p: &'a Value, k: &str) -> Option<&'a str> {
    p.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// The manager's arguments for one change, checked. Err says which value is wrong.
pub fn args(params: &Value) -> Result<Vec<String>, String> {
    let action = get(params, "action").ok_or("say what to do: action")?;
    let id = get(params, "id").ok_or("say which external: id")?;
    if !is_id(id) {
        return Err(format!(
            "{id}: an external's id is lowercase letters, digits and dashes, up to 41"
        ));
    }
    let mut a: Vec<String> = vec![action.to_owned(), id.to_owned()];
    match action {
        "add" => {
            match (get(params, "npm"), get(params, "git")) {
                (Some(n), None) if is_npm(n) => a.extend(["--npm".into(), n.into()]),
                (None, Some(g)) if is_git(g) => {
                    a.extend(["--git".into(), g.into()]);
                    if let Some(r) = get(params, "ref") {
                        if !is_ref(r) {
                            return Err(format!("{r}: not a tag, branch or commit"));
                        }
                        a.extend(["--ref".into(), r.into()]);
                    }
                }
                (Some(n), None) => return Err(format!("{n}: not an npm package name")),
                (None, Some(g)) => {
                    return Err(format!("{g}: give an https git URL, with no credentials"));
                }
                _ => return Err("give an npm name or a git URL, one of them".into()),
            }
            if let Some(p) = get(params, "purpose") {
                if !is_text(p) {
                    return Err("the purpose is one line of text".into());
                }
                a.extend(["--purpose".into(), p.into()]);
            }
        }
        "update" => {
            if let Some(v) = get(params, "to") {
                if !is_ref(v) {
                    return Err(format!("{v}: not a version, tag or commit"));
                }
                a.extend(["--to".into(), v.into()]);
            }
        }
        "rollback" | "install" => {}
        "remove" => {
            let r = get(params, "reason").ok_or("say why it's removed: reason")?;
            if !is_text(r) {
                return Err("the reason is one line of text".into());
            }
            a.extend(["--reason".into(), r.into()]);
        }
        other => return Err(format!("{other}: add, update, rollback, remove or install")),
    }
    Ok(a)
}

/// Whether a person trusts the workspace's externals tool at its current hash, and that hash.
pub fn trusted(
    ws: &sy_harness::Workspace,
    root: &Path,
    runs: &sy_harness::gate::Runs,
) -> (bool, Option<String>) {
    let Some(t) = ws.tools().iter().find(|t| t.manifest.name == TOOL) else {
        return (false, None);
    };
    let hash = sy_harness::gate::tool_hash(root, t);
    let ok = sy_harness::gate::Approvals::load(&runs.dir).trusts(TOOL, &hash);
    (ok, Some(hash))
}

/// What the manager is given of this process's environment: enough to find python, git and npm.
const KEEP: [&str; 10] = [
    "PATH",
    "HOME",
    "USER",
    "LANG",
    "TMPDIR",
    "WS_EXTERNALS_HOME",
    "SystemRoot",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
];

/// Runs the manager with `args` and `--json`, and answers its one JSON object. Its exit code is in
/// `exit`; a refusal (4) or nothing to do (3) is still an answer, with the tool's own `error`.
pub fn run(root: &Path, args: &[String]) -> Result<Value, String> {
    let script: PathBuf = root.join(SCRIPT);
    if !script.is_file() {
        return Err(format!("this workspace has no {SCRIPT}"));
    }
    let python = if cfg!(windows) { "python" } else { "python3" };
    let mut c = Command::new(python);
    c.arg(&script)
        .args(args)
        .arg("--json")
        .current_dir(root)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for k in KEEP {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    let mut child = c
        .spawn()
        .map_err(|e| format!("can't start {python}: {e}"))?;
    let out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut o) = out {
            let _ = std::io::Read::read_to_string(&mut o, &mut s);
        }
        s
    });
    let err = child.stderr.take();
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut o) = err {
            let _ = std::io::Read::read_to_string(&mut o, &mut s);
        }
        s
    });
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if start.elapsed() > LIMIT {
            let _ = child.kill();
            return Err(format!(
                "{SCRIPT} took longer than {} minutes and was stopped",
                LIMIT.as_secs() / 60
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let text = reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    let mut v: Value = serde_json::from_str(text.trim()).map_err(|_| {
        let tail: String = stderr.lines().rev().take(3).collect::<Vec<_>>().join(" / ");
        format!(
            "{SCRIPT} didn't answer in JSON (exit {:?}): {tail}",
            status.code()
        )
    })?;
    if let Some(o) = v.as_object_mut() {
        o.insert("exit".into(), json!(status.code()));
    }
    Ok(v)
}

/// The dry run's arguments and the apply's: the same, plus `--yes --expect-plan <hash>`.
pub fn apply_args(params: &Value) -> Result<Vec<String>, String> {
    let mut a = args(params)?;
    let sha = get(params, "plan_sha256").ok_or("apply only a reviewed plan: plan_sha256")?;
    if sha.len() != 64 || !sha.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("plan_sha256 is the review's 64-character hash".into());
    }
    a.extend([
        "--yes".into(),
        "--expect-plan".into(),
        sha.to_ascii_lowercase(),
    ]);
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_checked_before_anything_runs() {
        let ok = |p: Value| args(&p).unwrap();
        assert_eq!(
            ok(
                json!({"action": "add", "id": "rea", "npm": "@acme/rea-mcp@1.2.3", "purpose": "Reverse engineering"})
            ),
            [
                "add",
                "rea",
                "--npm",
                "@acme/rea-mcp@1.2.3",
                "--purpose",
                "Reverse engineering"
            ]
        );
        assert_eq!(
            ok(
                json!({"action": "add", "id": "tool", "git": "https://github.com/o/r.git", "ref": "v1.0"})
            ),
            [
                "add",
                "tool",
                "--git",
                "https://github.com/o/r.git",
                "--ref",
                "v1.0"
            ]
        );
        assert_eq!(
            ok(json!({"action": "update", "id": "rea", "to": "1.3.0"})),
            ["update", "rea", "--to", "1.3.0"]
        );
        assert_eq!(
            ok(json!({"action": "rollback", "id": "rea"})),
            ["rollback", "rea"]
        );
        assert_eq!(
            ok(json!({"action": "remove", "id": "rea", "reason": "replaced by the gateway"})),
            ["remove", "rea", "--reason", "replaced by the gateway"]
        );
        let bad = |p: Value| args(&p).unwrap_err();
        assert!(bad(json!({"action": "add", "id": "Rea", "npm": "x"})).contains("lowercase"));
        assert!(bad(json!({"action": "add", "id": "x", "npm": "x; rm -rf /"})).contains("npm"));
        assert!(bad(json!({"action": "add", "id": "x", "npm": "--registry=evil"})).contains("npm"));
        assert!(
            bad(json!({"action": "add", "id": "x", "git": "http://example.com/r"}))
                .contains("https")
        );
        assert!(
            bad(json!({"action": "add", "id": "x", "git": "https://me:pw@example.com/r"}))
                .contains("https")
        );
        assert!(bad(json!({"action": "add", "id": "x", "git": "https://e.com/r", "ref": "--upload-pack=x"})).contains("tag"));
        assert!(
            bad(json!({"action": "add", "id": "x", "npm": "a", "git": "https://e.com/r"}))
                .contains("one of them")
        );
        assert!(bad(json!({"action": "remove", "id": "x"})).contains("reason"));
        assert!(
            bad(json!({"action": "remove", "id": "x", "reason": "--force"})).contains("one line")
        );
        assert!(bad(json!({"action": "exec", "id": "x"})).contains("add, update"));
    }

    #[test]
    fn an_apply_carries_the_reviewed_plans_hash() {
        let h = "a".repeat(64);
        assert_eq!(
            apply_args(&json!({"action": "rollback", "id": "rea", "plan_sha256": h})).unwrap(),
            ["rollback", "rea", "--yes", "--expect-plan", &h]
        );
        assert!(apply_args(&json!({"action": "rollback", "id": "rea"})).is_err());
        assert!(
            apply_args(&json!({"action": "rollback", "id": "rea", "plan_sha256": "abc"})).is_err()
        );
    }

    #[test]
    fn the_manager_answers_in_json_and_a_missing_one_is_said() {
        let d = tempfile::tempdir().unwrap();
        assert!(
            run(d.path(), &[])
                .unwrap_err()
                .contains("no 09-tools/externals.py")
        );
        std::fs::create_dir_all(d.path().join("09-tools")).unwrap();
        // A stand-in manager: it echoes its arguments, and exits 4 like a refusal.
        std::fs::write(
            d.path().join(SCRIPT),
            "import json, os, sys\nprint(json.dumps({'ok': False, 'args': sys.argv[1:], 'other': os.environ.get('CARGO_MANIFEST_DIR')}))\nsys.exit(4)\n",
        )
        .unwrap();
        // cargo sets this for the test process; the manager mustn't see it.
        assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
        let v = run(d.path(), &["status".into()]).unwrap();
        assert_eq!(v["args"], json!(["status", "--json"]));
        assert_eq!(v["exit"], 4);
        assert_eq!(
            v["other"],
            Value::Null,
            "only the kept environment reaches it"
        );
    }
}
