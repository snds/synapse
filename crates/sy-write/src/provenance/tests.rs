//! Provenance stamps and exact revert (L2.6): the stamp a lock entry gets when its proposal is
//! applied, the "where did this come from" answer, and reverting one adoption after others.

use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::json;
use sy_model::sources::{FILE, SourcesLock, folder_hash};

use super::*;
use crate::ledger;
use crate::store::{Meta, Record};
use crate::{Change, Proposal, Refused};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn record() -> Record {
    Record {
        origin: "adopt".into(),
        class: "other".into(),
        guess: "Adopt tdd: the item does its job here, and what it brings stays as consented."
            .into(),
        test: json!({"type": "none"}),
        window_days: 14,
        surface: "synapse".into(),
        family: "claude".into(),
        device: "mbp".into(),
        fires: None,
        window_sessions: None,
        baseline: None,
        note: None,
        ledger_id: None,
        ledger_ts: None,
    }
}

struct Ws {
    _d: tempfile::TempDir,
    root: std::path::PathBuf,
    store: Store,
}

/// A workspace with a hand-written lock (CRLF, its own order) naming two sources, and a ledger.
fn ws() -> Ws {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    std::fs::create_dir_all(root.join("skills/mine")).unwrap();
    std::fs::write(root.join("skills/mine/SKILL.md"), "Mine.\n").unwrap();
    std::fs::create_dir_all(root.join("06-context")).unwrap();
    std::fs::write(root.join(LEDGER), "").unwrap();
    std::fs::write(
        root.join(FILE),
        "{ \"version\": 1,\r\n \"entries\": [],\r\n \"sources\": [\r\n  {\"id\": \"up\", \"kind\": \"git-repo\", \"location\": \"https://example.com/up.git\", \"enabled\": true, \"muted\": true, \"rank\": 2},\r\n  {\"id\": \"vault\", \"kind\": \"workspace\", \"location\": \".\", \"enabled\": true, \"muted\": false, \"rank\": 1}\r\n ] }\r\n",
    )
    .unwrap();
    let store = Store::at(&d.path().join("proposals"));
    Ws { _d: d, root, store }
}

fn lock(root: &Path) -> SourcesLock {
    crate::sources::read(root).unwrap().unwrap()
}

/// Every folder and file under `root`, with each file's bytes.
fn tree(root: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Option<Vec<u8>>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let rel = e
                .path()
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if e.file_type().unwrap().is_dir() {
                out.insert(format!("{rel}/"), None);
                walk(root, &e.path(), out);
            } else {
                out.insert(rel, Some(std::fs::read(e.path()).unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// An adopt-shaped proposal: the item's files at `skills/<name>/`, and its lock entry.
fn adopt(
    root: &Path,
    name: &str,
    files: &[(&str, &str)],
    combined_from: Option<Vec<ItemRef>>,
) -> Proposal {
    let place = format!("skills/{name}");
    let bytes: Vec<(&str, &[u8])> = files.iter().map(|(p, t)| (*p, t.as_bytes())).collect();
    let mut l = lock(root);
    l.entries.retain(|e| e.item.path != place);
    l.entries.push(LockEntry {
        item: ItemRef {
            source: "up".into(),
            path: place.clone(),
            kind: Some(ItemKind::Skill),
            name: Some(name.into()),
        },
        kind: ItemKind::Skill,
        commit: Some(COMMIT.into()),
        version: None,
        hash: folder_hash(&bytes),
        licence: "MIT".into(),
        adopted: "2026-11-17".into(),
        mode: Mode::Copy,
        path: Some(place.clone()),
        combined_from,
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    });
    let mut changes: Vec<Change> = files
        .iter()
        .map(|(p, t)| {
            let path = format!("{place}/{p}");
            let before = std::fs::read(root.join(&path)).unwrap_or_default();
            Change::new(&path, before, t.as_bytes().to_vec())
        })
        .collect();
    let title = format!("Adopt {name} from up");
    changes.extend(
        crate::sources::propose(root, &l, &title, "")
            .unwrap()
            .unwrap()
            .changes,
    );
    Proposal {
        title,
        why: "w".into(),
        changes,
    }
}

fn save_and_apply(w: &Ws, p: &Proposal, at: &str) -> Saved {
    let meta = Meta {
        record: Some(record()),
        ..Meta::default()
    };
    let mut saved = w.store.save_with(p, at, &meta).unwrap();
    let done = ledger::apply(&w.root, &mut saved, Duration::ZERO, at).unwrap();
    saved.mark_applied(&done);
    w.store.update(&saved).unwrap();
    saved
}

const TDD: &[(&str, &str)] = &[
    ("SKILL.md", "---\nname: tdd\n---\nTest first.\n"),
    ("scripts/run.sh", "#!/bin/sh\necho run\n"),
];

#[test]
fn an_applied_adoption_names_its_ledger_row_and_answers_where_it_came_from() {
    let w = ws();
    let saved = save_and_apply(
        &w,
        &adopt(&w.root, "tdd", TDD, None),
        "2026-11-17T10:00:00Z",
    );
    let id = saved.record.as_ref().unwrap().ledger_id.clone().unwrap();
    let e = &lock(&w.root).entries[0];
    assert_eq!(e.change.as_deref(), Some(id.as_str()), "the stamp");

    let p = of(&w.root, "up", "skills/tdd").unwrap().unwrap();
    assert_eq!(p.location.as_deref(), Some("https://example.com/up.git"));
    assert!(p.connected);
    assert_eq!(p.commit.as_deref(), Some(COMMIT));
    assert_eq!(p.licence, "MIT");
    assert_eq!(p.adopted, "2026-11-17");
    assert_eq!(p.pin, Pin::Matches);
    let row = p.change.as_ref().unwrap();
    assert_eq!(row.id, id);
    assert_eq!(row.origin.as_deref(), Some("adopt"));
    assert_eq!(row.ts.as_deref(), Some("2026-11-17T10:00:00Z"));
    assert!(row.closed.is_none());
    // By a file inside the copy, too; a file of the workspace's own has none.
    assert_eq!(
        of_path(&w.root, "skills/tdd/scripts/run.sh")
            .unwrap()
            .as_ref(),
        Some(&p)
    );
    assert!(of_path(&w.root, "skills/mine/SKILL.md").unwrap().is_none());
    assert!(of_path(&w.root, "skills/tddx").unwrap().is_none());
    // A hand edit is drift, and the answer says so.
    std::fs::write(w.root.join("skills/tdd/SKILL.md"), "edited\n").unwrap();
    assert!(matches!(
        of(&w.root, "up", "skills/tdd").unwrap().unwrap().pin,
        Pin::Differs { .. }
    ));
}

#[test]
fn x6_revert_restores_the_whole_tree_and_closes_the_row() {
    let w = ws();
    let before = tree(&w.root);
    let saved = save_and_apply(
        &w,
        &adopt(&w.root, "tdd", TDD, None),
        "2026-11-17T10:00:00Z",
    );
    assert!(w.root.join("skills/tdd/scripts").is_dir());
    let found = adopting(&w.root, &w.store, "up", "skills/tdd").unwrap();
    assert_eq!(found.id, saved.id);
    ledger::revert(&w.root, &found, "2026-11-17T11:00:00Z").unwrap();

    let mut after = tree(&w.root);
    let ledger_text = after
        .insert(LEDGER.into(), Some(Vec::new()))
        .unwrap()
        .unwrap();
    assert_eq!(after, before, "every folder and file, byte for byte");
    let lines = ledger(&w.root);
    assert_eq!(lines.len(), 2, "{}", String::from_utf8_lossy(&ledger_text));
    assert_eq!(lines[1]["kind"], "verdict");
    assert_eq!(lines[1]["verdict"], "regressed");
    assert!(all(&w.root).unwrap().is_empty(), "the lock entry is gone");
}

#[test]
fn one_adoption_reverts_after_another_and_the_other_stays() {
    let w = ws();
    let a = save_and_apply(
        &w,
        &adopt(&w.root, "tdd", TDD, None),
        "2026-11-17T10:00:00Z",
    );
    let before_b = tree(&w.root);
    let b = save_and_apply(
        &w,
        &adopt(&w.root, "lint", &[("SKILL.md", "Lint.\n")], None),
        "2026-11-17T10:05:00Z",
    );
    // The lock moved since tdd was adopted, so a plain undo is refused...
    assert!(matches!(
        ledger::undo(&w.root, &a, "2026-11-17T11:00:00Z"),
        Err(Refused::Moved(p)) if p == FILE
    ));
    // ...and a revert takes back only tdd's part of it.
    ledger::revert(&w.root, &a, "2026-11-17T11:00:00Z").unwrap();
    assert!(
        !w.root.join("skills/tdd").exists(),
        "its folders are gone too"
    );
    let l = lock(&w.root);
    assert_eq!(l.entries.len(), 1);
    assert_eq!(l.entries[0].item.path, "skills/lint");
    let b_id = b.record.as_ref().unwrap().ledger_id.clone().unwrap();
    assert_eq!(l.entries[0].change.as_deref(), Some(b_id.as_str()));
    let tdd_row = a.record.as_ref().unwrap().ledger_id.clone().unwrap();
    assert!(
        ledger(&w.root)
            .iter()
            .any(|v| v["kind"] == "verdict" && v["id"] == tdd_row.as_str())
    );
    // Then lint reverts exactly (the lock is as lint left it): back to the tree before lint, with
    // tdd's revert still in place.
    ledger::revert(&w.root, &b, "2026-11-17T11:05:00Z").unwrap();
    let mut now = tree(&w.root);
    let mut want = before_b;
    now.remove(LEDGER);
    want.remove(LEDGER);
    for k in [
        "skills/tdd/",
        "skills/tdd/SKILL.md",
        "skills/tdd/scripts/",
        "skills/tdd/scripts/run.sh",
    ] {
        want.remove(k);
    }
    want.insert(FILE.into(), now[FILE].clone());
    assert_eq!(now, want);
    assert!(lock(&w.root).entries.is_empty());
}

#[test]
fn a_revert_is_refused_when_the_entry_changed_since() {
    let w = ws();
    let a = save_and_apply(
        &w,
        &adopt(&w.root, "tdd", TDD, None),
        "2026-11-17T10:00:00Z",
    );
    let tree_after_adopt = tree(&w.root);
    // An update of the same item, applied after: tdd's entry is no longer as its adoption left it.
    let update = adopt(
        &w.root,
        "tdd",
        &[("SKILL.md", "Test first, always.\n"), TDD[1]],
        None,
    );
    let u = save_and_apply(&w, &update, "2026-11-17T10:05:00Z");
    let err = ledger::revert(&w.root, &a, "2026-11-17T11:00:00Z").unwrap_err();
    assert!(
        err.to_string().contains("the entry for up/skills/tdd"),
        "{err}"
    );
    // The item's current proposal is the update, and that reverts to the first adoption exactly.
    assert_eq!(
        adopting(&w.root, &w.store, "up", "skills/tdd").unwrap().id,
        u.id
    );
    ledger::revert(&w.root, &u, "2026-11-17T11:00:00Z").unwrap();
    let mut now = tree(&w.root);
    let mut want = tree_after_adopt;
    now.remove(LEDGER);
    want.remove(LEDGER);
    assert_eq!(now, want, "back to the first adoption, byte for byte");
    let e = lock(&w.root).entries[0].clone();
    let a_id = a.record.as_ref().unwrap().ledger_id.clone().unwrap();
    assert_eq!(
        e.change.as_deref(),
        Some(a_id.as_str()),
        "the first stamp is back"
    );
}

#[test]
fn a_combined_item_names_what_it_was_combined_from() {
    let w = ws();
    save_and_apply(
        &w,
        &adopt(&w.root, "tdd", TDD, None),
        "2026-11-17T10:00:00Z",
    );
    let members = vec![
        ItemRef {
            source: "up".into(),
            path: "skills/tdd".into(),
            kind: Some(ItemKind::Skill),
            name: None,
        },
        ItemRef {
            source: "vault".into(),
            path: "skills/mine".into(),
            kind: Some(ItemKind::Skill),
            name: None,
        },
    ];
    save_and_apply(
        &w,
        &adopt(&w.root, "both", &[("SKILL.md", "Both.\n")], Some(members)),
        "2026-11-17T10:05:00Z",
    );
    let p = of(&w.root, "up", "skills/both").unwrap().unwrap();
    assert_eq!(p.combined_from.len(), 2);
    assert_eq!(p.combined_from[0].commit.as_deref(), Some(COMMIT));
    assert!(p.combined_from[0].hash.is_some());
    assert_eq!(
        p.combined_from[1].hash, None,
        "the vault's own item has no pin"
    );
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["combined_from"][1]["item"]["path"], "skills/mine");
    assert_eq!(v["pin"]["state"], "matches");
}

#[test]
fn an_entry_without_a_stamp_is_found_by_its_lock_change() {
    let w = ws();
    // Applied with no record: no ledger row, so no stamp.
    let p = adopt(&w.root, "tdd", TDD, None);
    let mut saved = w.store.save(&p, "2026-11-17T10:00:00Z").unwrap();
    let done = crate::apply(&w.root, &saved.proposal().unwrap(), Duration::ZERO).unwrap();
    saved.mark_applied(&done);
    w.store.update(&saved).unwrap();
    let pr = of(&w.root, "up", "skills/tdd").unwrap().unwrap();
    assert!(pr.change.is_none());
    let found = adopting(&w.root, &w.store, "up", "skills/tdd").unwrap();
    assert_eq!(found.id, saved.id);
    // A disconnected source keeps what was adopted, and says it's gone.
    let mut l = lock(&w.root);
    l.sources.retain(|s| s.id != "up");
    let disconnect = crate::sources::propose(&w.root, &l, "Disconnect up", "w")
        .unwrap()
        .unwrap();
    crate::apply(&w.root, &disconnect, Duration::ZERO).unwrap();
    let pr = of(&w.root, "up", "skills/tdd").unwrap().unwrap();
    assert!(!pr.connected);
    assert!(pr.location.is_none());
    assert!(adopting(&w.root, &w.store, "up", "skills/nope").is_err());
}

/// A course correction (L3.7) that also changes the lock: one write holds the change, its ledger
/// row, the lock's stamp and the notice, and both undo and revert take every one of them back.
#[test]
fn a_correction_that_changes_the_lock_stamps_it_and_writes_its_notice_in_one_write() {
    for revert in [false, true] {
        let w = ws();
        let before = tree(&w.root);
        let p = adopt(&w.root, "tdd", TDD, None);
        let mut rec = record();
        rec.origin = "correct".into();
        let notice = crate::correction::compose(
            &p,
            "layout:skills/*/SKILL.md",
            &crate::correction::Said::default(),
            "2026-11-17T10:00:00Z",
        )
        .unwrap();
        let meta = Meta {
            fence: Some(crate::store::Fence {
                by: "Synapse's agent".into(),
                refuse: vec![],
                batons: false,
            }),
            record: Some(rec),
            notice: Some(notice),
            asked: None,
            ..Meta::default()
        };
        let mut saved = w
            .store
            .save_with(&p, "2026-11-17T10:00:00Z", &meta)
            .unwrap();
        let done =
            ledger::apply(&w.root, &mut saved, Duration::ZERO, "2026-11-17T10:00:00Z").unwrap();
        saved.mark_applied(&done);
        w.store.update(&saved).unwrap();
        let id = saved.record.as_ref().unwrap().ledger_id.clone().unwrap();
        assert_eq!(
            lock(&w.root).entries[0].change.as_deref(),
            Some(id.as_str()),
            "the stamp"
        );
        let n = saved.notice.clone().unwrap();
        assert_eq!(
            n.change.as_deref(),
            Some(id.as_str()),
            "the notice names the row"
        );
        assert!(w.root.join(crate::correction::path(&n.id)).exists());
        assert_eq!(ledger(&w.root).len(), 1);

        let saved = w.store.load(&saved.id).unwrap();
        if revert {
            ledger::revert(&w.root, &saved, "2026-11-17T11:00:00Z").unwrap();
        } else {
            ledger::undo(&w.root, &saved, "2026-11-17T11:00:00Z").unwrap();
        }
        let mut after = tree(&w.root);
        after.insert(LEDGER.into(), Some(Vec::new()));
        assert_eq!(
            after, before,
            "revert {revert}: every file, the lock and the notice, back"
        );
        assert_eq!(ledger(&w.root).len(), 2, "the row closed with a verdict");
    }
}
