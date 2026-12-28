//! The drift audit (L2.5): each adopted item against its pin, its copy and the listener's last
//! listing; keeping a hand edit or putting the pinned bytes back, each as a proposal; Create's ID
//! line; licences lost upstream (plan 18 T10); and local folders pinned by their hash alone.
//! Every source is local; nothing reaches the network.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{TimeZone, Utc};
use common::*;
use sy_model::sources::{FILE, HashCheck, SourceKind, SourcesLock};
use sy_source::adopt::{self, Answer, Ask};
use sy_source::drift::{self, Kind};
use sy_source::listen::{self, State};
use sy_write::store::Store;

const MIT: &str = "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\nof this software.\n";
const SKILL: &str =
    "---\nname: tdd\ndescription: Write the test first.\n---\n# TDD\nRed, green, refactor.\n";

struct Setup {
    t: tempfile::TempDir,
    up: PathBuf,
    ws: PathBuf,
    cx: sy_source::Context,
    state: PathBuf,
    store: Store,
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// An upstream holding `files` (a git repository unless `folder`), connected and listened to
/// in a workspace, with `skills/tdd` adopted through the gate and applied.
fn adopted(files: &[(&str, &str)], folder: bool) -> Setup {
    let t = tempfile::tempdir().unwrap();
    let up = t.path().join("up");
    for (rel, text) in files {
        write(&up, rel, text);
    }
    if !folder {
        git(&up, &["init", "--quiet"]);
        commit_all(&up, "first");
    }
    let cx = context(t.path());
    let ws = cx.workspace.clone();
    let mut s = source("up", SourceKind::GitRepo, up.to_str().unwrap());
    s.muted = false;
    let mut lock = SourcesLock::default();
    lock.sources.push(s);
    std::fs::write(ws.join(FILE), lock.to_text()).unwrap();
    write(&ws, "AGENTS.md", "# My workspace\n");
    std::fs::create_dir_all(ws.join(".claude/skills")).unwrap();
    let ask = Ask {
        source: "up".into(),
        item: "skills/tdd".into(),
        ..Ask::default()
    };
    let l = read(&ws);
    let g = adopt::preview(&ws, &cx, &l, None, &ask).unwrap();
    assert!(g.blocked.is_empty(), "{:?}", g.blocked);
    let a = adopt::propose(
        &ws,
        &cx,
        &l,
        None,
        &ask,
        &Answer {
            hash: g.hash.clone(),
            consent: Vec::new(),
        },
        "2026-11-17",
    )
    .unwrap();
    sy_write::apply(&ws, &a.proposal, Duration::ZERO).unwrap();
    let state = t.path().join("data/listener/ws.json");
    let store = Store::at(&t.path().join("proposals"));
    Setup {
        t,
        up,
        ws,
        cx,
        state,
        store,
    }
}

fn read(ws: &Path) -> SourcesLock {
    sy_write::sources::read(ws).unwrap().unwrap()
}

fn copy(x: &Setup) -> PathBuf {
    x.ws.join(".claude/skills/tdd/SKILL.md")
}

fn kinds(x: &Setup, state: Option<&State>) -> Vec<Kind> {
    drift::audit(&x.ws, &read(&x.ws), state)
        .into_iter()
        .map(|d| d.kind)
        .collect()
}

fn listen_now(x: &Setup, h: u32) -> listen::Pass {
    let at = Utc.with_ymd_and_hms(2026, 11, 17, h, 0, 0).unwrap();
    listen::run(&x.ws, &x.cx, &x.state, &x.store, at, true).unwrap()
}

fn state(x: &Setup) -> State {
    State::load(&x.state).unwrap()
}

fn apply(x: &Setup, p: &sy_write::Proposal) {
    sy_write::apply(&x.ws, p, Duration::ZERO).unwrap();
}

#[test]
fn a_clean_adoption_has_no_drift() {
    let x = adopted(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", SKILL)], false);
    assert_eq!(kinds(&x, None), []);
    listen_now(&x, 1);
    assert_eq!(kinds(&x, Some(&state(&x))), []);
    assert_eq!(
        state(&x).sources["up"].licences["skills/tdd"],
        "MIT",
        "the listener keeps each adopted item's licence upstream"
    );
}

/// A hand edit is local drift, never upstream drift; keeping it is a proposal the evaluator
/// judges; a further edit is drift again.
#[test]
fn a_hand_edit_is_local_drift_and_can_be_kept() {
    let x = adopted(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", SKILL)], false);
    listen_now(&x, 1);
    std::fs::write(copy(&x), format!("{SKILL}Mine: always pair.\n")).unwrap();
    let st = state(&x);
    let found = drift::audit(&x.ws, &read(&x.ws), Some(&st));
    assert_eq!(found.len(), 1, "{found:?}");
    let d = &found[0];
    assert_eq!(d.kind, Kind::Local);
    assert_eq!(d.path.as_deref(), Some(".claude/skills/tdd"));
    assert!(d.found.is_some() && d.upstream.is_none());
    assert!(
        d.summary.contains("Upstream didn't change it"),
        "{}",
        d.summary
    );
    // The listener sees nothing upstream either.
    assert!(listen_now(&x, 2).proposals.is_empty());

    let p = drift::keep(&x.ws, &read(&x.ws), "up", "skills/tdd", "2026-11-18").unwrap();
    assert_eq!(p.changes.len(), 1);
    assert!(p.changes[0].path.starts_with(".sy/drift/"));
    let rec = drift::drift_record(&p, "synapse", "test");
    assert_eq!(rec.origin, "drift");
    assert!(sy_write::store::ORIGINS.contains(&rec.origin.as_str()));
    apply(&x, &p);
    assert_eq!(kinds(&x, None), [Kind::Kept]);
    // The pin stays: the copy still differs from it.
    assert!(matches!(
        read(&x.ws).entries[0].check(&x.ws).unwrap(),
        HashCheck::Differs { .. }
    ));

    std::fs::write(copy(&x), format!("{SKILL}Mine: never pair.\n")).unwrap();
    assert_eq!(
        kinds(&x, None),
        [Kind::Local],
        "a new edit isn't the kept one"
    );
}

/// Putting back rebuilds the pinned bytes in a scratch folder, and keeps the copy's permanent ID.
#[test]
fn putting_back_restores_the_pinned_bytes_and_keeps_the_id() {
    let x = adopted(
        &[
            ("LICENSE", MIT),
            ("skills/tdd/SKILL.md", SKILL),
            ("skills/tdd/notes.md", "# Notes\n"),
        ],
        false,
    );
    // Create's ID line on the copy (L6.8): not drift.
    let with = sy_model::id::with_id(SKILL, "n-7f3k9q2m");
    std::fs::write(copy(&x), &with).unwrap();
    assert_eq!(kinds(&x, None), []);

    // Edits, a new file and a removed one.
    std::fs::write(copy(&x), with.replace("Red, green", "Green")).unwrap();
    write(&x.ws, ".claude/skills/tdd/extra.md", "mine\n");
    std::fs::remove_file(x.ws.join(".claude/skills/tdd/notes.md")).unwrap();
    assert_eq!(kinds(&x, None), [Kind::Local]);

    let p = drift::put_back(&x.ws, &read(&x.ws), "up", "skills/tdd", &x.cx).unwrap();
    let rec = drift::drift_record(&p, "synapse", "test");
    assert_eq!(rec.origin, "drift");
    apply(&x, &p);
    assert_eq!(std::fs::read_to_string(copy(&x)).unwrap(), with);
    assert_eq!(
        std::fs::read_to_string(x.ws.join(".claude/skills/tdd/notes.md")).unwrap(),
        "# Notes\n"
    );
    assert!(!x.ws.join(".claude/skills/tdd/extra.md").exists());
    assert_eq!(kinds(&x, None), []);
    assert!(
        drift::put_back(&x.ws, &read(&x.ws), "up", "skills/tdd", &x.cx).is_err(),
        "nothing to put back"
    );
}

/// Setup gives a skill with no `metadata` a whole block, not just an ID line. That isn't drift,
/// and putting back an edited copy keeps the block.
#[test]
fn the_block_setup_adds_to_a_copied_skill_is_not_drift() {
    let x = adopted(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", SKILL)], false);
    let with = sy_model::id::with_id_for_copy(SKILL, "n-7f3k9q2m");
    assert!(with.contains("tier: cross-cutting"));
    std::fs::write(copy(&x), &with).unwrap();
    assert_eq!(kinds(&x, None), []);

    std::fs::write(copy(&x), with.replace("Red, green", "Green")).unwrap();
    assert_eq!(kinds(&x, None), [Kind::Local]);
    let p = drift::put_back(&x.ws, &read(&x.ws), "up", "skills/tdd", &x.cx).unwrap();
    apply(&x, &p);
    assert_eq!(std::fs::read_to_string(copy(&x)).unwrap(), with);
}

/// LS5: upstream drift is read from the listener's last listing. When upstream moved and the
/// copy was edited too, both show, each as what it is; putting back still rebuilds the pin, read
/// at its own commit.
#[test]
fn ls5_upstream_and_local_drift_are_told_apart() {
    let x = adopted(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", SKILL)], false);
    listen_now(&x, 1);
    write(
        &x.up,
        "skills/tdd/SKILL.md",
        &format!("{SKILL}Upstream: v2.\n"),
    );
    commit_all(&x.up, "v2");
    let pass = listen_now(&x, 2);
    assert_eq!(pass.proposals.len(), 1);

    let st = state(&x);
    let found = drift::audit(&x.ws, &read(&x.ws), Some(&st));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, Kind::Upstream);
    assert!(found[0].upstream.as_deref().unwrap().starts_with("sha256:"));
    assert_eq!(found[0].proposal.as_ref(), Some(&pass.proposals[0]));
    // The copy is untouched by all this (LS5).
    assert_eq!(std::fs::read_to_string(copy(&x)).unwrap(), SKILL);

    std::fs::write(copy(&x), "edited\n").unwrap();
    let both = kinds(&x, Some(&st));
    assert_eq!(both, [Kind::Local, Kind::Upstream]);

    let p = drift::put_back(&x.ws, &read(&x.ws), "up", "skills/tdd", &x.cx).unwrap();
    apply(&x, &p);
    assert_eq!(std::fs::read_to_string(copy(&x)).unwrap(), SKILL);
    assert_eq!(kinds(&x, Some(&st)), [Kind::Upstream]);

    // Upstream drops the item: reported, and the copy stays.
    std::fs::remove_dir_all(x.up.join("skills/tdd")).unwrap();
    write(&x.up, "skills/other/SKILL.md", "---\nname: other\n---\n");
    commit_all(&x.up, "drop tdd");
    listen_now(&x, 3);
    assert_eq!(kinds(&x, Some(&state(&x))), [Kind::Removed]);
    assert!(copy(&x).exists());
}

#[test]
fn a_missing_copy_and_a_disconnected_source_are_reported() {
    let x = adopted(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", SKILL)], false);
    std::fs::remove_dir_all(x.ws.join(".claude/skills/tdd")).unwrap();
    assert_eq!(kinds(&x, None), [Kind::Missing]);
    let p = drift::put_back(&x.ws, &read(&x.ws), "up", "skills/tdd", &x.cx).unwrap();
    apply(&x, &p);
    assert_eq!(kinds(&x, None), []);

    // Disconnecting keeps the entry, for provenance; it is information only.
    let mut l = read(&x.ws);
    l.sources.clear();
    std::fs::write(x.ws.join(FILE), l.to_text()).unwrap();
    let found = drift::audit(&x.ws, &read(&x.ws), None);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, Kind::Disconnected);
    assert!(drift::put_back(&x.ws, &read(&x.ws), "up", "skills/tdd", &x.cx).is_err());
}

/// Plan 18 T10: a source that loses its licence drops out. The listener raises no update from
/// it, and the audit names the loss.
#[test]
fn a_source_that_loses_its_licence_drops_out() {
    let x = adopted(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", SKILL)], false);
    assert_eq!(read(&x.ws).entries[0].licence, "MIT");
    listen_now(&x, 1);
    std::fs::remove_file(x.up.join("LICENSE")).unwrap();
    write(&x.up, "skills/tdd/SKILL.md", &format!("{SKILL}v2\n"));
    commit_all(&x.up, "drop the licence");
    let pass = listen_now(&x, 2);
    assert!(
        pass.proposals.is_empty(),
        "no update from an unlicensed source"
    );
    assert_eq!(pass.stopped.len(), 1);
    assert_eq!(pass.stopped[0].1.licence.as_deref(), Some("NONE"));

    let found = drift::audit(&x.ws, &read(&x.ws), Some(&state(&x)));
    let k: Vec<Kind> = found.iter().map(|d| d.kind).collect();
    assert_eq!(k, [Kind::Upstream, Kind::LicenceLost]);
    assert!(found[0].stopped);
    assert_eq!(
        found[1].licence,
        Some(("MIT".to_owned(), "NONE".to_owned()))
    );
    assert!(drift::lost("MIT", "NOASSERTION"));
    assert!(drift::lost("Apache-2.0", "BUSL-1.1"));
    assert!(!drift::lost("NONE", "NONE"));
    assert!(!drift::lost("MIT", "Apache-2.0"));
}

/// L2.5 settles L2.1 against L2.4: a local folder that isn't a git repository is adopted, pinned
/// by its hash alone (`version: "hash:<hash>"`), and stays pinned that way through an update.
#[test]
fn a_local_folder_is_pinned_by_its_hash_alone() {
    let x = adopted(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", SKILL)], true);
    let e = read(&x.ws).entries[0].clone();
    assert_eq!(e.commit, None);
    assert!(e.pinned_by_hash(), "{e:?}");
    assert_eq!(e.version, Some(format!("hash:{}", e.hash)));
    assert_eq!(kinds(&x, None), []);

    listen_now(&x, 1);
    write(&x.up, "skills/tdd/SKILL.md", &format!("{SKILL}v2\n"));
    let pass = listen_now(&x, 2);
    assert_eq!(pass.proposals.len(), 1);
    let saved = x.store.load(&pass.proposals[0]).unwrap();
    apply(&x, &saved.proposal().unwrap());
    let after = read(&x.ws).entries[0].clone();
    assert_ne!(after.hash, e.hash);
    assert!(after.pinned_by_hash(), "{after:?}");
    assert_eq!(kinds(&x, Some(&state(&x))), []);
    drop(x.t);
}
