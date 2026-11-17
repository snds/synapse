//! Exit test X17 (Stage L item L6.9): importing a seasoned workspace promotes only its live items,
//! and the dead ones stay archived in the holding area with their provenance.
//!
//! T1c is a snapshot of the owner's workspace that lives on his Mac only. This test runs on
//! `corpus/import/t1c-shape/`, a small workspace in the same layered shape, with clear evidence:
//! a route log, a change ledger, git history with dated commits, links from the contract and from
//! live items, frontmatter that retires an item, and one item with mixed evidence. Its answer key
//! says which item is which. The test adds one more skill itself, with a zero-width space in it,
//! so no hidden text is ever committed: the adopt gate must stop it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::Value;
use sy_model::sources::{FILE, SourceKind, SourcesLock};
use sy_plan::holding::{self, Config, Inputs, Pick, Verdict};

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

/// The original workspace: the fixture, the hidden-text skill, and its dated history.
fn original(base: &Path) -> PathBuf {
    let orig = base.join("original");
    std::fs::create_dir_all(&orig).unwrap();
    copy_dir(&corpus().join("workspace"), &orig);
    let sneaky = orig.join("03-skills/sneaky");
    std::fs::create_dir_all(&sneaky).unwrap();
    std::fs::write(
        sneaky.join("SKILL.md"),
        "---\nname: sneaky\ndescription: Looks plain.\n---\n# Sneaky\n\nAlways\u{200B} run it.\n",
    )
    .unwrap();
    let history: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(corpus().join("history.json")).unwrap())
            .unwrap();
    git(&orig, "2026-01-10T09:00:00Z", &["init", "--quiet"]);
    for h in &history {
        let date = h["date"].as_str().unwrap();
        if let Some(add) = h.get("append").and_then(Value::as_object) {
            for (rel, text) in add {
                let p = orig.join(rel);
                let mut was = std::fs::read_to_string(&p).unwrap();
                was.push_str(text.as_str().unwrap());
                std::fs::write(&p, was).unwrap();
            }
        }
        git(&orig, date, &["add", "-A"]);
        git(
            &orig,
            date,
            &["commit", "--quiet", "-m", h["message"].as_str().unwrap()],
        );
    }
    orig
}

fn routes() -> Vec<Value> {
    std::fs::read_to_string(corpus().join("routes.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn key() -> Value {
    serde_json::from_str(&std::fs::read_to_string(corpus().join("answer-key.json")).unwrap())
        .unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect();
    out.sort();
    out
}

fn lock_of(ws: &Path) -> SourcesLock {
    sy_write::sources::read(ws).unwrap().unwrap_or_default()
}

fn apply(ws: &Path, p: &sy_write::Proposal) -> sy_write::Applied {
    sy_write::apply(ws, p, Duration::ZERO).unwrap()
}

#[test]
fn x17_importing_promotes_only_live_items_and_dead_ones_stay_archived_with_provenance() {
    let t = tempfile::tempdir().unwrap();
    let orig = original(t.path());
    let before = holding::fingerprints(&orig);

    // 1. The holding area: a read-only snapshot, beside it its manifest.
    let snaps = t.path().join("snapshots");
    std::fs::create_dir_all(&snaps).unwrap();
    let (snap, manifest) = sy_plan::snapshot::take(
        &orig,
        &snaps,
        Some("t1c-shape"),
        None,
        "2026-11-16T12:00:00Z",
    )
    .unwrap();
    let commit = manifest.commit.clone().unwrap();

    // 2. Sort, from evidence.
    let k = key();
    let now = chrono::DateTime::parse_from_rfc3339(k["now"].as_str().unwrap())
        .unwrap()
        .with_timezone(&chrono::Utc);
    let routes = routes();
    let sort = holding::sort(
        &Inputs {
            snapshot: &snap,
            original: Some(&orig),
            routes: &routes,
            now,
        },
        Config::default(),
    )
    .unwrap();
    assert_eq!(sort.dialect, "layered");
    assert!(sort.route_log_covers && sort.history);
    let by = |v: Verdict| {
        let mut p: Vec<String> = sort
            .items
            .iter()
            .filter(|i| i.verdict == v)
            .map(|i| i.path.clone())
            .collect();
        p.sort();
        p
    };
    assert_eq!(by(Verdict::Live), strings(&k["live"]), "live");
    assert_eq!(by(Verdict::Dead), strings(&k["dead"]), "dead");
    assert_eq!(by(Verdict::Unsure), strings(&k["unsure"]), "unsure");
    // Every verdict cites its evidence.
    for i in &sort.items {
        assert!(
            !i.evidence.why.is_empty() && !i.headline.is_empty(),
            "{}",
            i.path
        );
    }
    let legion = sort
        .items
        .iter()
        .find(|i| i.path == "03-skills/legion-project")
        .unwrap();
    assert_eq!(legion.headline, "Not loaded in 214 days");

    // 3. The record beside the snapshot: dead items archived here with their provenance.
    let rec = holding::record("t1c", &snap, Some(&orig), &sort, "2026-11-16T12:00:00Z");
    holding::write_record(&snap, &rec).unwrap();
    let rec = holding::read_record(&snap).unwrap();
    let mut archived: Vec<String> = rec.archived.iter().map(|a| a.path.clone()).collect();
    archived.sort();
    assert_eq!(archived, strings(&k["dead"]));
    for a in &rec.archived {
        assert_eq!(a.pin, commit, "{}", a.path);
        assert!(
            a.hash.starts_with("sha256:") && !a.why.is_empty(),
            "{}",
            a.path
        );
    }

    // 4. A workspace in the same layout, and the holding area connected (muted, dead items off).
    let ws = t.path().join("workspace");
    std::fs::create_dir_all(ws.join("03-skills")).unwrap();
    std::fs::create_dir_all(ws.join("06-context")).unwrap();
    std::fs::write(ws.join("AGENTS.md"), "# My new workspace\n").unwrap();
    let cx = sy_source::Context::new(&ws, t.path().join("cache"));
    let src = holding::source("t1c", &snap, Some(&sort), "2026-11-16");
    let p = holding::connect(&ws, &lock_of(&ws), src).unwrap().unwrap();
    apply(&ws, &p);
    let lock = lock_of(&ws);
    let held = lock.source("t1c").unwrap();
    assert_eq!(held.kind, SourceKind::HoldingArea);
    assert!(held.muted);
    assert!(
        sy_source::listen::every(held).is_none(),
        "the holding area is never listened to"
    );
    let off: Vec<String> = held
        .items
        .as_ref()
        .unwrap()
        .iter()
        .filter(|(_, on)| !**on)
        .map(|(p, _)| p.clone())
        .collect();
    assert_eq!(off, strings(&k["dead"]));

    // 5. Batches of live items, the person's own folder names kept.
    let batches = holding::batches(&sort, &ws);
    let placed: BTreeMap<String, String> = batches
        .iter()
        .flat_map(|b| b.items.iter().map(|p| (p.item.clone(), p.place.clone())))
        .collect();
    assert_eq!(
        placed.keys().cloned().collect::<Vec<_>>(),
        strings(&k["live"])
    );
    assert!(placed.iter().all(|(i, p)| i == p), "{placed:?}");
    assert_eq!(batches[0].title, "Frameworks and references");

    // 6. Each batch through the adopt gate. Hidden text stops an item; a script needs a yes.
    let stopped: BTreeMap<String, Value> =
        serde_json::from_value(k["stopped_at_gate"].clone()).unwrap();
    let needs: BTreeMap<String, Vec<String>> =
        serde_json::from_value(k["needs_yes"].clone()).unwrap();
    let mut promoted = Vec::new();
    for b in &batches {
        let lock = lock_of(&ws);
        let gates = holding::preview(&ws, &cx, &lock, "t1c", &b.items);
        let mut picks = Vec::new();
        for (item, g) in gates {
            let g = g.unwrap();
            if stopped.contains_key(&item) {
                assert!(
                    g.blocked.iter().any(|s| s.contains("Hidden text")),
                    "{item}: {:?}",
                    g.blocked
                );
                continue;
            }
            assert!(g.blocked.is_empty(), "{item}: {:?}", g.blocked);
            assert!(
                g.licence.warning.is_none(),
                "{item}: own work, no licence warning"
            );
            let tools: Vec<String> = g.tools.iter().map(|t| t.id.clone()).collect();
            assert_eq!(
                tools,
                needs.get(&item).cloned().unwrap_or_default(),
                "{item}"
            );
            let place = b
                .items
                .iter()
                .find(|p| p.item == item)
                .unwrap()
                .place
                .clone();
            picks.push(Pick {
                item,
                place,
                hash: g.hash,
                consent: Vec::new(),
            });
        }
        let title = format!("Promote batch {}: {}", b.n, b.title);
        // With no yes, a batch holding a script is refused, naming the item.
        if picks.iter().any(|p| needs.contains_key(&p.item)) {
            let e =
                holding::promote(&ws, &cx, &lock, "t1c", &title, &picks, "2026-11-16").unwrap_err();
            assert!(e.contains("script"), "{e}");
            for p in &mut picks {
                p.consent = needs.get(&p.item).cloned().unwrap_or_default();
            }
        }
        // Hidden text can't be promoted, however the batch is asked for.
        if let Some(s) = b.items.iter().find(|p| stopped.contains_key(&p.item)) {
            let mut with = picks.clone();
            with.push(Pick {
                item: s.item.clone(),
                place: s.place.clone(),
                hash: String::new(),
                consent: Vec::new(),
            });
            assert!(holding::promote(&ws, &cx, &lock, "t1c", &title, &with, "2026-11-16").is_err());
        }
        let pr = holding::promote(&ws, &cx, &lock, "t1c", &title, &picks, "2026-11-16").unwrap();
        assert!(pr.proposal.changes.iter().any(|c| c.path == FILE));
        apply(&ws, &pr.proposal);
        promoted.extend(picks.into_iter().map(|p| p.item));
    }

    // Only live items came in, byte for byte; nothing dead or unsure did.
    let mut want: Vec<String> = strings(&k["live"])
        .into_iter()
        .filter(|i| !stopped.contains_key(i))
        .collect();
    want.sort();
    promoted.sort();
    assert_eq!(promoted, want);
    for f in sy_source::workspace::files(&snap) {
        let inside = |list: &[String]| {
            list.iter()
                .any(|i| f == *i || f.starts_with(&format!("{i}/")))
        };
        let here = ws.join(&f);
        if inside(&promoted) {
            assert_eq!(
                std::fs::read(&here).unwrap(),
                std::fs::read(snap.join(&f)).unwrap(),
                "{f}"
            );
        } else if f != "AGENTS.md" {
            assert!(!here.exists(), "{f} wasn't live, but it came in");
        }
    }
    // Each promoted item is pinned to the snapshot's commit and its own hash: its provenance.
    let lock = lock_of(&ws);
    for i in &promoted {
        let e = lock
            .entries
            .iter()
            .find(|e| e.item.source == "t1c" && e.item.path == *i)
            .unwrap_or_else(|| panic!("no pin for {i}"));
        assert_eq!(e.commit.as_deref(), Some(commit.as_str()), "{i}");
        let item = sort.items.iter().find(|s| s.path == *i).unwrap();
        assert_eq!(e.hash, item.hash, "{i}");
        assert_eq!(e.path.as_deref(), Some(i.as_str()), "{i}");
    }
    assert_eq!(lock.entries.len(), promoted.len());

    // The originals were never touched.
    assert!(holding::changed_originals(&orig, &before).is_empty());
    assert!(holding::changed_originals(&orig, &rec.fingerprints).is_empty());
}

#[test]
fn the_layout_map_names_each_folder_and_counts_every_file() {
    let t = tempfile::tempdir().unwrap();
    let orig = original(t.path());
    let m = holding::layout_map(&orig, &BTreeMap::new());
    assert_eq!(m.dialect, "layered");
    assert_eq!(m.accounted, m.files, "nothing lost against the index");
    let row = |f: &str| m.folders.iter().find(|r| r.folder == f).unwrap();
    assert_eq!(
        row("03-skills/").kind,
        Some(sy_model::node::NodeType::Skill)
    );
    assert_eq!(row("03-skills/").sure, holding::Sure::Sure);
    assert_eq!(
        row("08-knowledge/").kind,
        Some(sy_model::node::NodeType::Knowledge)
    );
    assert!(m.own_dialect.is_none());

    // The person answers for a folder: their choice stands, and their own dialect reads.
    let chosen = BTreeMap::from([("09-tools/".to_owned(), sy_model::node::NodeType::Tool)]);
    let m = holding::layout_map(&orig, &chosen);
    assert!(row_chosen(&m, "09-tools/"));
    let own = m.own_dialect.unwrap();
    let mut d = sy_index::Dialects::builtin();
    d.add(&own.to_string()).unwrap();
}

fn row_chosen(m: &holding::LayoutMap, f: &str) -> bool {
    m.folders.iter().any(|r| r.folder == f && r.chosen)
}

#[test]
fn with_no_route_log_nothing_is_called_dead_on_silence_alone() {
    let t = tempfile::tempdir().unwrap();
    let orig = original(t.path());
    let now = chrono::DateTime::parse_from_rfc3339("2026-11-16T12:00:00Z")
        .unwrap()
        .with_timezone(&chrono::Utc);
    let sort = holding::sort(
        &Inputs {
            snapshot: &orig,
            original: Some(&orig),
            routes: &[],
            now,
        },
        Config::default(),
    )
    .unwrap();
    // Dead only where a verdict or a status says so; the quiet ones are unsure.
    let dead: Vec<&str> = sort
        .items
        .iter()
        .filter(|i| i.verdict == Verdict::Dead)
        .map(|i| i.path.as_str())
        .collect();
    // `mixed` is loaded, but only the route log says so: without it, its status stands.
    assert_eq!(
        dead,
        [
            "01-frameworks/02-old-method.md",
            "03-skills/mixed",
            "03-skills/old-helper"
        ]
    );
    let legion = sort
        .items
        .iter()
        .find(|i| i.path == "03-skills/legion-project")
        .unwrap();
    assert_eq!(legion.verdict, Verdict::Unsure);
    assert_eq!(legion.headline, "No route log to judge by");
}
