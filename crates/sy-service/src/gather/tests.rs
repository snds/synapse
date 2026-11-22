//! "Gather what I already know" end to end, with a fake agent app (never a real model): the
//! search through the one index, the compiler's outline, the bridge run, the gate and the
//! proposal.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sy_index::items::{ListedItem, SourceListing, item_hash};
use sy_model::layout::Layout;
use sy_model::sources::{ItemKind, Source, SourceKind, SourcesLock};
use sy_write::store::Store;

use super::*;
use crate::bridge::{Account, Kind, Pointer};
use crate::mcp::NoPerson;

const LAYOUT: &str = r#"{"name": "t", "layout": [
  {"match": "03-skills/*/SKILL.md", "type": "skill"},
  {"match": "08-knowledge/*/*.md", "type": "knowledge"}
]}"#;

const WARPCORE: &str = "08-knowledge/writing/warpcore-release.md";
const LOCKDOWN: &str = "08-knowledge/writing/lockdown-release.md";
const BREAD: &str = "08-knowledge/cooking/bread.md";
/// Text only the muted source holds: it must never reach the agent (LS3).
const MUTED_CANARY: &str = "MUTED-CANARY-71f3";

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn folder_source(id: &str, location: &Path, muted: bool, rank: u32) -> Source {
    Source {
        id: id.to_owned(),
        kind: SourceKind::GitRepo,
        location: location.display().to_string(),
        git_ref: None,
        enabled: true,
        muted,
        rank,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    }
}

struct World {
    _tmp: tempfile::TempDir,
    ws: PathBuf,
    data: PathBuf,
    shelf: PathBuf,
    bin: PathBuf,
    seen: PathBuf,
    bridge: Bridge,
    gatherer: Gatherer,
}

fn surface(root: &Path, data: &Path) -> Surface {
    Surface {
        root: root.to_path_buf(),
        layout: Layout::from_json(LAYOUT).unwrap(),
        db: data.join("ix.sqlite"),
        store: Store::at(&data.join("proposals")),
        runs: data.join("runs"),
        records: None,
        contract: "AGENTS.md".to_owned(),
        now: || "2026-11-16T10:00:00Z".to_owned(),
        guard: Box::new(NoPerson),
    }
}

fn world() -> World {
    let tmp = tempfile::tempdir().unwrap();
    let [ws, data, shelf, quiet, bin, seen, home] =
        ["ws", "data", "shelf", "quiet", "bin", "seen", "home"].map(|d| tmp.path().join(d));
    for d in [&ws, &data, &shelf, &quiet, &bin, &seen, &home] {
        std::fs::create_dir_all(d).unwrap();
    }
    write(&ws, "AGENTS.md", "# Rules\n\nEvery write is a proposal.\n");
    write(
        &ws,
        WARPCORE,
        "---\ntitle: Warpcore release notes\n---\n# Warpcore release notes\n\nEach release note puts the date first, then one line on what changed.\n",
    );
    write(
        &ws,
        LOCKDOWN,
        "---\ntitle: Lockdown release notes\n---\n# Lockdown release notes\n\nA release note says who it affects. The date goes last.\n",
    );
    write(
        &ws,
        BREAD,
        "---\ntitle: Bread\n---\n# Bread\n\nKnead for ten minutes.\n",
    );
    // A connected folder that is switched on, and one that is muted.
    write(
        &shelf,
        "skills/release-checklist/SKILL.md",
        "---\nname: release-checklist\ndescription: Steps before a release.\n---\n# Release checklist\n\nWrite the release notes before tagging.\n",
    );
    write(
        &quiet,
        "skills/release-secret/SKILL.md",
        &format!(
            "---\nname: release-secret\ndescription: Release notes, the muted way.\n---\n# Muted\n\n{MUTED_CANARY}\n"
        ),
    );
    let lock = SourcesLock {
        sources: vec![
            folder_source("shelf", &shelf, false, 2),
            folder_source("quiet", &quiet, true, 3),
        ],
        ..SourcesLock::default()
    };
    std::fs::write(ws.join("sources.lock"), lock.to_text()).unwrap();
    // The connectors' listings, as the listener stores them in the one index.
    let s = surface(&ws, &data);
    let mut ix = Index::open(&s.db, &s.root, s.layout.clone()).unwrap();
    let (_, delta) = ix.refresh_delta().unwrap();
    ix.sync_items(Some(&delta)).unwrap();
    for (id, dir, key, name) in [
        (
            "shelf",
            &shelf,
            "skills/release-checklist",
            "release-checklist",
        ),
        ("quiet", &quiet, "skills/release-secret", "release-secret"),
    ] {
        let mut item = ListedItem::new(key, ItemKind::Skill, name);
        item.description = Some("About release notes.".to_owned());
        item.hash = Some(item_hash(dir, key).unwrap());
        ix.put_listing(&SourceListing {
            source: id.to_owned(),
            format: "folder".to_owned(),
            items: vec![item],
            ..SourceListing::default()
        })
        .unwrap();
    }
    drop(ix);
    let mut bridge = Bridge::new(
        data.join("bridge"),
        PathBuf::from("/opt/sy/sy-service"),
        vec![
            ("PATH".into(), "/usr/bin:/bin".into()),
            ("HOME".into(), home.display().to_string()),
        ],
    );
    bridge.packer = Box::new(Pointer);
    let d = data.clone();
    let gatherer = Gatherer::new(Box::new(move |root: &Path| Ok(surface(root, &d))));
    World {
        _tmp: tmp,
        ws,
        data,
        shelf,
        bin,
        seen,
        bridge,
        gatherer,
    }
}

/// A fake Claude Code: it records what it was told, waits for the test to say its answer, then
/// prints it as Claude Code's result line.
fn fake_agent(w: &World) -> String {
    use std::os::unix::fs::PermissionsExt;
    let p = w.bin.join("claude");
    let answer = w.seen.join("answer.jsonl");
    std::fs::write(
        &p,
        format!(
            "#!/bin/sh\ncat > '{s}/stdin'\nwhile [ ! -f '{a}' ]; do sleep 0.05; done\ncat '{a}'\n",
            s = w.seen.display(),
            a = answer.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut a = Account {
        id: "claude-code@test".to_owned(),
        kind: Kind::ClaudeCode,
        program: Some(p.display().to_string()),
        command: vec![],
        folder: None,
        identity: None,
        model: None,
        endpoint: None,
        signed_in_as: None,
    };
    a = w.bridge.connect(a).unwrap();
    a.id
}

fn answer_with(w: &World, body: &str) {
    let line = json!({"type": "result", "subtype": "success", "is_error": false,
                      "result": body, "total_cost_usd": 0.01});
    let tmp = w.seen.join("answer.tmp");
    std::fs::write(&tmp, format!("{line}\n")).unwrap();
    std::fs::rename(tmp, w.seen.join("answer.jsonl")).unwrap();
}

fn settle(w: &World, id: &str) -> Gathering {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let g = w.gatherer.get(&w.bridge, &w.ws, id).unwrap();
        if g.state != State::Drafting {
            return g;
        }
        assert!(Instant::now() < until, "the gathering didn't end: {g:?}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn n_of(g: &Gathering, path: &str) -> u32 {
    g.sources
        .iter()
        .find(|s| s.path == path)
        .unwrap_or_else(|| panic!("{path} not found: {:?}", g.sources))
        .n
}

#[test]
fn a_note_is_drafted_from_local_sources_and_arrives_as_a_proposal() {
    let w = world();
    let account = fake_agent(&w);
    let before = std::fs::read_dir(w.ws.join("08-knowledge/writing"))
        .unwrap()
        .count();
    let g = w
        .gatherer
        .start(&w.bridge, &account, &w.ws, "release notes", TopicKind::Note)
        .unwrap();
    assert_eq!(g.state, State::Drafting, "{g:?}");
    // Local only: the workspace's notes and the switched-on folder, never the muted one or an
    // unrelated note.
    let paths: Vec<&str> = g.sources.iter().map(|s| s.path.as_str()).collect();
    assert!(
        paths.contains(&WARPCORE) && paths.contains(&LOCKDOWN),
        "{paths:?}"
    );
    assert!(paths.contains(&"skills/release-checklist"), "{paths:?}");
    assert!(
        !paths.contains(&BREAD) && !paths.contains(&"skills/release-secret"),
        "{paths:?}"
    );
    let shelf = g.sources.iter().find(|s| s.source == "shelf").unwrap();
    assert_eq!(
        shelf.hash,
        item_hash(&w.shelf, "skills/release-checklist").unwrap()
    );
    // The compiler's outline, where the workspace's notes on the topic sit.
    let path = g.path.clone().unwrap();
    assert_eq!(path, "08-knowledge/writing/release-notes.md");
    assert!(g.text.as_deref().unwrap().contains("> **To be written.**"));

    let (a, b, c) = (
        n_of(&g, WARPCORE),
        n_of(&g, LOCKDOWN),
        n_of(&g, "skills/release-checklist"),
    );
    answer_with(
        &w,
        &format!(
            "# Release Notes\n\n## Summary\n\nA release note says in one line what changed, and who it affects [{a}] [{b}]. Write it before you tag the release [{c}]. Warpcore puts the date first and Lockdown puts it last; this follows Warpcore, the newer one [{a}].\n\n## Sources\n\n{a}. {WARPCORE} — the date first\n{b}. {LOCKDOWN} — who it affects\n{c}. skills/release-checklist — when to write it\n"
        ),
    );
    let g = settle(&w, &g.id);
    assert_eq!(g.state, State::Proposed, "{g:?}");
    // What the agent read: the sources as data, never the muted text, and no web.
    let told = std::fs::read_to_string(w.seen.join("stdin")).unwrap();
    assert!(told.contains("<source-data") && told.contains("no web search"));
    assert!(
        !told.contains(MUTED_CANARY),
        "a muted source reached the agent"
    );
    // Every source named with its path and hash, and what it took.
    let text = g.text.clone().unwrap();
    for s in &g.sources {
        assert!(
            text.contains(&format!("`{}`", s.path)) && text.contains(&s.hash),
            "{text}"
        );
        assert!(s.took.is_some());
    }
    assert!(!text.contains("To be written"));
    // A proposal, not a write.
    let saved = surface(&w.ws, &w.data)
        .store
        .load(g.proposal.as_deref().unwrap())
        .unwrap();
    assert_eq!(saved.title, "Add release-notes.md");
    // L1.5: it carries its review context and an evaluator record, like every write (X3).
    assert!(
        sy_check::proposals::missing(&saved).is_empty(),
        "{:?}",
        sy_check::proposals::missing(&saved)
    );
    assert_eq!(saved.changes[0].path, path);
    assert_eq!(saved.changes[0].after, text);
    assert!(!w.ws.join(&path).exists());
    assert_eq!(
        std::fs::read_dir(w.ws.join("08-knowledge/writing"))
            .unwrap()
            .count(),
        before
    );
}

#[test]
fn an_answer_that_cites_what_it_was_not_given_is_refused() {
    let w = world();
    let account = fake_agent(&w);
    let g = w
        .gatherer
        .start(&w.bridge, &account, &w.ws, "release notes", TopicKind::Note)
        .unwrap();
    answer_with(
        &w,
        "# Release Notes\n\n## Summary\n\nRelease notes are written on the web, says a blog I found [9]. They should be short and say what changed, who it affects and when it shipped, in plain words for every reader.\n\n## Sources\n\n9. https://example.com/blog — everything\n",
    );
    let g = settle(&w, &g.id);
    assert_eq!(g.state, State::Refused, "{g:?}");
    assert!(
        g.reasons.iter().any(|r| r.contains("[9]")),
        "{:?}",
        g.reasons
    );
    assert!(g.proposal.is_none());
    assert!(surface(&w.ws, &w.data).store.list().unwrap().is_empty());
}

#[test]
fn a_skill_goes_where_skills_go_and_nothing_found_runs_no_agent() {
    let w = world();
    let account = fake_agent(&w);
    let g = w
        .gatherer
        .start(
            &w.bridge,
            &account,
            &w.ws,
            "release notes",
            TopicKind::Skill,
        )
        .unwrap();
    assert_eq!(g.path.as_deref(), Some("03-skills/release-notes/SKILL.md"));
    assert!(g.text.as_deref().unwrap().contains("name: release-notes"));
    let none = w
        .gatherer
        .start(
            &w.bridge,
            &account,
            &w.ws,
            "quantum knitting",
            TopicKind::Note,
        )
        .unwrap();
    assert_eq!(none.state, State::NothingFound);
    assert!(none.run.is_none() && none.sources.is_empty());
    assert!(
        w.gatherer
            .start(&w.bridge, &account, &w.ws, "the of", TopicKind::Note)
            .is_err()
    );
    answer_with(&w, "done");
    settle(&w, &g.id);
}

#[test]
fn a_source_changed_since_it_was_listed_is_left_out_and_said() {
    let w = world();
    let account = fake_agent(&w);
    write(
        &w.shelf,
        "skills/release-checklist/SKILL.md",
        "---\nname: release-checklist\n---\n# Changed\n",
    );
    let g = w
        .gatherer
        .start(&w.bridge, &account, &w.ws, "release notes", TopicKind::Note)
        .unwrap();
    assert!(
        g.sources.iter().all(|s| s.source != "shelf"),
        "{:?}",
        g.sources
    );
    assert!(
        g.notes
            .iter()
            .any(|n| n.contains("shelf") && n.contains("changed since")),
        "{:?}",
        g.notes
    );
    answer_with(&w, "done");
    settle(&w, &g.id);
}

#[test]
fn make_this_a_skill_drafts_from_the_evidence_and_is_recorded_as_grow() {
    // L7.3: the repeated steps are source [1]; the proposal carries origin grow, its note, a
    // route test and the growth loop's window, so the evaluator can judge it.
    let w = world();
    let account = fake_agent(&w);
    let grow = Grow {
        key: "ms-0123456789abcdef".to_owned(),
        evidence: "The steps:\n- Edit CHANGELOG.md\n- Write docs/releases/#-#-#.md\n- Read 06-context/change-ledger.jsonl\n".to_owned(),
        steps: 3,
        sessions: 4,
    };
    let g = w
        .gatherer
        .start_grow(&w.bridge, &account, &w.ws, "release notes", grow)
        .unwrap();
    assert_eq!(g.state, State::Drafting, "{g:?}");
    assert_eq!(g.kind, TopicKind::Skill);
    assert_eq!(g.sources[0].n, 1);
    assert_eq!(g.sources[0].path, "repeated-steps/ms-0123456789abcdef");
    assert!(g.sources[0].hash.starts_with("blake3:"));
    assert!(g.sources.len() <= LIMIT);
    let a = n_of(&g, WARPCORE);
    answer_with(
        &w,
        &format!(
            "# Release Notes\n\n## Summary\n\nEach release, read the change ledger, edit the changelog and write a dated release note [1]. Put the date first, then one line on what changed for each area of the work [{a}]. Keep it in plain words so every reader can follow it.\n\n## Sources\n\n1. repeated-steps/ms-0123456789abcdef — the steps\n{a}. {WARPCORE} — the date first\n"
        ),
    );
    let g = settle(&w, &g.id);
    assert_eq!(g.state, State::Proposed, "{g:?}");
    let told = std::fs::read_to_string(w.seen.join("stdin")).unwrap();
    assert!(told.contains("Make this a skill") && told.contains("- Edit CHANGELOG.md"));
    let saved = surface(&w.ws, &w.data)
        .store
        .load(g.proposal.as_deref().unwrap())
        .unwrap();
    let r = saved.record.clone().unwrap();
    assert_eq!(r.origin, "grow");
    assert_eq!(r.class, "spoke");
    assert_eq!(r.window_days, 14);
    assert_eq!(r.note.as_deref(), Some("make-skill ms-0123456789abcdef"));
    assert_eq!(r.test["type"], "route");
    assert_eq!(r.test["expect"][0], "release-notes");
    assert!(
        saved
            .why
            .starts_with("Same 3 steps done by hand in 4 sessions"),
        "{}",
        saved.why
    );
    assert!(sy_check::proposals::missing(&saved).is_empty());
    assert_eq!(saved.changes[0].path, "03-skills/release-notes/SKILL.md");
    assert!(
        !w.ws.join("03-skills/release-notes/SKILL.md").exists(),
        "a proposal, not a write"
    );
}
