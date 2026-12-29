//! Adding a repository offline: what is copied, what is only linked, what waits for a yes, and
//! what its switches do to the items agents get.

use std::sync::Arc;

use sy_index::sources::{Listed, SourceIndex};
use sy_model::sources::Mode;
use sy_model::sources::integration::{Group, Held, Origin, Strength};

use super::*;

struct NoNet;

impl crate::Http for NoNet {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        Err(format!("{url} answered 404"))
    }
}

struct Ws {
    d: tempfile::TempDir,
    cx: Context,
}

const TDD: &str = "---\nname: tdd\ndescription: Test first.\n---\nTest first.\n";
const MIT: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy";
const BARE: &str = "---\nname: bare\ndescription: Has no licence.\n---\nHello.\n";
const CLI: &str = r#"{"name":"@o/cli","version":"1.0.0","license":"MIT","bin":{"o":"x.js"}}"#;

fn ws(files: &[(&str, &str)]) -> Ws {
    let d = tempfile::tempdir().unwrap();
    for (rel, text) in files {
        write(&d.path().join("up"), rel, text);
    }
    std::fs::create_dir_all(d.path().join("ws/skills")).unwrap();
    let cx = Context::new(d.path().join("ws"), d.path().join("cache")).with_http(Arc::new(NoNet));
    Ws { d, cx }
}

fn write(at: &Path, rel: &str, text: &str) {
    let p = at.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

impl Ws {
    fn root(&self) -> std::path::PathBuf {
        self.d.path().join("ws")
    }

    fn what(&self) -> Add {
        Add {
            location: self.d.path().join("up").to_string_lossy().into_owned(),
            ..Add::default()
        }
    }

    fn add(&self, lock: &SourcesLock, what: &Add) -> Result<Added, String> {
        add(&self.root(), &self.cx, lock, None, what, "2026-12-27")
    }
}

/// The lock the proposal writes.
fn lock_of(a: &Added) -> SourcesLock {
    let p = a.proposal.as_ref().expect("a proposal");
    let c = p.changes.iter().find(|c| c.path == FILE).unwrap();
    sy_model::sources::parse(std::str::from_utf8(&c.after).unwrap()).unwrap()
}

fn files(a: &Added) -> Vec<&str> {
    let p = a.proposal.as_ref().expect("a proposal");
    p.changes.iter().map(|c| c.path.as_str()).collect()
}

/// Whether an agent would get each skill, by the source index.
fn live(lock: &SourcesLock, paths: &[&str]) -> Vec<bool> {
    let id = lock.integrations[0].id.clone();
    let listed = |p: &&str| Listed {
        path: (*p).to_owned(),
        kind: sy_model::sources::ItemKind::Skill,
        name: (*p).to_owned(),
        plugin: None,
        category: None,
    };
    let ix = SourceIndex::build(lock, [(id.clone(), paths.iter().map(listed).collect())]);
    paths.iter().map(|p| ix.get(&id, p).unwrap().live).collect()
}

#[test]
fn a_licensed_skill_is_copied_an_unlicensed_one_linked_and_a_tool_only_pinned() {
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/tdd/LICENSE", MIT),
        ("skills/bare/SKILL.md", BARE),
        ("cli/package.json", CLI),
    ]);
    let a = w.add(&SourcesLock::default(), &w.what()).unwrap();
    assert_eq!(
        files(&a),
        ["skills/tdd/LICENSE", "skills/tdd/SKILL.md", FILE]
    );
    let lock = lock_of(&a);
    assert_eq!(lock.version, 3);
    let modes: Vec<_> = lock
        .entries
        .iter()
        .map(|e| (e.item.path.as_str(), e.mode))
        .collect();
    assert_eq!(
        modes,
        [("skills/bare", Mode::Link), ("skills/tdd", Mode::Copy)]
    );
    let i = &lock.integrations[0];
    let tool = i.parts.iter().find(|p| p.kind == PartKind::Tool).unwrap();
    assert_eq!(tool.published.as_deref(), Some("npm:@o/cli"));
    assert_eq!(i.permission(tool), Permission::AskFirst);
    assert_eq!(live(&lock, &["skills/bare", "skills/tdd"]), [true, true]);

    let again = w.add(&lock, &w.what()).unwrap_err();
    assert!(again.contains("already added"), "{again}");
}

#[test]
fn only_picked_parts_reach_an_agent_and_a_new_one_upstream_does_not() {
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/tdd/LICENSE", MIT),
        ("skills/bare/SKILL.md", BARE),
    ]);
    let what = Add {
        parts: Some(vec!["skill-bare".into()]),
        ..w.what()
    };
    let lock = lock_of(&w.add(&SourcesLock::default(), &what).unwrap());
    let paths = ["skills/bare", "skills/tdd", "skills/new"];
    assert_eq!(live(&lock, &paths), [true, false, false]);

    let id = lock.integrations[0].id.clone();
    let off = Settings {
        on: Some(false),
        ..Settings::default()
    };
    let off = set(&lock, &id, &off, &Requests::default()).unwrap().lock;
    assert_eq!(live(&off, &paths), [false; 3]);

    // Its files were never taken, so it goes through the gate first.
    let on: Settings = serde_json::from_value(serde_json::json!({
        "parts": {"skill-tdd": {"on": true}}
    }))
    .unwrap();
    assert!(
        set(&lock, &id, &on, &Requests::default())
            .unwrap_err()
            .starts_with(NEEDS_FILES)
    );
}

#[test]
fn a_taken_place_gets_a_copy_beside_it() {
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    write(&w.root(), "skills/tdd/SKILL.md", "Mine.\n");
    let a = w.add(&SourcesLock::default(), &w.what()).unwrap();
    assert_eq!(
        files(&a),
        ["skills/tdd-up/LICENSE", "skills/tdd-up/SKILL.md", FILE]
    );
}

#[test]
fn a_script_waits_for_a_yes_and_nothing_is_proposed_until_then() {
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/tdd/LICENSE", MIT),
        ("skills/tdd/run.sh", "#!/bin/sh\necho hi\n"),
    ]);
    let a = w.add(&SourcesLock::default(), &w.what()).unwrap();
    assert!(a.proposal.is_none());
    assert_eq!(a.asks[0].part, "skill-tdd");
    let what = Add {
        consent: a.asks.iter().map(|x| x.id.clone()).collect(),
        ..w.what()
    };
    let a = w.add(&SourcesLock::default(), &what).unwrap();
    assert!(files(&a).contains(&"skills/tdd/run.sh"));
}

#[test]
fn something_else_than_what_was_seen_is_refused() {
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    let what = Add {
        commit: Some("0".repeat(40)),
        ..w.what()
    };
    let e = w.add(&SourcesLock::default(), &what).unwrap_err();
    assert!(e.contains("Look again"), "{e}");
    let what = Add {
        parts: Some(vec!["skill-ghost".into()]),
        ..w.what()
    };
    let e = w.add(&SourcesLock::default(), &what).unwrap_err();
    assert!(e.contains("no part skill-ghost"), "{e}");
}

#[test]
fn a_group_permission_covers_its_parts_and_null_follows_the_group_again() {
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/tdd/LICENSE", MIT),
        ("cli/package.json", CLI),
    ]);
    let lock = lock_of(&w.add(&SourcesLock::default(), &w.what()).unwrap());
    let id = lock.integrations[0].id.clone();
    let change = |lock: &SourcesLock, v: serde_json::Value| {
        set(
            lock,
            &id,
            &serde_json::from_value(v).unwrap(),
            &Requests::default(),
        )
        .unwrap()
        .lock
    };
    let tool = |lock: &SourcesLock| {
        let i = &lock.integrations[0];
        let p = i.parts.iter().find(|p| p.kind.group() == Group::Runs);
        (p.unwrap().permission, i.permission(p.unwrap()))
    };
    let part = lock.integrations[0]
        .parts
        .iter()
        .find(|p| p.kind == PartKind::Tool)
        .unwrap()
        .id
        .clone();
    let own =
        |v: serde_json::Value| serde_json::json!({"parts": {part.clone(): {"permission": v}}});
    let one = change(&lock, own("never".into()));
    assert_eq!(tool(&one), (Some(Permission::Never), Permission::Never));
    let back = change(&one, own(serde_json::Value::Null));
    assert_eq!(tool(&back), (None, Permission::AskFirst));
    let all = change(&one, serde_json::json!({"permissions": {"runs": "always"}}));
    assert_eq!(tool(&all), (None, Permission::Always));

    let where_ = serde_json::json!({"projects": ["p_1"], "chats": false, "review": "off"});
    let i = change(&lock, where_).integrations[0].clone();
    assert_eq!(i.projects, Projects::Picked(vec!["p_1".into()]));
    assert_eq!((i.chats, i.review), (false, Review::Off));
    // A project's title isn't an id: the lock can be public.
    let titled = serde_json::from_value(serde_json::json!({"projects": ["Secret plan"]})).unwrap();
    assert!(set(&lock, &id, &titled, &Requests::default()).is_err());
}

/// Adds everything, then writes the proposal's files as applying it would.
fn added(w: &Ws) -> SourcesLock {
    let a = w.add(&SourcesLock::default(), &w.what()).unwrap();
    apply(w, a.proposal.as_ref().unwrap())
}

/// Writes a proposal's files as applying it would, and returns the lock it leaves.
fn apply(w: &Ws, p: &Proposal) -> SourcesLock {
    for c in &p.changes {
        if c.removes {
            std::fs::remove_file(w.root().join(&c.path)).unwrap();
        } else {
            write(&w.root(), &c.path, std::str::from_utf8(&c.after).unwrap());
        }
    }
    sy_write::sources::read(&w.root()).unwrap().unwrap()
}

fn found(w: &Ws, lock: &SourcesLock) -> Vec<update::PartChange> {
    let id = &lock.integrations[0].id;
    update::check(lock, id, &w.cx, "2026-12-28")
        .unwrap()
        .changes
}

fn updated(
    w: &Ws,
    lock: &SourcesLock,
    choices: &[(&str, update::Choice)],
) -> Result<Added, String> {
    let what = update::Update {
        id: lock.integrations[0].id.clone(),
        choices: choices.iter().map(|(p, c)| ((*p).to_owned(), *c)).collect(),
        ..update::Update::default()
    };
    update::update(
        &w.root(),
        &w.cx,
        lock,
        None,
        &what,
        "_archive",
        "2026-12-28",
    )
}

const TDD2: &str = "---\nname: tdd\ndescription: Test first.\n---\nTest first, always.\n";
const APACHE: &str = "Apache License\nVersion 2.0, January 2004\nhttp://www.apache.org/licenses/";

#[test]
fn a_plain_change_updates_and_a_new_part_stays_off() {
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    let lock = added(&w);
    assert_eq!(found(&w, &lock), []);
    let up = w.d.path().join("up");
    write(&up, "skills/tdd/SKILL.md", TDD2);
    write(&up, "cli/package.json", CLI);
    let c = found(&w, &lock);
    let got: Vec<_> = c.iter().map(|c| (c.what, c.decide)).collect();
    assert_eq!(
        got,
        [(update::What::Changed, None), (update::What::New, None)]
    );

    let a = updated(&w, &lock, &[]).unwrap();
    assert!(files(&a).contains(&"skills/tdd/SKILL.md"));
    let new = lock_of(&a);
    let on: Vec<_> = new.integrations[0].parts.iter().map(|p| p.on).collect();
    assert_eq!(on, [true, false]);
    assert_eq!(found(&w, &new), []);
    let last = update::Checked {
        commit: None,
        changes: c,
    };
    let still = |l: &SourcesLock| update::pending(l, &l.integrations[0], &last).len();
    assert_eq!((still(&lock), still(&new)), (2, 0));
}

#[test]
fn a_changed_licence_waits_and_a_fork_is_left_alone_until_asked() {
    use update::{Choice, Decide};
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    let lock = added(&w);
    write(&w.d.path().join("up"), "skills/tdd/LICENSE", APACHE);
    let c = &found(&w, &lock)[0];
    assert_eq!(c.decide, Some(Decide::Licence));
    assert_eq!(
        c.can,
        [
            Choice::Take,
            Choice::Keep,
            Choice::Quarantine,
            Choice::Remove
        ]
    );
    // With no answer nothing changes.
    assert!(updated(&w, &lock, &[]).unwrap().proposal.is_none());

    let kept = lock_of(&updated(&w, &lock, &[("skill-tdd", Choice::Keep)]).unwrap());
    let part = &kept.integrations[0].parts[0];
    assert_eq!(
        (part.kept.as_deref(), part.licence.as_str()),
        (Some("2026-12-28"), "MIT")
    );
    assert_eq!(found(&w, &kept), []);
    let live = lock_of(&updated(&w, &kept, &[("skill-tdd", Choice::Take)]).unwrap());
    let part = &live.integrations[0].parts[0];
    assert_eq!(
        (part.kept.as_deref(), part.licence.as_str()),
        (None, "Apache-2.0")
    );
    assert_eq!(live.entries[0].licence, "Apache-2.0");
}

#[test]
fn a_copy_never_becomes_an_unlicensed_one() {
    use update::Choice;
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    let lock = added(&w);
    std::fs::remove_file(w.d.path().join("up/skills/tdd/LICENSE")).unwrap();
    assert_eq!(
        found(&w, &lock)[0].can,
        [Choice::Keep, Choice::Quarantine, Choice::Remove]
    );
    let e = updated(&w, &lock, &[("skill-tdd", Choice::Take)]).unwrap_err();
    assert!(e.contains("can't be copied"), "{e}");
}

#[test]
fn a_part_that_is_gone_can_be_kept_and_one_left_off_can_be_taken_later() {
    use update::{Choice, Decide};
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/bare/SKILL.md", BARE)]);
    let what = Add {
        parts: Some(vec!["skill-bare".into()]),
        ..w.what()
    };
    let lock = lock_of(&w.add(&SourcesLock::default(), &what).unwrap());
    let later = lock_of(&updated(&w, &lock, &[("skill-tdd", Choice::Take)]).unwrap());
    assert_eq!(later.entries.len(), 2);

    std::fs::remove_dir_all(w.d.path().join("up/skills/bare")).unwrap();
    assert_eq!(found(&w, &lock)[0].decide, Some(Decide::Gone));
    let e = updated(&w, &lock, &[("skill-bare", Choice::Take)]).unwrap_err();
    assert!(e.contains("gone"), "{e}");
}

#[test]
fn removing_takes_its_files_and_leaves_an_edited_copy() {
    let w = ws(&[
        ("LICENSE", MIT),
        ("skills/tdd/SKILL.md", TDD),
        ("skills/bare/SKILL.md", BARE),
    ]);
    let lock = added(&w);
    write(&w.root(), "skills/bare/SKILL.md", "Mine now.\n");
    let id = lock.integrations[0].id.clone();
    let (p, stays) = update::remove(&w.root(), &lock, &id, "_archive", "2026-12-28").unwrap();
    assert_eq!(stays, ["skills/bare"]);
    let gone: Vec<_> = p.changes.iter().filter(|c| c.removes).collect();
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].path, "skills/tdd/SKILL.md");
    let after = &p.changes.iter().find(|c| c.path == FILE).unwrap().after;
    let new = sy_model::sources::parse(std::str::from_utf8(after).unwrap()).unwrap();
    assert!(new.integrations.is_empty() && new.sources.is_empty());
    assert!(new.entries[0].detached.is_some());
}

#[test]
fn a_folder_named_workspace_gets_another_id() {
    let lock = SourcesLock::default();
    let new = crate::new_source(
        &lock,
        SourceKind::GitRepo,
        "/x/workspace",
        None,
        "2026-12-28",
    );
    assert_eq!(new.unwrap().id, "workspace-2");
}

fn held(w: &Ws, lock: &SourcesLock, part: &str, to: Option<Held>) -> Result<SourcesLock, String> {
    let what = hold::Hold {
        id: lock.integrations[0].id.clone(),
        parts: [(part.to_owned(), to)].into(),
    };
    let p = hold::hold(&w.root(), lock, &what, "_archive", "2026-12-28")?;
    Ok(p.map_or_else(|| lock.clone(), |p| apply(w, &p)))
}

#[test]
fn a_quarantined_copy_moves_aside_and_comes_back_as_a_kept_version() {
    let w = ws(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", TDD)]);
    let lock = added(&w);
    let copy = w.root().join("skills/tdd/SKILL.md");
    let bytes = std::fs::read(&copy).unwrap();
    let hash = lock.entries[0].copy_hash.clone().unwrap();
    let on_disk = |p: &str| sy_model::sources::content_hash(&w.root().join(p)).unwrap();
    assert_eq!(on_disk("skills/tdd"), hash);

    let q = held(&w, &lock, "skill-tdd", Some(Held::Quarantined)).unwrap();
    assert!(!copy.exists());
    assert_eq!(on_disk("_archive/quarantined/skills/tdd"), hash);
    assert_eq!(q.entries[0].held, Some(Held::Quarantined));
    assert_eq!(live(&q, &["skills/tdd"]), [false]);
    // Its source moving on, or losing it, asks nothing.
    write(&w.d.path().join("up"), "skills/tdd/SKILL.md", TDD2);
    assert_eq!(found(&w, &q), []);
    let on = serde_json::from_value(serde_json::json!({"parts": {"skill-tdd": {"on": true}}}));
    let e = set(
        &q,
        &q.integrations[0].id,
        &on.unwrap(),
        &Requests::default(),
    )
    .unwrap_err();
    assert!(e.contains("Restore"), "{e}");

    let back = held(&w, &q, "skill-tdd", None).unwrap();
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    assert_eq!(live(&back, &["skills/tdd"]), [true]);
    let kept = back.integrations[0].parts[0].kept.as_deref();
    assert_eq!(kept, Some("2026-12-28"));
}

#[test]
fn a_removed_part_never_comes_back_as_new_and_can_be_taken_again() {
    use update::Choice;
    let w = ws(&[("LICENSE", MIT), ("skills/tdd/SKILL.md", TDD)]);
    let lock = added(&w);
    write(&w.d.path().join("up"), "LICENSE", APACHE);
    let a = updated(&w, &lock, &[("skill-tdd", Choice::Remove)]).unwrap();
    let gone = apply(&w, a.proposal.as_ref().unwrap());
    assert!(!w.root().join("skills/tdd/SKILL.md").exists());
    assert_eq!(gone.entries[0].held, Some(Held::Removed));
    write(&w.d.path().join("up"), "skills/tdd/SKILL.md", TDD2);
    assert_eq!(found(&w, &gone), []);
    assert!(updated(&w, &gone, &[]).unwrap().proposal.is_none());
    let e = held(&w, &gone, "skill-tdd", None).unwrap_err();
    assert!(e.contains("no copy"), "{e}");

    let a = updated(&w, &gone, &[("skill-tdd", Choice::Take)]).unwrap();
    let back = apply(&w, a.proposal.as_ref().unwrap());
    let text = std::fs::read_to_string(w.root().join("skills/tdd/SKILL.md")).unwrap();
    assert!(text.contains("always"));
    assert_eq!((back.entries.len(), back.entries[0].held), (1, None));
}

#[test]
fn removing_an_integration_takes_what_was_quarantined_too() {
    let w = ws(&[
        ("LICENSE", MIT),
        ("skills/tdd/SKILL.md", TDD),
        ("cli/package.json", CLI),
    ]);
    let lock = held(&w, &added(&w), "skill-tdd", Some(Held::Quarantined)).unwrap();
    let tool = |l: &SourcesLock| {
        let parts = &l.integrations[0].parts;
        parts
            .iter()
            .find(|p| p.kind == PartKind::Tool)
            .unwrap()
            .clone()
    };
    let lock = held(&w, &lock, &tool(&lock).id, Some(Held::Removed)).unwrap();
    assert_eq!(tool(&lock).held, Some(Held::Removed));
    let id = lock.integrations[0].id.clone();
    let (p, _) = update::remove(&w.root(), &lock, &id, "_archive", "2026-12-28").unwrap();
    let after = apply(&w, &p);
    assert!(after.entries.is_empty());
    let aside = w.root().join("_archive/quarantined/skills/tdd/SKILL.md");
    assert!(!aside.exists());
}

#[test]
fn a_new_integration_takes_a_name_and_goes_below_the_ones_already_ordered() {
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    let lock = added(&w);
    let i = &lock.integrations[0];
    assert_eq!(lock.stack, [vec![i.id.clone()], vec!["workspace".into()]]);
    assert_eq!(i.names[0].parts, ["skill-tdd"]);
    assert!(i.phrases.is_empty(), "none without a yes");

    let mut two = lock.clone();
    let mut other = two.integrations[0].clone();
    other.id = "other".into();
    two.integrations.push(other);
    two.stack = vec![vec!["workspace".into()], vec![i.id.clone()]];
    join_stack(&mut two, "other");
    assert_eq!(two.stack[2], ["other"]);

    let what = wording::arrange(&lock, &[vec!["workspace".into()]]);
    assert!(what.unwrap_err().contains("leaves out"));
    let below = [vec!["workspace".to_owned()], vec![i.id.clone()]];
    assert_eq!(wording::arrange(&lock, &below).unwrap().lock.stack, below);

    let (p, _) = update::remove(&w.root(), &lock, &i.id, "_archive", "2026-12-28").unwrap();
    let left = p.changes.iter().find(|c| c.path == FILE).unwrap();
    assert!(!String::from_utf8_lossy(&left.after).contains("stack"));
}

#[test]
fn a_phrase_is_tested_once_and_a_changed_one_is_the_persons() {
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("skills/tdd/LICENSE", MIT)]);
    let lock = added(&w);
    let id = lock.integrations[0].id.clone();
    write(
        &w.root(),
        "02-shared-references/skill-routing-cases.jsonl",
        "{\"utterance\": \"fix the failing tests\"}\n{\"utterance\": \"make a chart\"}\n",
    );
    let requests = Requests::read(&w.root());
    let change = |lock: &SourcesLock, v: serde_json::Value| {
        let to = serde_json::from_value(serde_json::json!({ "phrases": v })).unwrap();
        set(lock, &id, &to, &requests).map(|e| e.lock)
    };
    let one = serde_json::json!([
        {"text": "test first", "parts": ["skill-tdd"], "origin": "suggested"},
        {"text": "failing test", "parts": ["skill-tdd"], "origin": "suggested"},
        {"text": "testing", "parts": ["skill-tdd"]},
        {"text": "red green refactor", "stands_for": "Test First"}
    ]);
    let lock = change(&lock, one).unwrap();
    let kept = |l: &SourcesLock| {
        let all = l.integrations[0].phrases.iter();
        all.map(|p| (p.strength, p.origin)).collect::<Vec<_>>()
    };
    assert_eq!(
        kept(&lock),
        [
            (Strength::Strong, Origin::Suggested),
            (Strength::Weak, Origin::Suggested),
            (Strength::Weak, Origin::Person),
            (Strength::Strong, Origin::Person)
        ],
        "a common phrase and a single word are weak"
    );
    let by_hand = serde_json::json!([
        {"text": "test first", "parts": ["skill-tdd"]},
        {"text": "failing test", "parts": ["skill-tdd"], "strength": "strong"}
    ]);
    assert_eq!(
        kept(&change(&lock, by_hand).unwrap()),
        [
            (Strength::Strong, Origin::Suggested),
            (Strength::Strong, Origin::Person)
        ]
    );
    for bad in [
        serde_json::json!([{"text": "for the", "parts": ["skill-tdd"]}]),
        serde_json::json!([{"text": "test first", "parts": []}]),
        serde_json::json!([{"text": "test first", "parts": ["ghost"]}]),
        serde_json::json!([{"text": "red green", "stands_for": "test first"}]),
    ] {
        assert!(change(&lock, bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn a_plain_word_is_a_careful_name() {
    for (name, everyday) in [
        ("Motion", true),
        ("linear", true),
        ("OpenUI", false),
        ("Three.js", false),
        ("Leeward Tools", false),
    ] {
        assert_eq!(wording::everyday(name), everyday, "{name}");
    }
}

#[test]
fn the_repositorys_own_words_are_offered() {
    let skill =
        "---\nname: tdd\ndescription: Use for \"test first\" work, or \"tests\".\n---\nGo.\n";
    let pack =
        r#"{"name":"up","version":"1.0.0","keywords":["red-green-refactor","tdd","Test-First"]}"#;
    let w = ws(&[("skills/tdd/SKILL.md", skill), ("package.json", pack)]);
    let seen = look::look(&w.what().location, None, &w.cx).unwrap();
    let got = wording::offered(&seen, &Requests::default());
    let got: Vec<&str> = got.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(got, ["test first", "red green refactor"]);
}

#[test]
fn each_of_many_skills_is_offered_by_its_name() {
    let skill = |n: &str| format!("---\nname: {n}\ndescription: Does it.\n---\nGo.\n");
    let (a, b) = (skill("frontend-design"), skill("pdf"));
    let w = ws(&[
        ("skills/frontend-design/SKILL.md", &a),
        ("skills/pdf/SKILL.md", &b),
    ]);
    let seen = look::look(&w.what().location, None, &w.cx).unwrap();
    let got = wording::offered(&seen, &Requests::default());
    let got: Vec<_> = got
        .iter()
        .map(|p| (p.text.as_str(), p.strength, p.parts.len()))
        .collect();
    assert_eq!(
        got,
        [
            ("frontend design", Strength::Strong, 1),
            ("pdf", Strength::Weak, 1)
        ]
    );
}

#[test]
fn a_flagged_skill_is_left_out_until_the_person_adds_it_anyway() {
    let odd = "---\nname: odd\n---\nDo\u{200b} this.\n";
    let trap = "---\nname: trap\n---\nDo\u{E0041} this.\n";
    let w = ws(&[
        ("skills/tdd/SKILL.md", TDD),
        ("skills/odd/SKILL.md", odd),
        ("skills/trap/SKILL.md", trap),
        ("LICENSE", MIT),
    ]);
    let seen = look::look(&w.what().location, None, &w.cx).unwrap();
    let id = |n: &str| seen.parts.iter().find(|p| p.name == n).unwrap().id.clone();
    let none = SourcesLock::default();

    let a = w.add(&none, &w.what()).unwrap();
    assert!(files(&a).contains(&"skills/tdd/SKILL.md"));
    assert!(
        !files(&a)
            .iter()
            .any(|f| f.contains("odd") || f.contains("trap"))
    );

    let mut what = Add {
        parts: Some(vec![id("odd")]),
        ..w.what()
    };
    let no = w.add(&none, &what).unwrap_err();
    assert!(no.contains("left out"), "{no}");
    what.consent = vec![look::Part::anyway(&id("odd"))];
    let a = w.add(&none, &what).unwrap();
    assert!(files(&a).contains(&"skills/odd/SKILL.md"));

    // No yes lets in text made to hide instructions.
    let what = Add {
        parts: Some(vec![id("trap")]),
        consent: vec![look::Part::anyway(&id("trap"))],
        ..w.what()
    };
    assert!(w.add(&none, &what).is_err());
}

#[test]
fn a_new_version_with_hidden_text_is_not_offered_or_taken() {
    let w = ws(&[("skills/tdd/SKILL.md", TDD), ("LICENSE", MIT)]);
    let lock = added(&w);
    let up = w.d.path().join("up");
    write(
        &up,
        "skills/tdd/SKILL.md",
        &format!("{TDD}Do\u{200b} it.\n"),
    );
    write(
        &up,
        "skills/new/SKILL.md",
        "---\nname: new\n---\nA\u{200b}b.\n",
    );
    assert_eq!(found(&w, &lock), []);
    let part = lock.integrations[0].parts[0].id.clone();
    let no = updated(&w, &lock, &[(&part, update::Choice::Take)]).unwrap_err();
    assert!(no.contains("hidden text"), "{no}");
    // Fixed upstream, it is offered again.
    write(&up, "skills/tdd/SKILL.md", TDD2);
    assert_eq!(found(&w, &lock).len(), 1);
}
