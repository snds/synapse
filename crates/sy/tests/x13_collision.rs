//! Exit test X13 (Stage L item L5.6, D239, D266): two live sessions on different apps, about to edit
//! one skill. The lower-scored one is paused when its app is enforced (Claude Code: its PreToolUse
//! hook stops the write) or warned when it is advised (Codex: a warning at its next prompt, and the
//! git commit guard stops its commit).
//!
//! Everything goes through the real entry points: the apps' hooks (`sy sessions hook … --surface`),
//! the lease command, `sy setup git`, and a real `git commit` that runs the guard's hooks.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SKILL: &str = "03-skills/figma-use/SKILL.md";
/// i-lib has one open item waiting on it; i-pol has none. Both are in the current goal.
const LIST: &str = "# Checklist — X13\n\n## Goal: Ship <!-- sy:goal id=g-ship -->\n\n- [ ] Library <!-- sy:item id=i-lib -->\n- [ ] Interview <!-- sy:item id=i-int needs=i-lib -->\n- [ ] Polish <!-- sy:item id=i-pol -->\n";
/// Shell variables that mark an agent's shell; `sy setup … --apply` refuses to run under them.
const AGENT_SIGNS: [&str; 7] = [
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_PROJECT_DIR",
    "CLAUDE_PLUGIN_ROOT",
    "CURSOR_AGENT",
    "CODEX_SANDBOX",
    "CODEX_SANDBOX_NETWORK_DISABLED",
];

fn git(dir: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap()
}

fn ok(dir: &Path, args: &[&str]) {
    let o = git(dir, args);
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// `sy` with `args`, `stdin` fed in, outside any agent's shell.
fn sy(args: &[&str], stdin: &str) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_sy"));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for k in AGENT_SIGNS {
        cmd.env_remove(k);
    }
    let mut child = cmd.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

struct World {
    _d: tempfile::TempDir,
    store: PathBuf,
    /// Claude Code's worktree, and Codex's.
    cc: PathBuf,
    cx: PathBuf,
    list: PathBuf,
}

/// A repository with one skill, a worktree for each app, a hub and the commit guard in place.
fn world() -> World {
    let d = tempfile::tempdir().unwrap();
    let root = common::real(d.path());
    let origin = root.join("origin.git");
    ok(&root, &["init", "-q", "--bare", origin.to_str().unwrap()]);
    let seed = root.join("seed");
    ok(&root, &["init", "-q", seed.to_str().unwrap()]);
    std::fs::create_dir_all(seed.join("03-skills/figma-use")).unwrap();
    std::fs::write(
        seed.join(SKILL),
        "---\nname: figma-use\n---\n\nUse Figma.\n",
    )
    .unwrap();
    ok(&seed, &["add", "-A"]);
    ok(&seed, &["commit", "-q", "-m", "seed"]);
    ok(
        &seed,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    ok(&seed, &["push", "-q", "origin", "main"]);
    let clone = root.join("clone");
    ok(
        &root,
        &[
            "clone",
            "-q",
            origin.to_str().unwrap(),
            clone.to_str().unwrap(),
        ],
    );
    let cc = root.join("cc");
    let cx = root.join("cx");
    for (w, b) in [(&cc, "claude/skill"), (&cx, "codex/skill")] {
        ok(
            &clone,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                b,
                w.to_str().unwrap(),
                "origin/main",
            ],
        );
    }
    let store = root.join("hub");
    let list = root.join("checklist.md");
    std::fs::write(&list, LIST).unwrap();
    let installs = root.join("installs");
    let o = sy(
        &[
            "setup",
            "git",
            clone.to_str().unwrap(),
            "--apply",
            "--store",
            store.to_str().unwrap(),
            "--installs",
            installs.to_str().unwrap(),
        ],
        "",
    );
    assert!(o.status.success(), "{}", text(&o));
    World {
        _d: d,
        store,
        cc,
        cx,
        list,
    }
}

impl World {
    fn s(&self) -> &str {
        self.store.to_str().unwrap()
    }

    /// One of an app's hooks, as the app runs it: its event, its JSON on stdin.
    fn hook(&self, app: &str, event: &str, input: serde_json::Value) -> Output {
        sy(
            &[
                "sessions",
                "hook",
                event,
                "--surface",
                app,
                "--store",
                self.s(),
            ],
            &input.to_string(),
        )
    }

    /// Both sessions start, each on its work-list item, and a person prompts each.
    fn start(&self, claude_item: &str, codex_item: &str) {
        for (app, id, dir) in [
            ("claude-code", "x13-claude", &self.cc),
            ("codex", "x13-codex", &self.cx),
        ] {
            let o = self.hook(
                app,
                "session-start",
                serde_json::json!({ "session_id": id, "cwd": dir }),
            );
            assert!(o.status.success(), "{}", text(&o));
        }
        for (hub_id, item) in [("cc-x13-claude", claude_item), ("cx-x13-codex", codex_item)] {
            let o = sy(
                &[
                    "sessions",
                    "item",
                    hub_id,
                    item,
                    "--checklist",
                    self.list.to_str().unwrap(),
                    "--store",
                    self.s(),
                ],
                "",
            );
            assert!(o.status.success(), "{}", text(&o));
        }
        for (app, id) in [("claude-code", "x13-claude"), ("codex", "x13-codex")] {
            let o = self.hook(
                app,
                "prompt",
                serde_json::json!({ "session_id": id, "cwd": "." }),
            );
            assert!(o.status.success(), "{}", text(&o));
        }
    }

    /// Codex, advised, says what it is about to edit the way its rules tell it to: a lease.
    fn codex_leases_the_skill(&self) -> String {
        let o = sy(
            &[
                "sessions",
                "lease",
                "take",
                "cx-x13-codex",
                "skill",
                SKILL,
                "--store",
                self.s(),
            ],
            "",
        );
        assert!(o.status.success(), "{}", text(&o));
        let out = text(&o);
        out.lines()
            .find_map(|l| l.strip_prefix("Add this trailer to its commits: "))
            .expect("a trailer")
            .to_owned()
    }

    /// Claude Code's PreToolUse hook for an edit of the skill.
    fn claude_edits(&self) -> Output {
        self.hook(
            "claude-code",
            "pre-tool",
            serde_json::json!({
                "session_id": "x13-claude",
                "cwd": self.cc,
                "tool_name": "Edit",
                "tool_input": { "file_path": self.cc.join(SKILL) },
            }),
        )
    }

    fn commit(dir: &Path, message: &str) -> Output {
        std::fs::write(
            dir.join(SKILL),
            format!("---\nname: figma-use\n---\n\nUse Figma. {message}\n"),
        )
        .unwrap();
        ok(dir, &["add", "-A"]);
        git(dir, &["commit", "-q", "-m", message])
    }
}

#[test]
fn x13_the_advised_app_is_warned_and_its_commit_stopped() {
    let w = world();
    // Claude Code's item has work waiting on it; Codex's has none. Both have a person there.
    w.start("i-lib", "i-pol");
    let trailer = w.codex_leases_the_skill();

    // Claude Code is about to edit the skill Codex leased: it continues on the score.
    let o = w.claude_edits();
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    std::fs::write(w.cc.join(SKILL), "claude's edit\n").unwrap();
    // Asking for the lease itself is refused (Codex holds it), with the score's answer.
    let o = sy(
        &[
            "sessions",
            "lease",
            "take",
            "cc-x13-claude",
            "skill",
            SKILL,
            "--store",
            w.s(),
        ],
        "",
    );
    assert_eq!(o.status.code(), Some(1), "{}", text(&o));
    assert!(
        text(&o).contains("You continue on the score"),
        "{}",
        text(&o)
    );

    // Codex's app can't be paused: it edits anyway, and hears a warning at its next prompt.
    std::fs::write(w.cx.join(SKILL), "codex's edit\n").unwrap();
    let o = w.hook(
        "codex",
        "prompt",
        serde_json::json!({ "session_id": "x13-codex", "cwd": w.cx }),
    );
    assert_eq!(o.status.code(), Some(0), "a warning never stops the app");
    let said = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(
        said.contains("Synapse: another session continues"),
        "{said}"
    );
    assert!(said.contains(SKILL), "{said}");
    assert!(
        said.contains("cc-x13-claude continues on critical path"),
        "{said}"
    );

    // The commit guard is the hard stop: Codex's commit of the skill is stopped.
    let o = World::commit(&w.cx, &format!("codex edits the skill\n\n{trailer}"));
    assert!(!o.status.success(), "stopped: {}", text(&o));
    assert!(
        text(&o).contains("Synapse stopped this commit") && text(&o).contains(SKILL),
        "{}",
        text(&o)
    );
    assert!(
        git(&w.cx, &["log", "-1", "--format=%s"])
            .stdout
            .starts_with(b"seed")
    );

    // Claude Code's own commit goes through.
    let o = World::commit(&w.cc, "claude edits the skill");
    assert!(o.status.success(), "{}", text(&o));
}

#[test]
fn x13_the_enforced_app_is_paused_and_a_stale_trailer_is_stopped() {
    let w = world();
    // Now Codex's item has work waiting on it.
    w.start("i-pol", "i-lib");
    let trailer = w.codex_leases_the_skill();

    // Claude Code is enforced: its write is paused, with who continues and why.
    let o = w.claude_edits();
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    let why = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(
        why.contains(&format!("Synapse paused writes to {SKILL}")),
        "{why}"
    );
    assert!(
        why.contains("cx-x13-codex continues on critical path"),
        "{why}"
    );
    let o = sy(&["sessions", "list", "--json", "--store", w.s()], "");
    let rows: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let claude = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["session"]["id"] == "cc-x13-claude")
        .unwrap();
    assert_eq!(claude["paused"][0]["path"], SKILL, "recorded for SY-62");

    // Codex continues: no warning at its prompt, and its commit with the lease trailer goes in.
    let o = w.hook(
        "codex",
        "prompt",
        serde_json::json!({ "session_id": "x13-codex", "cwd": w.cx }),
    );
    assert!(o.stdout.is_empty(), "{}", text(&o));
    let o = World::commit(&w.cx, &format!("codex edits the skill\n\n{trailer}"));
    assert!(o.status.success(), "{}", text(&o));

    // After a new grant, a commit carrying the old trailer is late: the commit-msg check stops it.
    let id = trailer.split_whitespace().nth(1).unwrap().to_owned();
    let o = sy(&["sessions", "lease", "renew", &id, "--store", w.s()], "");
    assert!(o.status.success(), "{}", text(&o));
    let o = World::commit(&w.cx, &format!("codex again\n\n{trailer}"));
    assert!(!o.status.success(), "{}", text(&o));
    assert!(
        text(&o).contains("lease trailer is out of date"),
        "{}",
        text(&o)
    );
}
