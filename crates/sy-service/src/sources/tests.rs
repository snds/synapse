use super::*;

const REVIEW: &str = "---\nname: review\ndescription: Review a pull request for correctness, tests and naming before merging it.\ntriggers: [review a pull request, code review, check this diff]\n---\n# Review\n\nRead the whole diff before commenting on any line.\nCheck every changed function has a test that covers it.\nName each problem with the file and the line it is on.\nSay what to change, not only what is wrong.\nApprove only when every comment is answered.\n";

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

struct Fixture {
    _tmp: tempfile::TempDir,
    ws: PathBuf,
    team: PathBuf,
    ix: Mutex<Index>,
    store: Store,
    paths: Paths,
}

impl Fixture {
    fn new() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let ws = tmp.path().join("ws");
        write(&ws, "skills/review/SKILL.md", REVIEW);
        let team = tmp.path().join("team");
        write(&team, "skills/review/SKILL.md", REVIEW);
        write(
            &team,
            "skills/release/SKILL.md",
            "---\nname: release\ndescription: Cut a release and write its notes.\n---\n# Release\n\nTag the commit.\n",
        );
        let (dialect, _) = sy_index::Dialects::builtin().detect(&ws);
        let mut ix = Index::open_in_memory(&ws, dialect).unwrap();
        ix.refresh().unwrap();
        ix.sync_items(None).unwrap();
        let paths = Paths {
            cache: tmp.path().join("cache"),
            state: tmp.path().join("data/listener/ws.json"),
            overlaps: tmp.path().join("data/overlap/ws.json"),
            device: tmp.path().join("device"),
        };
        std::fs::create_dir_all(&paths.cache).unwrap();
        Fixture {
            store: Store::at(&tmp.path().join("proposals")),
            ws,
            team,
            ix: Mutex::new(ix),
            paths,
            _tmp: tmp,
        }
    }

    fn call(&self, m: &str, p: Value) -> Result<Value, String> {
        call(&self.ix, Some(&self.store), &self.paths, m, &p)
    }

    /// Writes the lock as a person's applied proposal would.
    fn set_lock(&self, lock: &SourcesLock) {
        std::fs::write(self.ws.join("sources.lock"), lock.sorted().to_text()).unwrap();
    }

    /// Connects the team folder, as applying `sources_connect`'s proposal does, and lists it.
    fn connected(&self) -> SourcesLock {
        let mut base = SourcesLock::default();
        base.sources
            .push(source_for(&base, "workspace", SourceKind::Workspace).unwrap());
        base.sources[0].rank = 1;
        let (lock, _) = sy_source::connect(
            &base,
            SourceKind::GitRepo,
            &self.team.to_string_lossy(),
            None,
            "2026-11-16",
        )
        .unwrap();
        self.set_lock(&lock);
        self.call("sources_refresh", json!({})).unwrap();
        lock
    }

    fn saved(&self) -> usize {
        self.store.list().unwrap().len()
    }
}

#[test]
fn sy_21_detects_lists_and_connects_muted_without_writing_the_workspace() {
    let f = Fixture::new();
    let loc = f.team.to_string_lossy().into_owned();
    let d = f
        .call("sources_detect", json!({ "location": loc }))
        .unwrap();
    assert_eq!(d["kind"], "git-repo");
    assert_eq!(d["id"], "team");
    assert_eq!(d["listing"]["items"].as_array().unwrap().len(), 2);

    let c = f
        .call("sources_connect", json!({ "location": loc }))
        .unwrap();
    assert_eq!(c["source"], "team");
    assert_eq!(c["proposal"]["files"], json!(["sources.lock"]));
    assert!(c["proposal"]["title"].as_str().unwrap().contains("muted"));
    assert!(
        c["proposal"]["diff"]
            .as_str()
            .unwrap()
            .contains("\"muted\": true")
    );
    assert!(
        !f.ws.join("sources.lock").exists(),
        "connecting is a proposal: nothing is written"
    );

    // Once connected, the same location says so instead of listing again.
    f.connected();
    let again = f
        .call("sources_detect", json!({ "location": loc }))
        .unwrap();
    assert_eq!(again["id"], Value::Null);
    assert!(
        again["error"]
            .as_str()
            .unwrap()
            .contains("already connected")
    );
}

#[test]
fn ls3_a_muted_sources_items_are_listed_with_switches_and_never_live() {
    let f = Fixture::new();
    f.connected();
    let v = f.call("sources_list", json!({})).unwrap();
    let team = v["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["source"]["id"] == "team")
        .cloned()
        .unwrap();
    assert_eq!(team["source"]["muted"], true);
    assert_eq!(team["source"]["items"], 2);
    assert_eq!(team["source"]["live"], 0);
    assert_eq!(team["every"], "P1D");
    assert_eq!(team["kinds"][0]["kind"], "skill");
    assert_eq!(team["kinds"][0]["muted"], 2);
    let skills = f.call("sources_items", json!({"kind": "skill"})).unwrap();
    assert_eq!(skills.as_array().unwrap().len(), 3, "{skills}");
    let l = list(&f.ix, &f.paths).unwrap();
    assert_eq!(l.unread, 0);

    let d = f
        .call("sources_source", json!({ "source": "team" }))
        .unwrap();
    let items = d["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for i in items {
        assert_eq!(i["state"], "muted", "{i}");
        assert_eq!(i["live"], false, "{i}");
    }
    assert!(
        f.call("sources_source", json!({ "source": "nope" }))
            .is_err()
    );
}

#[test]
fn every_lock_change_is_a_proposal_and_the_lock_stays_as_it_was() {
    let f = Fixture::new();
    let lock = f.connected();
    let before = std::fs::read(f.ws.join("sources.lock")).unwrap();

    let s = f
        .call(
            "sources_switch",
            json!({"source": "team", "set": "off", "item": "skills/release"}),
        )
        .unwrap();
    assert!(
        s["proposal"]["diff"]
            .as_str()
            .unwrap()
            .contains("skills/release")
    );
    let m = f
        .call("sources_mute", json!({"source": "team", "muted": false}))
        .unwrap();
    assert!(m["proposal"]["title"].is_string());
    let o = f
        .call(
            "sources_order",
            json!({"kind": "skill", "ids": ["team", "workspace"]}),
        )
        .unwrap();
    assert!(o["proposal"]["id"].is_string(), "{o}");
    let l = f
        .call("sources_listen", json!({"source": "team", "every": "PT6H"}))
        .unwrap();
    assert!(l["proposal"]["diff"].as_str().unwrap().contains("PT6H"));
    // Muting what is already muted changes nothing, so nothing is saved.
    let same = f
        .call("sources_mute", json!({"source": "team", "muted": true}))
        .unwrap();
    assert_eq!(same["proposal"], Value::Null);

    assert_eq!(f.saved(), 4);
    assert_eq!(std::fs::read(f.ws.join("sources.lock")).unwrap(), before);
    // Each carries its review context and an owner-judged record (L1.5, X3).
    for p in f.store.list().unwrap() {
        let r = p.record.expect("a record");
        assert_eq!(r.class, "preference");
        assert_eq!(r.test, json!({"type": "none"}));
        assert!(p.review.is_some());
    }
    assert!(
        f.call("sources_switch", json!({"source": "team", "set": "maybe"}))
            .is_err()
    );
    let _ = lock;
}

#[test]
fn sy_25_the_inbox_reads_newest_first_and_marks_read_outside_the_workspace() {
    let f = Fixture::new();
    f.connected();
    let entry = |id: &str, at: &str| Entry {
        id: id.to_owned(),
        source: "team".to_owned(),
        at: at.to_owned(),
        muted: true,
        from: listen::Point::default(),
        to: listen::Point::default(),
        changes: vec![listen::ItemChange {
            path: "skills/release".to_owned(),
            kind: ItemKind::Skill,
            name: "release".to_owned(),
            how: listen::How::Changed,
            adopted: false,
            before: None,
            after: None,
            proposal: None,
            gate: None,
        }],
        read: false,
    };
    listen::State::with(&f.paths.state, |s| {
        s.inbox.push(entry("a", "2026-11-15T09:00:00Z"));
        s.inbox.push(entry("b", "2026-11-16T09:00:00Z"));
    })
    .unwrap();

    let i = f.call("sources_inbox", json!({})).unwrap();
    assert_eq!(i["entries"][0]["id"], "b");
    assert_eq!(i["unread"], 2);
    let d = f
        .call("sources_source", json!({ "source": "team" }))
        .unwrap();
    assert_eq!(d["row"]["updates"], 2);
    assert_eq!(d["inbox"][0]["id"], "b");

    f.call("sources_inbox_read", json!({"ids": ["a"]})).unwrap();
    assert_eq!(f.call("sources_inbox", json!({})).unwrap()["unread"], 1);
    assert!(!f.ws.join("sources.lock").to_string_lossy().is_empty());
    assert!(f.call("sources_inbox_read", json!({})).is_err());

    // The file the inbox shows is read where the listing left it.
    let t = f
        .call(
            "sources_file",
            json!({"source": "team", "item": "skills/release"}),
        )
        .unwrap();
    assert_eq!(t["path"], "skills/release/SKILL.md");
    assert!(t["text"].as_str().unwrap().contains("Tag the commit"));
}

#[test]
fn sy_24_overlaps_are_found_kept_first_as_a_proposal_and_remembered() {
    let f = Fixture::new();
    f.connected();
    let run = f.call("sources_overlaps_run", json!({})).unwrap();
    let clusters = run["report"]["clusters"].as_array().unwrap();
    assert_eq!(clusters.len(), 1, "{run}");
    let o = &clusters[0]["overlap"];
    assert_eq!(o["state"], "open");
    let id = o["id"].as_str().unwrap().to_owned();
    let members: Vec<&str> = o["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["item"]["source"].as_str().unwrap())
        .collect();
    assert_eq!(members, ["workspace", "team"], "the workspace ranks first");
    assert_eq!(list(&f.ix, &f.paths).unwrap().overlaps_open, 1);

    let k = f.call("sources_keep_first", json!({ "id": id })).unwrap();
    let diff = k["proposal"]["diff"].as_str().unwrap();
    assert!(diff.contains("prefer"), "{diff}");
    assert!(diff.contains("skills/review"), "{diff}");

    // The decision sticks: the stored record and a fresh run both say proposed.
    let stored = f.call("sources_overlaps", json!({})).unwrap();
    assert_eq!(
        stored["report"]["clusters"][0]["overlap"]["state"],
        "proposed"
    );
    let again = f.call("sources_overlaps_run", json!({})).unwrap();
    assert_eq!(
        again["report"]["clusters"][0]["overlap"]["state"],
        "proposed"
    );
    assert_eq!(
        again["report"]["clusters"][0]["overlap"]["proposal"],
        k["proposal"]["id"]
    );
    assert_eq!(list(&f.ix, &f.paths).unwrap().overlaps_open, 0);
    assert!(
        f.call("sources_keep_first", json!({"id": "ov-none"}))
            .is_err()
    );
}

#[test]
fn drift_actions_need_an_adopted_item() {
    let f = Fixture::new();
    f.connected();
    let e = f
        .call(
            "sources_drift_keep",
            json!({"source": "team", "item": "skills/review"}),
        )
        .unwrap_err();
    assert!(!e.is_empty());
    assert_eq!(f.saved(), 0);
}

#[test]
fn unknown_methods_are_refused() {
    let f = Fixture::new();
    assert!(f.call("sources_nope", json!({})).is_err());
}

#[test]
fn lifecycle_steps_are_proposals_and_forget_needs_the_typed_name() {
    let f = Fixture::new();
    let mut lock = f.connected();
    lock.entries.push(sy_model::sources::LockEntry {
        item: ItemRef {
            source: "team".to_owned(),
            path: "skills/review".to_owned(),
            kind: Some(ItemKind::Skill),
            name: Some("review".to_owned()),
        },
        kind: ItemKind::Skill,
        commit: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
        version: None,
        hash: sy_model::sources::content_hash(&f.ws.join("skills/review")).unwrap(),
        licence: "MIT".to_owned(),
        adopted: "2026-12-01".to_owned(),
        mode: Mode::Copy,
        path: Some("skills/review".to_owned()),
        combined_from: None,
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    });
    f.set_lock(&lock);
    let before = std::fs::read(f.ws.join("sources.lock")).unwrap();
    let item = json!({"source": "team", "item": "skills/review"});

    let p = f.call("sources_park", item.clone()).unwrap();
    assert_eq!(p["proposal"]["title"], "Park review");
    let a = f.call("sources_archive", item.clone()).unwrap();
    assert!(
        a["proposal"]["diff"]
            .as_str()
            .unwrap()
            .contains("_archive/skills/review/SKILL.md")
    );
    let d = f.call("sources_delete", item.clone()).unwrap();
    assert_eq!(d["proposal"]["title"], "Delete review");
    assert_eq!(f.saved(), 3);
    // Nothing was written: each is only saved for review.
    assert_eq!(std::fs::read(f.ws.join("sources.lock")).unwrap(), before);
    assert!(f.ws.join("skills/review/SKILL.md").exists());

    // Forget refuses an item that isn't a tombstone, and a wrong name.
    assert!(
        f.call(
            "sources_forget",
            json!({"source": "team", "item": "skills/review", "name": "review"})
        )
        .unwrap_err()
        .contains("is active")
    );
    assert!(
        f.call("sources_forget", item).is_err(),
        "the name is required"
    );
}

#[test]
fn disconnect_is_one_proposal_and_writes_nothing_until_applied() {
    let f = Fixture::new();
    f.connected();
    let ask = f
        .call("sources_disconnect_ask", json!({"source": "team"}))
        .unwrap();
    assert_eq!(ask["copied"], json!([]));
    let before = std::fs::read(f.ws.join("sources.lock")).unwrap();
    let d = f
        .call("sources_disconnect", json!({"source": "team"}))
        .unwrap();
    assert_eq!(d["proposal"]["title"], "Disconnect team");
    assert_eq!(f.saved(), 1);
    assert_eq!(std::fs::read(f.ws.join("sources.lock")).unwrap(), before);
    assert!(
        f.call(
            "sources_disconnect",
            json!({"source": "team", "linked": "drop"})
        )
        .is_err()
    );
}

#[test]
fn export_names_bad_formats_and_writes_nothing_until_applied() {
    let f = Fixture::new();
    f.connected();
    let e = f.call("sources_export", json!({})).unwrap();
    // A fresh connection has adopted nothing, so there is nothing to list.
    assert!(e["proposal"].is_null());
    assert!(!f.ws.join("skills-lock.json").exists());
    assert!(
        f.call("sources_export", json!({"formats": ["zip"]}))
            .unwrap_err()
            .contains("isn't skills-lock")
    );
    assert!(
        f.call("sources_export", json!({"formats": ["apm"]}))
            .is_ok()
    );
}

#[test]
fn scan_is_a_proposal_and_names_items_with_no_origin() {
    let f = Fixture::new();
    f.connected();
    let before = std::fs::read(f.ws.join("sources.lock")).unwrap();
    let s = f.call("sources_scan", json!({"claude": false})).unwrap();
    assert!(s["unknown"].is_array());
    assert!(s["found"].as_array().unwrap().is_empty());
    assert_eq!(std::fs::read(f.ws.join("sources.lock")).unwrap(), before);
}

#[test]
fn the_engines_read_methods_answer_here_in_the_same_shape() {
    let f = Fixture::new();
    f.connected();
    let lock = f.call("sources_lock", json!({})).unwrap();
    assert_eq!(lock["sources"][0]["id"], "team");
    assert!(lock["entries"].is_array());
    assert!(f.call("sources_drift", json!({})).unwrap()["drift"].is_array());
}
