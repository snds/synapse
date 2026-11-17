//! The clean-up scan (Stage L item L6.10) on `corpus/import/t1c-shape/`, with the import's own
//! pieces: the layout map's placement, git's history and the holding area's sort. The rules
//! themselves are tested in `sy_check::cleanup`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::{DateTime, Utc};
use serde_json::Value;
use sy_check::cleanup::{self, Config, Inputs, Remedy};
use sy_plan::holding::{self, Verdict};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/import/t1c-shape")
}

fn copy_dir(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let q = to.join(e.file_name());
        if p.is_dir() {
            std::fs::create_dir_all(&q).unwrap();
            copy_dir(&p, &q);
        } else {
            std::fs::copy(&p, &q).unwrap();
        }
    }
}

fn git(dir: &Path, date: &str, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

/// The fixture with its dated history, and one skill filed with the notes.
fn workspace(base: &Path) -> PathBuf {
    let ws = base.join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    copy_dir(&corpus().join("workspace"), &ws);
    let stray = ws.join("08-knowledge/stray");
    std::fs::create_dir_all(&stray).unwrap();
    std::fs::write(
        stray.join("SKILL.md"),
        "---\nname: stray\ndescription: A skill filed with the notes.\n---\n# Stray\n",
    )
    .unwrap();
    let history: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(corpus().join("history.json")).unwrap())
            .unwrap();
    git(&ws, "2026-01-10T09:00:00Z", &["init", "--quiet"]);
    for h in &history {
        let date = h["date"].as_str().unwrap();
        if let Some(add) = h.get("append").and_then(Value::as_object) {
            for (rel, text) in add {
                let p = ws.join(rel);
                let mut was = std::fs::read_to_string(&p).unwrap();
                was.push_str(text.as_str().unwrap());
                std::fs::write(&p, was).unwrap();
            }
        }
        git(&ws, date, &["add", "-A"]);
        git(
            &ws,
            date,
            &["commit", "--quiet", "-m", h["message"].as_str().unwrap()],
        );
    }
    ws
}

fn routes() -> Vec<Value> {
    std::fs::read_to_string(corpus().join("routes.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-11-16T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

#[test]
fn the_layout_map_moves_a_stray_skill_and_git_keeps_recent_work_off_the_list() {
    let t = tempfile::tempdir().unwrap();
    let ws = workspace(t.path());
    let routes = routes();
    let changed = sy_plan::cleanup::changed(&ws);
    assert_eq!(
        changed
            .get("03-skills/close-out/SKILL.md")
            .map(String::as_str),
        Some("2026-10-30")
    );
    let place = sy_plan::cleanup::placer(&ws);
    let kept = BTreeSet::new();
    let s = cleanup::scan(&Inputs {
        root: &ws,
        routes: &routes,
        now: now(),
        archive: "_archive",
        changed: &changed,
        place: Some(&*place),
        kept: &kept,
        cfg: Config::default(),
    })
    .unwrap();
    let mv = s
        .findings
        .iter()
        .find(|f| f.rule == cleanup::MISPLACED)
        .expect("the stray skill");
    assert_eq!(mv.path, "08-knowledge/stray/SKILL.md");
    assert_eq!(
        mv.remedy,
        Remedy::Move {
            to: "03-skills/stray".to_owned()
        }
    );
    // Close-out and the tool changed within the window: in use, though nothing loads them.
    for f in &s.findings {
        assert!(
            !f.path.starts_with("03-skills/close-out") && f.path != "09-tools/check.py",
            "{f:?}"
        );
    }
    let ids: BTreeSet<&str> = s.findings.iter().map(|f| f.id.as_str()).collect();
    for want in [
        "orphan:03-skills/legion-project",
        "orphan:03-skills/old-helper",
        "orphan:08-knowledge/old/2025-notes.md",
        "stale:01-frameworks/02-old-method.md",
        "stale:03-skills/mixed",
    ] {
        assert!(ids.contains(want), "{want}: {ids:?}");
    }
    // The scan only reads.
    assert!(ws.join("08-knowledge/stray/SKILL.md").exists());
}

#[test]
fn with_no_route_log_the_scan_helps_settle_the_holding_areas_unsure_items() {
    let t = tempfile::tempdir().unwrap();
    let ws = workspace(t.path());
    // Without a route log, silence is unsure in the holding area's sort (L6.9).
    let sort = holding::sort(
        &holding::Inputs {
            snapshot: &ws,
            original: Some(&ws),
            routes: &[],
            now: now(),
        },
        holding::Config::default(),
    )
    .unwrap();
    let unsure: Vec<&str> = sort
        .items
        .iter()
        .filter(|i| i.verdict == Verdict::Unsure)
        .map(|i| i.path.as_str())
        .collect();
    assert!(
        unsure.contains(&"08-knowledge/old/2025-notes.md"),
        "{unsure:?}"
    );
    let changed = sy_plan::cleanup::changed(&ws);
    let kept = BTreeSet::new();
    let s = cleanup::scan(&Inputs {
        root: &ws,
        routes: &[],
        now: now(),
        archive: "_archive",
        changed: &changed,
        place: None,
        kept: &kept,
        cfg: Config::default(),
    })
    .unwrap();
    // Nothing is ticked on git's silence alone; an item its own frontmatter retires still is.
    assert!(
        s.findings
            .iter()
            .filter(|f| f.rule == cleanup::ORPHAN)
            .all(|f| !f.safe && f.held.as_deref() == Some("No route log to show it isn't loaded")),
        "{:?}",
        s.findings
    );
    let settled = sy_plan::cleanup::settle(&s, &sort);
    let paths: BTreeSet<&str> = settled.iter().map(|x| x.path.as_str()).collect();
    assert!(
        paths.contains("08-knowledge/old/2025-notes.md"),
        "{settled:?}"
    );
    let notes = settled
        .iter()
        .find(|x| x.path == "08-knowledge/old/2025-notes.md")
        .unwrap();
    assert_eq!(notes.rule, cleanup::ORPHAN);
    assert_eq!(notes.why, "Unchanged since 10 Jan");
    // Each suggestion is for an unsure item, and none is for an item in use.
    for x in &settled {
        assert!(unsure.contains(&x.path.as_str()), "{x:?}");
        assert_eq!(x.verdict, "dead");
    }
    assert!(!paths.contains("03-skills/close-out"));
    assert!(!paths.contains("08-knowledge/design/tokens.md"));
}
