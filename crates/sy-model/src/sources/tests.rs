use super::migrate::{ClaudePlugins, from_claude_plugins, slug};
use super::*;
use serde_json::json;

fn repo() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// A lock with every optional field used, in its written form.
const CANONICAL: &str = r#"{
  "version": 1,
  "sources": [
    {
      "id": "my-vault",
      "kind": "workspace",
      "location": ".",
      "enabled": true,
      "muted": false,
      "rank": 1
    },
    {
      "id": "obra-superpowers",
      "kind": "plugin-marketplace",
      "location": "obra/superpowers",
      "ref": "main",
      "enabled": true,
      "muted": true,
      "rank": 3,
      "rank_by_kind": {
        "skill": 2
      },
      "categories": {
        "collaboration": false,
        "testing": true
      },
      "items": {
        "skills/brainstorming": true,
        "skills/using-git-worktrees": false
      },
      "listener": {
        "every": "P1D",
        "last_checked": "2026-11-16T07:00:00Z"
      },
      "connected": "2026-11-16",
      "note": "Muted until adopted"
    }
  ],
  "entries": [
    {
      "item": {
        "source": "anthropics-skills",
        "path": "skills/figma-use",
        "kind": "skill",
        "name": "figma-use"
      },
      "kind": "skill",
      "commit": "c007d5f0adf72a494a692739029ddd45c9d8a356",
      "hash": "sha256:915310c893fd983ed2a37baabadf583cd7df0eb66f0849eaa9d5af7dbbd10741",
      "licence": "Apache-2.0",
      "adopted": "2026-11-16",
      "mode": "copy",
      "path": "03-skills/figma-use",
      "change": "adopt-figma-use"
    },
    {
      "item": {
        "source": "mcp-registry",
        "path": "io.github.example/notes-server"
      },
      "kind": "mcp-server",
      "version": "1.4.2",
      "hash": "sha256:3c9909ef9da6854a0a57409a8ddf2fc9c222899aaf515e533f0f261b2203d21a",
      "licence": "NONE",
      "adopted": "2026-11-16",
      "mode": "link",
      "combined_from": [
        {
          "source": "a",
          "path": "x"
        },
        {
          "source": "b",
          "path": "y"
        }
      ]
    }
  ]
}
"#;

#[test]
fn a_written_lock_reads_and_writes_back_byte_for_byte() {
    let lock = parse(CANONICAL).unwrap();
    assert_eq!(lock.sources.len(), 2);
    assert_eq!(lock.entries.len(), 2);
    assert_eq!(lock.to_text(), CANONICAL);
}

#[test]
fn the_writer_sorts_so_order_never_shows_in_a_diff() {
    let mut lock = parse(CANONICAL).unwrap();
    lock.sources.reverse();
    lock.entries.reverse();
    assert_eq!(lock.to_text(), CANONICAL);
    assert_eq!(parse(&lock.to_text()).unwrap(), lock.sorted());
}

#[test]
fn the_schema_examples_read() {
    let text = std::fs::read_to_string(repo().join("schemas/v1/examples/sources-lock.valid.json"))
        .unwrap();
    parse(&text).unwrap();
}

fn problems(text: &str) -> Vec<String> {
    parse(text).unwrap_err().problems
}

#[test]
fn errors_name_the_failing_record() {
    let mut v: Value = serde_json::from_str(CANONICAL).unwrap();
    v["sources"][1]["muted"] = json!("yes");
    v["entries"][0].as_object_mut().unwrap().remove("hash");
    let p = problems(&v.to_string());
    assert!(
        p.iter()
            .any(|e| e.starts_with("source 2 (obra-superpowers): /muted")),
        "{p:?}"
    );
    assert!(
        p.iter().any(
            |e| e.starts_with("entry 1 (anthropics-skills/skills/figma-use)") && e.contains("hash")
        ),
        "{p:?}"
    );
    // Record errors aren't repeated at the file level.
    assert_eq!(p.len(), 2, "{p:?}");
}

#[test]
fn invalid_locks_are_refused() {
    let base: Value = serde_json::from_str(CANONICAL).unwrap();
    type Edit = Box<dyn Fn(&mut Value)>;
    let cases: Vec<(&str, Edit)> = vec![
        ("not JSON", Box::new(|_| {})),
        (
            "the file",
            Box::new(|v| {
                v.as_object_mut().unwrap().remove("version");
            }),
        ),
        ("the file", Box::new(|v| v["version"] = json!(3))),
        (
            "entry 1",
            Box::new(|v| v["entries"][0]["state"] = json!("parked")),
        ),
        ("the file", Box::new(|v| v["extra"] = json!(true))),
        (
            "source 1 (my-vault)",
            Box::new(|v| v["sources"][0]["kind"] = json!("ftp")),
        ),
        (
            "source 1 (my-vault)",
            Box::new(|v| v["sources"][0]["rank"] = json!(0)),
        ),
        (
            "source 2 (my-vault)",
            Box::new(|v| v["sources"][1]["id"] = json!("my-vault")),
        ),
        (
            "entry 1",
            Box::new(|v| v["entries"][0]["hash"] = json!("md5:abc")),
        ),
        (
            "entry 1",
            Box::new(|v| {
                let e = v["entries"][0].as_object_mut().unwrap();
                e.remove("commit");
            }),
        ),
        (
            "entry 1",
            Box::new(|v| {
                v["entries"][0].as_object_mut().unwrap().remove("path");
            }),
        ),
        (
            "entry 2 (anthropics-skills/skills/figma-use)",
            Box::new(|v| v["entries"][1]["item"] = v["entries"][0]["item"].clone()),
        ),
    ];
    for (i, (want, edit)) in cases.iter().enumerate() {
        let text = if i == 0 {
            "{ nope".to_owned()
        } else {
            let mut v = base.clone();
            edit(&mut v);
            v.to_string()
        };
        let err = parse(&text).unwrap_err();
        assert!(
            err.problems.iter().any(|p| p.starts_with(want)),
            "case {i}: wanted a problem starting {want:?}, got {:?}",
            err.problems
        );
        assert!(err.to_string().starts_with("sources.lock isn't valid:"));
    }
}

#[test]
fn a_changed_copy_is_detectable_by_its_hash() {
    let d = tempfile::tempdir().unwrap();
    let skill = d.path().join("03-skills/figma-use");
    std::fs::create_dir_all(skill.join("refs")).unwrap();
    std::fs::write(skill.join("SKILL.md"), "# Figma use\n").unwrap();
    std::fs::write(skill.join("refs/a.md"), "a\n").unwrap();
    let hash = content_hash(&skill).unwrap();
    assert!(hash.starts_with("sha256:") && hash.len() == 71, "{hash}");
    let mut lock = parse(CANONICAL).unwrap();
    let entry = &mut lock.entries[0];
    entry.hash = hash.clone();
    assert_eq!(entry.check(d.path()).unwrap(), HashCheck::Matches);

    // A hand edit is drift.
    std::fs::write(skill.join("refs/a.md"), "a, edited\n").unwrap();
    match entry.check(d.path()).unwrap() {
        HashCheck::Differs { found } => assert_ne!(found, hash),
        other => panic!("expected Differs, got {other:?}"),
    }
    // A file that moves within the item changes the hash too.
    std::fs::write(skill.join("refs/a.md"), "a\n").unwrap();
    assert_eq!(entry.check(d.path()).unwrap(), HashCheck::Matches);
    std::fs::rename(skill.join("refs/a.md"), skill.join("refs/b.md")).unwrap();
    assert!(matches!(
        entry.check(d.path()).unwrap(),
        HashCheck::Differs { .. }
    ));

    std::fs::remove_dir_all(&skill).unwrap();
    assert_eq!(entry.check(d.path()).unwrap(), HashCheck::Missing);
    assert_eq!(
        lock.entries[1].check(d.path()).unwrap(),
        HashCheck::NotACopy
    );
}

#[test]
fn a_single_file_hashes_like_shasum() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("x");
    std::fs::write(&f, "abc").unwrap();
    assert_eq!(
        content_hash(&f).unwrap(),
        "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[cfg(unix)]
#[test]
fn a_symlink_in_an_item_is_refused() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("item")).unwrap();
    std::os::unix::fs::symlink("/etc/hosts", d.path().join("item/link")).unwrap();
    assert!(content_hash(&d.path().join("item")).is_err());
}

#[test]
fn a_path_out_of_the_workspace_is_refused() {
    let mut lock = parse(CANONICAL).unwrap();
    lock.entries[0].path = Some("../outside".to_owned());
    assert!(lock.entries[0].check(Path::new("/tmp")).is_err());
}

fn settings() -> ClaudePlugins {
    ClaudePlugins::from_files(
        Some(&json!({
            "enabledPlugins": {
                "build123d@vibecad": true,
                "render-glb@vibecad": false,
                "claude-mem@thedotmack": false,
                "figma@claude-plugins-official": true,
                "lonely@nowhere": true,
                "noat": true
            },
            "extraKnownMarketplaces": {
                "vibecad": {"source": {"source": "git", "url": "https://github.com/rawwerks/VibeCAD.git"}},
                "Adobe Skills": {"source": {"source": "github", "repo": "adobe/skills", "ref": "v2"}}
            },
            "permissions": {"allow": []}
        })),
        Some(&json!({
            "claude-plugins-official": {
                "source": {"source": "github", "repo": "anthropics/claude-plugins-official"},
                "installLocation": "/x", "lastUpdated": "2026-11-16T15:17:41.707Z"
            },
            "thedotmack": {
                "source": {"source": "github", "repo": "thedotmack/claude-mem"},
                "autoUpdate": true
            },
            "local": {"source": {"source": "directory", "path": "/Users/me/plugins"}}
        })),
    )
}

#[test]
fn the_migration_follows_its_rules() {
    let (lock, report) = from_claude_plugins(None, &settings(), "2026-11-16");
    let text = lock.to_text();
    parse(&text).unwrap();
    let s = |id: &str| lock.source(id).unwrap_or_else(|| panic!("no {id}: {text}"));

    // The workspace comes first.
    assert_eq!(s("workspace").kind, SourceKind::Workspace);
    assert_eq!(s("workspace").rank, 1);
    assert!(!s("workspace").muted);

    // Used marketplaces are unmuted; the rest are muted.
    assert!(!s("vibecad").muted);
    assert!(!s("claude-plugins-official").muted);
    assert!(!s("nowhere").muted);
    assert!(s("thedotmack").muted, "only switched-off plugins");
    assert!(s("adobe-skills").muted, "no plugins at all");
    assert!(s("local").muted);

    // Used before unused, then by id.
    let order: Vec<&str> = {
        let mut v: Vec<&Source> = lock.sources.iter().collect();
        v.sort_by_key(|s| s.rank);
        v.iter().map(|s| s.id.as_str()).collect()
    };
    assert_eq!(
        order,
        [
            "workspace",
            "claude-plugins-official",
            "nowhere",
            "vibecad",
            "adobe-skills",
            "local",
            "thedotmack"
        ]
    );

    // Locations and refs.
    assert_eq!(
        s("vibecad").location,
        "https://github.com/rawwerks/VibeCAD.git"
    );
    assert_eq!(s("adobe-skills").location, "adobe/skills");
    assert_eq!(s("adobe-skills").git_ref.as_deref(), Some("v2"));
    assert_eq!(s("local").location, "/Users/me/plugins");
    assert_eq!(s("nowhere").location, "nowhere");
    assert!(
        s("nowhere")
            .note
            .as_deref()
            .unwrap()
            .contains("wasn't recorded")
    );
    assert!(lock.sources.iter().all(|s| s.enabled));
    assert!(
        lock.sources
            .iter()
            .all(|s| s.connected.as_deref() == Some("2026-11-16"))
    );

    // The one plugin with no marketplace is named, not dropped.
    assert!(
        report.notes.iter().any(|n| n.contains("noat")),
        "{report:?}"
    );
    assert_eq!(report.added.len(), 7);
}

#[test]
fn the_migration_loses_nothing() {
    let input = settings();
    let (lock, report) = from_claude_plugins(None, &input, "2026-11-16");
    // Every plugin switch is in the lock, with its value, or named in the report.
    for (key, v) in &input.enabled {
        let placed = key.rsplit_once('@').is_some_and(|(plugin, market)| {
            lock.sources.iter().any(|s| {
                s.items.as_ref().and_then(|i| i.get(plugin)) == v.as_bool().as_ref()
                    && s.id == slug(market)
            })
        });
        let named = report.notes.iter().any(|n| n.contains(key.as_str()));
        assert!(placed || named, "{key} was lost");
    }
    // Every marketplace is a source.
    for (name, src) in &input.marketplaces {
        let loc = ["repo", "url", "path"]
            .iter()
            .find_map(|k| src.get(*k).and_then(Value::as_str))
            .unwrap();
        assert!(
            lock.sources.iter().any(|s| s.location == loc),
            "{name} was lost"
        );
    }
}

#[test]
fn the_migration_is_idempotent_and_keeps_the_persons_choices() {
    let input = settings();
    let (first, _) = from_claude_plugins(None, &input, "2026-11-16");
    let (second, report) = from_claude_plugins(Some(&first), &input, "2026-12-01");
    assert_eq!(second.to_text(), first.to_text());
    assert!(report.added.is_empty() && report.updated.is_empty());

    // The person unmutes a source, flips a switch and reorders; a later run keeps all of it,
    // adds only the new plugin, and says where the lock and Claude Code differ.
    let mut edited = first.clone();
    for s in &mut edited.sources {
        if s.id == "thedotmack" {
            s.muted = false;
            s.rank = 2;
        }
        if s.id == "vibecad" {
            s.items.as_mut().unwrap().insert("build123d".into(), false);
        }
    }
    let mut later = input.clone();
    later
        .enabled
        .insert("gltf-transform@vibecad".into(), json!(true));
    let (third, report) = from_claude_plugins(Some(&edited), &later, "2026-12-01");
    let tdm = third.source("thedotmack").unwrap();
    assert!(!tdm.muted);
    assert_eq!(tdm.rank, 2);
    let vib = third.source("vibecad").unwrap().items.as_ref().unwrap();
    assert_eq!(vib.get("build123d"), Some(&false));
    assert_eq!(vib.get("gltf-transform"), Some(&true));
    assert_eq!(report.updated, ["vibecad"]);
    assert!(report.notes.iter().any(|n| n.contains("kept")));
    let (fourth, _) = from_claude_plugins(Some(&third), &later, "2027-01-01");
    assert_eq!(fourth.to_text(), third.to_text());
}

#[test]
fn two_names_for_one_marketplace_stay_one_source() {
    let input = ClaudePlugins::from_files(
        Some(&json!({
            "enabledPlugins": {"a@one": true, "b@two": false},
            "extraKnownMarketplaces": {
                "one": {"source": {"source": "github", "repo": "o/r"}},
                "two": {"source": {"source": "github", "repo": "o/r"}}
            }
        })),
        None,
    );
    let (first, _) = from_claude_plugins(None, &input, "2026-11-16");
    let markets: Vec<_> = first
        .sources
        .iter()
        .filter(|s| s.kind == SourceKind::PluginMarketplace)
        .collect();
    assert_eq!(markets.len(), 1);
    assert_eq!(markets[0].items.as_ref().unwrap().len(), 2);
    let (second, _) = from_claude_plugins(Some(&first), &input, "2026-11-17");
    assert_eq!(second.to_text(), first.to_text());
}

#[test]
fn slugs_fit_the_schema() {
    assert_eq!(slug("Adobe Skills"), "adobe-skills");
    assert_eq!(slug("--x__y--"), "x-y");
    assert_eq!(slug("日本"), "marketplace");
    assert_eq!(slug(&"a".repeat(80)).len(), 64);
}

#[test]
fn item_kinds_are_written_as_the_schema_writes_them() {
    for k in ItemKind::ALL {
        assert_eq!(serde_json::to_value(k).unwrap(), json!(k.as_str()));
        assert_eq!(ItemKind::parse(k.as_str()), Some(k));
    }
    assert_eq!(ItemKind::parse("skills"), None);
}

#[test]
fn a_kinds_own_rank_wins_over_the_sources() {
    let mut lock = parse(CANONICAL).unwrap();
    let s = &mut lock.sources[1];
    s.rank_by_kind = Some([("skill".to_owned(), 1)].into());
    assert_eq!(s.rank_for(ItemKind::Skill), 1);
    assert_eq!(s.rank_for(ItemKind::Rule), s.rank);
}

#[test]
fn preferences_read_write_and_name_each_item_once() {
    let text =
        std::fs::read_to_string(repo().join("schemas/v1/examples/sources-lock.valid-prefer.json"))
            .unwrap();
    let lock = parse(&text).unwrap();
    assert_eq!(lock.prefer.len(), 1);
    assert_eq!(lock.prefer[0].items[0].source, "obra-superpowers");
    assert_eq!(parse(&lock.to_text()).unwrap(), lock.sorted());
    // A lock with no preferences writes no "prefer" key, so older locks keep their bytes.
    assert!(!parse(CANONICAL).unwrap().to_text().contains("prefer"));

    let mut v: Value = serde_json::from_str(&text).unwrap();
    v["prefer"].as_array_mut().unwrap().push(json!({"items": [
        {"source": "my-vault", "path": "03-skills/brainstorming"},
        {"source": "elsewhere", "path": "skills/brainstorming"}
    ]}));
    let p = problems(&v.to_string());
    assert!(
        p.iter().any(|e| e
            .starts_with("preference 2 (my-vault/03-skills/brainstorming): this item is already")),
        "{p:?}"
    );
    let mut one = serde_json::from_str::<Value>(&text).unwrap();
    one["prefer"][0]["items"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    assert!(problems(&one.to_string())[0].starts_with("the file"));
}

#[test]
fn hashes_of_bytes_not_yet_written_match_the_hash_on_disk() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("rule.md");
    std::fs::write(&f, "Always test.\n").unwrap();
    assert_eq!(bytes_hash(b"Always test.\n"), content_hash(&f).unwrap());
    let skill = d.path().join("skill");
    std::fs::create_dir_all(skill.join("ref")).unwrap();
    std::fs::write(skill.join("SKILL.md"), "# Skill\n").unwrap();
    std::fs::write(skill.join("ref/a.md"), "a\n").unwrap();
    assert_eq!(
        folder_hash(&[("ref/a.md", b"a\n"), ("SKILL.md", b"# Skill\n")]),
        content_hash(&skill).unwrap()
    );
}

/// L2.5 / L6.8: Create adds a permanent ID line to every markdown file it writes, adopted copies
/// too, while the pin is the hash of the source's bytes. That line alone is not drift.
#[test]
fn a_copy_with_only_creates_id_line_still_matches_its_pin() {
    let d = tempfile::tempdir().unwrap();
    let skill = d.path().join("03-skills/figma-use");
    std::fs::create_dir_all(skill.join("refs")).unwrap();
    let upstream_skill = "---\nname: figma-use\nmetadata:\n  tier: spoke\n---\n# Figma use\n";
    let upstream_ref = "# A reference\n";
    std::fs::write(skill.join("SKILL.md"), upstream_skill).unwrap();
    std::fs::write(skill.join("refs/a.md"), upstream_ref).unwrap();
    std::fs::write(skill.join("refs/data.json"), "{}\n").unwrap();
    let pinned = content_hash(&skill).unwrap();
    let mut lock = parse(CANONICAL).unwrap();
    let entry = &mut lock.entries[0];
    entry.hash = pinned.clone();

    // Create's ID lines: under the skill's metadata, and a new block on a note without one.
    std::fs::write(
        skill.join("SKILL.md"),
        crate::id::with_id(upstream_skill, "n-7f3k9q2m"),
    )
    .unwrap();
    std::fs::write(
        skill.join("refs/a.md"),
        crate::id::with_id(upstream_ref, "n-v1jhd2e8"),
    )
    .unwrap();
    assert_ne!(content_hash(&skill).unwrap(), pinned);
    assert_eq!(entry.check(d.path()).unwrap(), HashCheck::Matches);

    // Any other edit is still drift, ID line or not.
    std::fs::write(
        skill.join("refs/a.md"),
        crate::id::with_id("# A reference, edited\n", "n-v1jhd2e8"),
    )
    .unwrap();
    assert!(matches!(
        entry.check(d.path()).unwrap(),
        HashCheck::Differs { .. }
    ));

    // A one-file item: the same.
    let one = d.path().join("rules/style.md");
    std::fs::create_dir_all(one.parent().unwrap()).unwrap();
    std::fs::write(&one, "---\ndescription: x\n---\nBe brief.\n").unwrap();
    entry.hash = content_hash(&one).unwrap();
    entry.path = Some("rules/style.md".to_owned());
    std::fs::write(
        &one,
        crate::id::with_id("---\ndescription: x\n---\nBe brief.\n", "n-7f3k9q2m"),
    )
    .unwrap();
    assert_eq!(entry.check(d.path()).unwrap(), HashCheck::Matches);
}

/// L2.5 settles L2.1 against L2.4: a local folder that isn't a git repository is pinned by its
/// hash alone, written as `version: "hash:<hash>"`, with no schema change. The version must name
/// the entry's own hash.
#[test]
fn a_folder_item_is_pinned_by_its_hash_alone() {
    let mut v: Value = serde_json::from_str(CANONICAL).unwrap();
    let e = &mut v["entries"][0];
    let hash = e["hash"].as_str().unwrap().to_owned();
    e.as_object_mut().unwrap().remove("commit");
    e["version"] = json!(hash_pin(&hash));
    let lock = parse(&v.to_string()).expect("a hash-only pin reads");
    assert!(lock.entries[0].pinned_by_hash());
    assert_eq!(
        lock.entries[0].version.as_deref(),
        Some(format!("hash:{hash}").as_str())
    );
    assert!(!parse(CANONICAL).unwrap().entries[0].pinned_by_hash());

    v["entries"][0]["version"] = json!(hash_pin(
        "sha256:0000000000000000000000000000000000000000000000000000000000000000"
    ));
    let err = parse(&v.to_string()).unwrap_err();
    assert!(
        err.problems
            .iter()
            .any(|p| p.contains("pins a different hash")),
        "{:?}",
        err.problems
    );
}
