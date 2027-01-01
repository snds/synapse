//! Every test runs against a fake home folder with fixture installs. None reads or writes this
//! computer's own app config: `Env::home`, PATH and `SY_APP_DIRS` all point into a temp folder.

use super::*;
use crate::install::uninstall;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

const SY: &str = "/opt/sy/bin/sy";
const CLAUDE_SETTINGS: &str = "{\n  \"model\": \"opus\"\n}\n";
const CODEX_RULES: &str = "# My Codex rules\n\nBe brief.\n";

struct Fake {
    home: tempfile::TempDir,
    ws: tempfile::TempDir,
    installs: tempfile::TempDir,
}

impl Fake {
    fn h(&self) -> &Path {
        self.home.path()
    }

    fn env(&self) -> Env {
        let apps = self.h().join("Applications").display().to_string();
        Env {
            home: self.h().to_path_buf(),
            var: Box::new(move |k| (k == "SY_APP_DIRS").then(|| apps.clone())),
            path: vec![self.h().join("bin")],
            endpoints: true,
        }
    }

    fn found(&self) -> Detected {
        detect(&crate::catalog().unwrap(), &self.env())
    }

    fn plan(&self, only: Option<&[String]>, skip: &[String]) -> WirePlan {
        plan(
            &crate::catalog().unwrap(),
            &self.env(),
            &self.found(),
            Choice { only, skip },
            self.ws.path(),
            Path::new(SY),
            self.installs.path(),
        )
        .unwrap()
    }

    fn all(&self) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
        snapshot(self.h())
    }
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let m = std::fs::symlink_metadata(&p).unwrap();
            if m.is_dir() {
                stack.push(p.clone());
            }
            let bytes = if m.is_file() {
                std::fs::read(&p).unwrap_or_default()
            } else {
                vec![]
            };
            out.insert(p, (bytes, m.modified().unwrap()));
        }
    }
    out
}

/// A program that can run: on Windows, that takes an ending such as `.exe`.
fn exe(p: &Path) {
    let p = &if cfg!(windows) {
        p.with_extension("exe")
    } else {
        p.to_path_buf()
    };
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// Claude Code (its command and its folder), Codex (its folder), Cursor (its app bundle, with a
/// version), Cline (a VS Code extension), and Ollama, a model runner, which isn't an agent app.
fn fake() -> Fake {
    let f = Fake {
        home: tempfile::tempdir().unwrap(),
        ws: tempfile::tempdir().unwrap(),
        installs: tempfile::tempdir().unwrap(),
    };
    let h = f.h();
    exe(&h.join("bin/claude"));
    exe(&h.join("bin/ollama"));
    std::fs::create_dir_all(h.join(".claude")).unwrap();
    std::fs::write(h.join(".claude/settings.json"), CLAUDE_SETTINGS).unwrap();
    std::fs::create_dir_all(h.join(".codex")).unwrap();
    std::fs::write(h.join(".codex/AGENTS.md"), CODEX_RULES).unwrap();
    let cursor = h.join("Applications/Cursor.app/Contents");
    std::fs::create_dir_all(&cursor).unwrap();
    std::fs::write(
        cursor.join("Info.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleShortVersionString</key><string>1.7.2</string></dict></plist>"#,
    )
    .unwrap();
    std::fs::create_dir_all(h.join(".vscode/extensions/saoudrizwan.claude-dev-3.0.0")).unwrap();
    f
}

fn ids(d: &Detected) -> Vec<&str> {
    d.apps.iter().map(|a| a.id.as_str()).collect()
}

#[test]
fn finds_each_app_says_how_and_whether_enforced() {
    let f = fake();
    let d = f.found();
    let mut want = vec!["claude-code", "codex", "cline"];
    if crate::OS == "macos" {
        want.insert(1, "cursor");
    }
    assert_eq!(ids(&d), want, "ollama runs models; it isn't an agent app");
    assert!(d.checked >= 20, "{}", d.checked);
    let claude = &d.apps[0];
    assert_eq!(claude.coordination, Coordination::Enforced);
    assert!(claude.connector && claude.verified);
    assert_eq!(
        claude.how,
        [
            "the command `claude` on PATH",
            "the folder or file ~/.claude"
        ]
    );
    let codex = d.apps.iter().find(|a| a.id == "codex").unwrap();
    assert_eq!(codex.coordination, Coordination::Advised);
    assert!(codex.connector && !codex.verified);
    let cline = d.apps.iter().find(|a| a.id == "cline").unwrap();
    assert_eq!(
        (cline.coordination, cline.connector),
        (Coordination::Advised, false)
    );
    assert_eq!(
        cline.how,
        ["the extension saoudrizwan.claude-dev in .vscode"]
    );
    if crate::OS == "macos" {
        let cursor = d.apps.iter().find(|a| a.id == "cursor").unwrap();
        assert_eq!(cursor.version.as_deref(), Some("1.7.2"));
        assert_eq!(cursor.how, ["the app Cursor.app (1.7.2)"]);
        assert_eq!(cursor.coordination, Coordination::Advised);
    }
}

#[test]
fn detection_is_fast_and_reads_no_config() {
    let f = fake();
    // A config file no one may read: detection still finds the app, since it never opens one.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            f.h().join(".claude/settings.json"),
            std::fs::Permissions::from_mode(0o000),
        )
        .unwrap();
    }
    let before = f.all();
    let t = Instant::now();
    let d = f.found();
    let took = t.elapsed();
    assert!(ids(&d).contains(&"claude-code"));
    assert!(took.as_millis() < 1000, "detection took {took:?}");
    assert!(d.elapsed_ms < 1000);
    assert_eq!(f.all(), before, "nothing in the home folder changed");
    // `env.endpoints` is on, yet no port is tried: no hit is an endpoint.
    assert!(
        d.apps
            .iter()
            .flat_map(|a| &a.hits)
            .all(|h| h.kind != "endpoint")
    );
}

#[test]
fn one_plan_for_every_app_found_and_planning_writes_nothing() {
    let f = fake();
    let before = f.all();
    let p = f.plan(None, &[]);
    assert_eq!(f.all(), before, "a plan writes nothing");
    assert_eq!(
        p.parts.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
        ids(&f.found())
    );
    let paths = |id: &str| -> Vec<String> {
        p.parts
            .iter()
            .find(|x| x.id == id)
            .unwrap()
            .setup
            .plan
            .writes
            .iter()
            .map(|w| {
                w.path
                    .strip_prefix(&f.h().display().to_string())
                    .unwrap()
                    .to_owned()
            })
            .collect()
    };
    assert_eq!(
        paths("claude-code"),
        ["/.claude/CLAUDE.md", "/.claude/settings.json"]
    );
    assert_eq!(paths("codex"), ["/.codex/AGENTS.md", "/.codex/hooks.json"]);
    if crate::OS == "macos" {
        assert_eq!(paths("cursor"), ["/.cursor/hooks.json"]);
    }
    let cline = p.parts.iter().find(|x| x.id == "cline").unwrap();
    assert!(cline.setup.plan.writes.is_empty());
    assert!(
        cline
            .setup
            .plan
            .skipped
            .iter()
            .any(|s| s.why.starts_with("no connector for this app yet"))
    );
    assert_eq!(p.parts[0].coordination, Coordination::Enforced);
    assert!(p.left_out.is_empty());
    assert!(p.id.starts_with("sha256:"));
    assert_eq!(
        f.plan(None, &[]).id,
        p.id,
        "the same machine, the same plan id"
    );
}

#[test]
fn the_person_keeps_some_and_leaves_some_out() {
    let f = fake();
    let only = [
        "codex".to_owned(),
        "gemini-cli".to_owned(),
        "claude-code".to_owned(),
    ];
    let p = f.plan(Some(&only), &["claude-code".to_owned()]);
    assert_eq!(
        p.parts.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
        ["codex"]
    );
    let why = |id: &str| {
        p.left_out
            .iter()
            .find(|s| s.path == id)
            .map(|s| s.why.as_str())
    };
    assert_eq!(why("gemini-cli"), Some("not found on this computer"));
    assert_eq!(why("claude-code"), Some("left out by you"));
    assert_eq!(why("cline"), Some("left out by you"));
}

#[test]
fn applied_once_wires_them_all_and_each_undoes_byte_for_byte() {
    let f = fake();
    let before = f.all();
    let p = f.plan(None, &[]);
    let n = p.writes();
    let w = apply(
        &p,
        f.installs.path(),
        "2026-11-16T10:00:00Z",
        Applier {
            agent_sign: None,
            expect: Some(&p.id),
        },
    )
    .unwrap();
    assert_eq!(w.apps.iter().map(|(_, f)| f.len()).sum::<usize>(), n);
    let settings = std::fs::read_to_string(f.h().join(".claude/settings.json")).unwrap();
    assert!(connect::has_hooks(
        &settings,
        connect::dialect("claude-code")
    ));
    assert!(settings.contains("\"model\": \"opus\""));
    let codex = std::fs::read_to_string(f.h().join(".codex/AGENTS.md")).unwrap();
    assert!(codex.starts_with(CODEX_RULES));
    // Wired: planning again finds nothing to write.
    assert_eq!(f.plan(None, &[]).writes(), 0);
    // Each app's records undo it, as `sy setup <app> --uninstall` and `sy uninstall` do.
    for (id, _) in &w.apps {
        let r = uninstall(&install::load_records(f.installs.path(), id));
        assert!(r.kept.is_empty(), "{id}: {:?}", r.kept);
    }
    let after: BTreeMap<_, _> = f
        .all()
        .into_iter()
        .filter(|(p, _)| p.is_file())
        .map(|(p, (b, _))| (p, b))
        .collect();
    let was: BTreeMap<_, _> = before
        .into_iter()
        .filter(|(p, _)| p.is_file())
        .map(|(p, (b, _))| (p, b))
        .collect();
    assert_eq!(after, was, "every file as it was, and no file left behind");
}

#[test]
fn an_agents_shell_is_refused_and_nothing_is_written() {
    let f = fake();
    let before = f.all();
    let p = f.plan(None, &[]);
    let e = apply(
        &p,
        f.installs.path(),
        "2026-11-16T10:00:00Z",
        Applier {
            agent_sign: Some("CLAUDECODE"),
            expect: None,
        },
    )
    .unwrap_err();
    assert!(e.contains("agent's shell"), "{e}");
    assert_eq!(f.all(), before);
    assert!(
        std::fs::read_dir(f.installs.path())
            .unwrap()
            .next()
            .is_none()
    );
}

#[test]
fn a_plan_that_changed_since_the_review_writes_nothing() {
    let f = fake();
    let p = f.plan(None, &[]);
    // Another plan id than the one reviewed.
    let e = apply(
        &p,
        f.installs.path(),
        "2026-11-16T10:00:00Z",
        Applier {
            agent_sign: None,
            expect: Some("sha256:old"),
        },
    )
    .unwrap_err();
    assert!(e.contains("the plan changed"), "{e}");
    // One app's file changed after the plan: no app is written.
    std::fs::write(f.h().join(".codex/AGENTS.md"), "edited\n").unwrap();
    let before = f.all();
    let e = apply(
        &p,
        f.installs.path(),
        "2026-11-16T10:00:00Z",
        Applier::default(),
    )
    .unwrap_err();
    assert!(e.contains(".codex/AGENTS.md"), "{e}");
    assert_eq!(f.all(), before);
}
