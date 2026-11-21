//! The clean-up scan on `corpus/import/t1c-shape/`, a workspace in T1c's layered shape, with a
//! few more items planted for the rules the fixture doesn't cover.

use super::*;
use std::path::PathBuf;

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

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A baton over 12 KB, most of it finished history.
fn big_baton() -> String {
    let mut s = String::from(
        "# Big project\n\n## Live handoff\n\n- **current_focus:** the release.\n\n## History\n\n",
    );
    for n in 1..=28 {
        s.push_str(&format!(
            "### 2026-{:02}-{:02} — step {n}\n\n{}\n\n",
            1 + n % 9,
            1 + n % 27,
            "Did one more careful thing and wrote it down at length. ".repeat(10)
        ));
    }
    s
}

const RELEASE: &str = "---\nname: release-notes\ndescription: Write the release notes from the change ledger and the changelog.\ntriggers: [release notes, changelog]\n---\n# Release notes\n\nRead the change ledger.\nList each change since the last release.\nWrite docs/releases with the version.\nUpdate the changelog.\n";
const RELEASE_TOO: &str = "---\nname: release-notes-writer\ndescription: Write the release notes from the change ledger and the changelog file.\ntriggers: [release notes, changelog]\n---\n# Release notes writer\n\nRead the change ledger.\nList each change since the last release.\nWrite docs/releases with the version.\nUpdate the changelog.\n";

/// The fixture, plus planted items: an exact copy, two skills that do the same job, a skill in the
/// knowledge folder, a big baton, a note a baton links to, and two broken links.
fn workspace() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    copy_dir(&corpus().join("workspace"), r);
    let tokens = std::fs::read_to_string(r.join("08-knowledge/design/tokens.md")).unwrap();
    write(r, "08-knowledge/design/tokens-copy.md", &tokens);
    write(r, "03-skills/release-notes/SKILL.md", RELEASE);
    write(r, "03-skills/release-notes-writer/SKILL.md", RELEASE_TOO);
    write(
        r,
        "08-knowledge/stray/SKILL.md",
        "---\nname: stray\ndescription: A skill filed with the notes.\n---\n# Stray\n\nDo the thing.\n",
    );
    write(r, "07-projects/02-big/SESSION-STATE.md", &big_baton());
    write(
        r,
        "08-knowledge/old/decisions-2025.md",
        "---\ntitle: Decisions 2025\n---\n# Decisions\n\nOld.\n",
    );
    write(
        r,
        "07-projects/01-demo/SESSION-STATE.md",
        "# Demo project\n\n## Live handoff\n\nNothing open. See [[decisions-2025]].\n",
    );
    write(
        r,
        "08-knowledge/design/palette.md",
        "---\ntitle: Palette\n---\n# Palette\n",
    );
    write(
        r,
        "08-knowledge/design/colour.md",
        "---\ntitle: Colour\n---\n# Colour\n\nSee [[08-knowledge/colours/palette|the palette]] and [[gone-for-good]].\n",
    );
    // Routes and recent work keep the planted items in use, so only what's planted for a rule
    // is found by it.
    t
}

fn routes() -> Vec<Value> {
    let mut v: Vec<Value> = std::fs::read_to_string(corpus().join("routes.jsonl"))
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    for (n, skill) in ["release-notes", "release-notes-writer", "stray"]
        .iter()
        .enumerate()
    {
        v.push(
            serde_json::json!({"ts": format!("2026-11-1{n}T10:00:00Z"), "host": "claude-code",
            "session": format!("p{n}"), "targets": [format!("03-skills/{skill}/SKILL.md")]}),
        );
    }
    v.push(
        serde_json::json!({"ts": "2026-11-12T10:00:00Z", "host": "claude-code", "session": "p9",
        "targets": ["08-knowledge/stray/SKILL.md", "08-knowledge/design/colour.md"]}),
    );
    v
}

/// Each path's last change, as the fixture's git history has it (history.json).
fn changed() -> BTreeMap<String, String> {
    let h: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(corpus().join("history.json")).unwrap())
            .unwrap();
    let mut m = BTreeMap::new();
    for e in &h {
        let d = e["date"].as_str().unwrap()[..10].to_owned();
        if let Some(add) = e.get("append").and_then(Value::as_object) {
            for k in add.keys() {
                m.insert(k.clone(), d.clone());
            }
        }
    }
    m
}

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-11-16T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

/// The layout map's placement, for the layered dialect: a skill belongs under `03-skills/`.
fn place(path: &str, kind: ItemKind) -> String {
    if kind == ItemKind::Skill && !path.starts_with("03-skills/") {
        format!("03-skills/{}", path.rsplit('/').next().unwrap())
    } else {
        path.to_owned()
    }
}

fn run(root: &Path, kept: &BTreeSet<String>) -> Scan {
    let routes = routes();
    let changed = changed();
    scan(&Inputs {
        root,
        routes: &routes,
        now: now(),
        archive: "_archive",
        changed: &changed,
        place: Some(&place),
        kept,
        cfg: Config::default(),
    })
    .unwrap()
}

fn by_id<'a>(s: &'a Scan, id: &str) -> &'a Finding {
    s.findings.iter().find(|f| f.id == id).unwrap_or_else(|| {
        panic!(
            "no finding {id}; found {:?}",
            s.findings.iter().map(|f| &f.id).collect::<Vec<_>>()
        )
    })
}

#[test]
fn each_rule_finds_what_was_planted_and_names_itself() {
    let t = workspace();
    let s = run(t.path(), &BTreeSet::new());
    let ids: BTreeSet<&str> = s.findings.iter().map(|f| f.id.as_str()).collect();
    let want = [
        "orphan:03-skills/legion-project",
        "orphan:03-skills/old-helper",
        "orphan:08-knowledge/old/2025-notes.md",
        "orphan:08-knowledge/old/decisions-2025.md",
        "stale:01-frameworks/02-old-method.md",
        "stale:03-skills/mixed",
        "copy:08-knowledge/design/tokens-copy.md",
        "misplaced:08-knowledge/stray",
        "baton:07-projects/02-big/SESSION-STATE.md",
        "broken-link:08-knowledge/design/colour.md#08-knowledge/colours/palette",
        "broken-link:08-knowledge/design/colour.md#gone-for-good",
    ];
    for w in want {
        assert!(ids.contains(w), "{w} missing from {ids:?}");
    }
    let alike: Vec<&Finding> = s.findings.iter().filter(|f| f.group == "alike").collect();
    assert_eq!(alike.len(), 1, "{alike:?}");
    let Remedy::Combine { with, overlap } = &alike[0].remedy else {
        panic!("{:?}", alike[0].remedy)
    };
    assert_eq!(alike[0].rule, DUPLICATE);
    assert_eq!(with.len(), 1);
    assert_eq!(overlap["members"].as_array().unwrap().len(), 2);
    assert_eq!(overlap["members"][0]["item"]["source"], "workspace");
    // Nothing in use is found: the live items of the fixture's answer key.
    for live in [
        "01-frameworks/01-core.md",
        "03-skills/close-out",
        "03-skills/figma-use",
        "03-skills/session-end",
        "03-skills/hooked",
        "08-knowledge/design/tokens.md",
        "09-tools/check.py",
        "08-knowledge/old/linked-from-dead.md",
    ] {
        assert!(
            !s.findings
                .iter()
                .any(|f| f.group == "orphan"
                    && (f.path == live || f.path == format!("{live}/SKILL.md"))),
            "{live} is in use"
        );
    }
    // Every finding names its rule, and every rule is one of the six.
    for f in &s.findings {
        assert!(
            [DUPLICATE, STALE, ORPHAN, MISPLACED, BATON, BROKEN_LINK].contains(&f.rule.as_str()),
            "{f:?}"
        );
        assert!(!f.detail.is_empty(), "{f:?}");
    }
    assert!(s.route_log);
    assert!(s.notes.is_empty(), "{:?}", s.notes);
}

#[test]
fn what_could_damage_the_workspace_is_held_back_and_the_rest_is_safe() {
    let t = workspace();
    let s = run(t.path(), &BTreeSet::new());
    let held = by_id(&s, "orphan:08-knowledge/old/decisions-2025.md");
    assert_eq!(held.held.as_deref(), Some("A baton still links to it"));
    assert!(!held.safe);
    let loaded = by_id(&s, "stale:03-skills/mixed");
    assert!(
        loaded
            .held
            .as_deref()
            .unwrap()
            .starts_with("Agent apps loaded it on")
    );
    assert!(!loaded.safe);
    for id in [
        "orphan:03-skills/legion-project",
        "orphan:03-skills/old-helper",
        "orphan:08-knowledge/old/2025-notes.md",
        "stale:01-frameworks/02-old-method.md",
        "copy:08-knowledge/design/tokens-copy.md",
    ] {
        assert!(by_id(&s, id).safe, "{id}");
    }
    // Moves, history and links are their own proposals: never ticked.
    for f in s.findings.iter().filter(|f| !f.remedy.archives()) {
        assert!(!f.safe, "{f:?}");
    }
    assert_eq!(s.safe, s.findings.iter().filter(|f| f.safe).count());
    assert_eq!(s.safe, 5);
    assert!(s.bytes > 0);
    // Two skills' names and descriptions leave session start.
    assert!(s.tokens > 0);
    let legion = by_id(&s, "orphan:03-skills/legion-project");
    assert_eq!(legion.detail, "Last loaded 16 Apr");
    assert_eq!(legion.path, "03-skills/legion-project/SKILL.md");
    let copy = by_id(&s, "copy:08-knowledge/design/tokens-copy.md");
    assert_eq!(copy.detail, "Same as 08-knowledge/design/tokens.md");
    // The groups, in the screen's order, each with its reason.
    let keys: Vec<&str> = s.groups.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "orphan",
            "stale",
            "copy",
            "alike",
            "misplaced",
            "baton",
            "broken-link"
        ]
    );
    assert!(s.groups[0].archives && !s.groups[3].archives);
    assert_eq!(s.groups[0].reason, "No links, not loaded in 90 days");
}

#[test]
fn a_kept_item_is_listed_but_never_ticked() {
    let t = workspace();
    let kept: BTreeSet<String> = ["08-knowledge/old/2025-notes.md".to_owned()].into();
    let s = run(t.path(), &kept);
    let f = by_id(&s, "orphan:08-knowledge/old/2025-notes.md");
    assert!(f.kept && !f.safe);
    assert_eq!(s.safe, 4);
}

#[test]
fn archiving_in_one_step_is_one_proposal_with_provenance_and_exact_undo() {
    let t = workspace();
    let r = t.path();
    let s = run(r, &BTreeSet::new());
    let safe: Vec<&Finding> = s.findings.iter().filter(|f| f.safe).collect();
    let before = std::fs::read(r.join("08-knowledge/design/tokens-copy.md")).unwrap();
    let p = archive_all(r, &safe, "_archive", "2026-11-16").unwrap();
    assert_eq!(p.title, "Archive 5 items from the clean-up scan");
    // Nothing is written by the scan or by building the proposal.
    assert!(r.join("08-knowledge/design/tokens-copy.md").exists());
    let created: BTreeSet<&str> = p
        .changes
        .iter()
        .filter(|c| !c.removes)
        .map(|c| c.path.as_str())
        .collect();
    for want in [
        "_archive/03-skills/legion-project/SKILL.md",
        "_archive/03-skills/old-helper/SKILL.md",
        "_archive/08-knowledge/old/2025-notes.md",
        "_archive/01-frameworks/02-old-method.md",
        "_archive/08-knowledge/design/tokens-copy.md",
        "_archive/ARCHIVE-LOG.md",
    ] {
        assert!(created.contains(want), "{want}: {created:?}");
    }
    let removed: BTreeSet<&str> = p
        .changes
        .iter()
        .filter(|c| c.removes)
        .map(|c| c.path.as_str())
        .collect();
    assert!(removed.contains("08-knowledge/design/tokens-copy.md"));
    let log = p
        .changes
        .iter()
        .find(|c| c.path == "_archive/ARCHIVE-LOG.md")
        .unwrap();
    let log = String::from_utf8(log.after.clone()).unwrap();
    assert!(
        log.contains("clean-up scan, cleanup.duplicate: Same as 08-knowledge/design/tokens.md"),
        "{log}"
    );
    assert!(log.contains("[[08-knowledge/design/tokens]]"), "{log}");
    // Applied, then undone: every byte back.
    let applied = sy_write::proposal::apply(r, &p, std::time::Duration::ZERO).unwrap();
    assert!(!r.join("08-knowledge/design/tokens-copy.md").exists());
    let copy =
        std::fs::read_to_string(r.join("_archive/08-knowledge/design/tokens-copy.md")).unwrap();
    assert!(copy.contains("valid_until: 2026-11-16"), "{copy}");
    assert!(copy.contains("superseded_by"), "{copy}");
    sy_write::proposal::undo(r, &applied).unwrap();
    assert_eq!(
        std::fs::read(r.join("08-knowledge/design/tokens-copy.md")).unwrap(),
        before
    );
    assert!(
        !r.join("_archive/08-knowledge/design/tokens-copy.md")
            .exists()
    );
}

#[test]
fn a_held_or_non_archive_finding_is_refused_from_the_one_step() {
    let t = workspace();
    let r = t.path();
    let s = run(r, &BTreeSet::new());
    let held = by_id(&s, "orphan:08-knowledge/old/decisions-2025.md");
    let e = archive_all(r, &[held], "_archive", "2026-11-16").unwrap_err();
    assert!(e.contains("held back"), "{e}");
    let mv = by_id(&s, "misplaced:08-knowledge/stray");
    assert!(archive_all(r, &[mv], "_archive", "2026-11-16").is_err());
    assert!(archive_all(r, &[], "_archive", "2026-11-16").is_err());
}

#[test]
fn a_move_a_baton_trim_and_a_relink_are_each_a_proposal() {
    let t = workspace();
    let r = t.path();
    let s = run(r, &BTreeSet::new());

    let mv = by_id(&s, "misplaced:08-knowledge/stray");
    assert_eq!(
        mv.remedy,
        Remedy::Move {
            to: "03-skills/stray".to_owned()
        }
    );
    let p = proposal(r, mv).unwrap();
    let paths: Vec<(&str, bool)> = p
        .changes
        .iter()
        .map(|c| (c.path.as_str(), c.removes))
        .collect();
    assert_eq!(
        paths,
        [
            ("03-skills/stray/SKILL.md", false),
            ("08-knowledge/stray/SKILL.md", true)
        ]
    );

    let baton = by_id(&s, "baton:07-projects/02-big/SESSION-STATE.md");
    let p = proposal(r, baton).unwrap();
    assert!(
        p.changes
            .iter()
            .any(|c| c.path.starts_with("07-projects/02-big/history/")),
        "{:?}",
        p.changes.iter().map(|c| &c.path).collect::<Vec<_>>()
    );
    // The fix passes the guard the fence runs on it (D276): text moved word for word.
    assert_eq!(sy_write::baton_fix::moves_only(&p.changes), None);

    let to = by_id(
        &s,
        "broken-link:08-knowledge/design/colour.md#08-knowledge/colours/palette",
    );
    assert_eq!(
        to.remedy,
        Remedy::Relink {
            link: "08-knowledge/colours/palette".to_owned(),
            to: Some("08-knowledge/design/palette".to_owned())
        }
    );
    let p = proposal(r, to).unwrap();
    let after = String::from_utf8(p.changes[0].after.clone()).unwrap();
    assert!(
        after.contains("[[08-knowledge/design/palette|the palette]] and [[gone-for-good]]"),
        "{after}"
    );

    let gone = by_id(
        &s,
        "broken-link:08-knowledge/design/colour.md#gone-for-good",
    );
    let p = proposal(r, gone).unwrap();
    let after = String::from_utf8(p.changes[0].after.clone()).unwrap();
    assert!(
        after.contains("[[08-knowledge/colours/palette|the palette]] and gone-for-good."),
        "{after}"
    );

    // Nothing was written.
    assert!(r.join("08-knowledge/stray/SKILL.md").exists());
    let combine = s.findings.iter().find(|f| f.group == "alike").unwrap();
    assert!(
        proposal(r, combine).is_err(),
        "combining is drafted through chat"
    );
}

#[test]
fn the_scan_settles_unsure_items_where_a_rule_is_clear() {
    let t = workspace();
    let s = run(t.path(), &BTreeSet::new());
    let unsure = [
        Unsure {
            path: "08-knowledge/old/2025-notes.md",
            loaded: false,
        },
        Unsure {
            path: "08-knowledge/design/tokens-copy.md",
            loaded: false,
        },
        Unsure {
            path: "03-skills/mixed",
            loaded: true,
        },
        Unsure {
            path: "08-knowledge/design/tokens.md",
            loaded: false,
        },
    ];
    let got = settle(&s, &unsure);
    let paths: Vec<(&str, &str)> = got
        .iter()
        .map(|x| (x.path.as_str(), x.rule.as_str()))
        .collect();
    assert_eq!(
        paths,
        [
            ("08-knowledge/old/2025-notes.md", ORPHAN),
            ("08-knowledge/design/tokens-copy.md", DUPLICATE)
        ]
    );
    assert!(got.iter().all(|x| x.verdict == "dead"));
}

#[test]
fn with_no_route_log_nothing_unused_is_ticked() {
    let t = workspace();
    let changed = changed();
    let kept = BTreeSet::new();
    let s = scan(&Inputs {
        root: t.path(),
        routes: &[],
        now: now(),
        archive: "_archive",
        changed: &changed,
        place: None,
        kept: &kept,
        cfg: Config::default(),
    })
    .unwrap();
    assert!(!s.route_log);
    assert_eq!(s.notes.len(), 1);
    assert!(s.findings.iter().all(|f| f.group != "orphan" || !f.safe));
    assert!(
        s.findings.iter().all(|f| f.group != "misplaced"),
        "no layout map given"
    );
}

#[test]
fn relinking_keeps_parts_and_labels() {
    assert_eq!(
        relinked("a [[x#h|y]] b [[x]] [[z]]", "x", Some("n/x")),
        "a [[n/x#h|y]] b [[n/x]] [[z]]"
    );
    assert_eq!(relinked("[[x|words]] and [[x]]", "x", None), "words and x");
    assert_eq!(relinked("no links [[", "x", None), "no links [[");
}
