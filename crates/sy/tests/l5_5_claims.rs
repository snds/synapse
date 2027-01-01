//! Claims on context items (Stage L item L5.5, D238): a session claims a skill by its name, its
//! key or a file inside it. The lease goes on the whole item, so another session's write to any
//! file inside it counts against the lease.
//!
//! Everything goes through the real entry points: Claude Code's hooks and `sy sessions lease`.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const AGENT_SIGNS: [&str; 7] = [
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_PROJECT_DIR",
    "CLAUDE_PLUGIN_ROOT",
    "CURSOR_AGENT",
    "CODEX_SANDBOX",
    "CODEX_SANDBOX_NETWORK_DISABLED",
];

fn ok(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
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
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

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

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

struct World {
    _d: tempfile::TempDir,
    store: PathBuf,
    one: PathBuf,
    two: PathBuf,
}

/// A workspace repository with two skills and a baton, a worktree for each session.
fn world() -> World {
    let d = tempfile::tempdir().unwrap();
    let root = common::real(d.path());
    let seed = root.join("seed");
    ok(&root, &["init", "-q", seed.to_str().unwrap()]);
    write(
        &seed,
        "03-skills/figma-use/SKILL.md",
        "---\nname: figma-use\ndescription: Use Figma.\n---\n",
    );
    write(&seed, "03-skills/figma-use/reference/api.md", "# API\n");
    write(
        &seed,
        "03-skills/qa/SKILL.md",
        "---\nname: qa\ndescription: Check work.\n---\n",
    );
    write(&seed, "07-projects/app/SESSION-STATE.md", "# Baton\n");
    ok(&seed, &["add", "-A"]);
    ok(&seed, &["commit", "-q", "-m", "seed"]);
    let (one, two) = (root.join("one"), root.join("two"));
    for (w, b) in [(&one, "one"), (&two, "two")] {
        ok(
            &seed,
            &["worktree", "add", "-q", "-b", b, w.to_str().unwrap()],
        );
    }
    World {
        store: root.join("hub"),
        _d: d,
        one,
        two,
    }
}

impl World {
    fn s(&self) -> &str {
        self.store.to_str().unwrap()
    }

    fn hook(&self, event: &str, input: serde_json::Value) -> Output {
        sy(
            &[
                "sessions",
                "hook",
                event,
                "--surface",
                "claude-code",
                "--store",
                self.s(),
            ],
            &input.to_string(),
        )
    }

    fn take(&self, session: &str, kind: &str, what: &str) -> Output {
        sy(
            &[
                "sessions",
                "lease",
                "take",
                session,
                kind,
                what,
                "--store",
                self.s(),
            ],
            "",
        )
    }
}

#[test]
fn a_claim_on_a_skill_covers_every_file_in_it() {
    let w = world();
    for (id, dir) in [("a", &w.one), ("b", &w.two)] {
        let o = w.hook(
            "session-start",
            serde_json::json!({ "session_id": id, "cwd": dir }),
        );
        assert!(o.status.success(), "{}", text(&o));
    }
    // A person is with a; nobody is with b.
    let o = w.hook(
        "prompt",
        serde_json::json!({ "session_id": "a", "cwd": w.one }),
    );
    assert!(o.status.success(), "{}", text(&o));

    // a claims the skill by its name: the lease goes on the skill's folder.
    let o = w.take("cc-a", "skill", "figma-use");
    let out = text(&o);
    assert!(o.status.success(), "{out}");
    assert!(
        out.contains("figma-use is the skill 03-skills/figma-use (found by its name)"),
        "{out}"
    );
    assert!(out.contains("Sy-Lease: "), "{out}");

    // b asks for a file inside it, as any item: the same skill, so it is refused and scored.
    let o = w.take("cc-b", "item", "03-skills/figma-use/reference/api.md");
    let out = text(&o);
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert!(
        out.contains("another session holds skill 03-skills/figma-use"),
        "{out}"
    );
    assert!(out.contains("cc-a continues"), "{out}");

    // b's write to a file inside the skill is paused by Claude Code's hook: the item's lease covers it.
    let o = w.hook(
        "pre-tool",
        serde_json::json!({
            "session_id": "b",
            "cwd": w.two,
            "tool_name": "Edit",
            "tool_input": { "file_path": w.two.join("03-skills/figma-use/reference/api.md") },
        }),
    );
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("03-skills/figma-use/reference/api.md"));
    // The other skill is free.
    let o = w.hook(
        "pre-tool",
        serde_json::json!({
            "session_id": "b",
            "cwd": w.two,
            "tool_name": "Edit",
            "tool_input": { "file_path": w.two.join("03-skills/qa/SKILL.md") },
        }),
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let o = w.take("cc-b", "item", "qa");
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("cc-b holds skill 03-skills/qa"));
}

#[test]
fn what_isnt_an_item_is_held_as_given_and_a_wrong_claim_is_said() {
    let w = world();
    let o = w.hook(
        "session-start",
        serde_json::json!({ "session_id": "a", "cwd": w.one }),
    );
    assert!(o.status.success(), "{}", text(&o));
    // A baton isn't in the index: it is held by its path.
    let o = w.take("cc-a", "baton", "07-projects/app/SESSION-STATE.md");
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).starts_with("cc-a holds baton 07-projects/app/SESSION-STATE.md"));
    // `item` has to find one.
    let o = w.take("cc-a", "item", "no-such-thing");
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(text(&o).contains("no workspace item is no-such-thing"));
    // A key of another kind is said, not held under the wrong kind.
    let o = w.take("cc-a", "knowledge", "03-skills/figma-use");
    assert_eq!(o.status.code(), Some(2), "{}", text(&o));
    assert!(
        text(&o).contains("is the skill 03-skills/figma-use, not a knowledge"),
        "{}",
        text(&o)
    );
}
