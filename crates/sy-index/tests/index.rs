//! The index against a small made-up workspace (every behavior), and against the local T1
//! snapshot (speed and counts; runs only where the snapshot exists).

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use sy_index::Index;
use sy_model::layout::Layout;

const LAYOUT: &str = r#"{
  "name": "test",
  "layout": [
    {"match": "AGENTS.md", "type": "workspace"},
    {"match": ".gitignore", "type": "app-config", "subtype": "git"},
    {"match": "03-skills/*/SKILL.md", "type": "skill"},
    {"match": "08-knowledge/**/*.md", "type": "knowledge"},
    {"match": "06-context/memory/*.md", "type": "memory"},
    {"match": "assets/**", "type": "asset"}
  ],
  "exclude": [{"match": "**/.DS_Store", "reason": "macOS folder metadata"}]
}"#;

fn write(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    fs::create_dir(r.join(".git")).unwrap(); // a repo, so .gitignore applies
    write(r, ".gitignore", b"ignored.txt\n");
    write(r, "ignored.txt", b"never indexed");
    write(r, "AGENTS.md", b"# Contract\n\nRead [[a]] first.\n");
    write(r, "03-skills/foo/SKILL.md", b"---\nname: foo\nhub: lead-ui-designer\nprerequisites: [design-foundations]\nmetadata:\n  id: n-0000aaaa\n---\n# Foo\n");
    write(r, "08-knowledge/a.md", b"---\nid: n-1111bbbb\ntitle: Note A\nrelations:\n  builds-on:\n    - \"[[b]]\"\n---\nPasskeys and [[b]].\n");
    write(
        r,
        "08-knowledge/b.md",
        b"---\nid: n-2222cccc\n---\n# Note B\n",
    );
    write(
        r,
        "06-context/memory/bad.md",
        b"---\ndescription: @starts with an at sign\n---\nbody\n",
    );
    write(r, "assets/img.png", &[0x89, b'P', b'N', b'G', 0xff, 0x00]);
    write(r, "assets/.DS_Store", b"\0\0");
    write(r, "notes/loose.txt", b"loose text");
    dir
}

fn open(root: &Path) -> Index {
    Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap()
}

#[test]
fn indexes_classifies_and_searches() {
    let ws = workspace();
    let mut ix = open(ws.path());
    let r = ix.refresh().unwrap();
    assert_eq!(
        (r.seen, r.parsed, r.unchanged),
        (9, 9, 0),
        "ignored.txt is skipped; .git isn't walked"
    );
    let c = ix.coverage().unwrap();
    assert_eq!((c.files, c.typed, c.excluded, c.unknown), (9, 7, 1, 1));
    assert_eq!((c.markdown_with_frontmatter, c.frontmatter_invalid), (4, 1));
    assert_eq!(c.edges, 3, "hub, prerequisite and builds-on");
    assert_eq!(c.links, 2, "two [[wikilinks]] in bodies");
    let bad = ix.invalid_frontmatter().unwrap();
    assert_eq!(bad.len(), 1);
    assert_eq!(bad[0].0, "06-context/memory/bad.md");
    let skill = ix.node("03-skills/foo/SKILL.md").unwrap().unwrap();
    assert_eq!(
        (
            skill.class.as_str(),
            skill.node_type.as_deref(),
            skill.id.as_deref(),
            skill.title.as_deref()
        ),
        ("typed", Some("skill"), Some("n-0000aaaa"), Some("Foo"))
    );
    let hits = ix.search("passkeys", 5).unwrap();
    assert_eq!(
        hits,
        [("08-knowledge/a.md".to_owned(), Some("Note A".to_owned()))]
    );
}

#[test]
fn refresh_is_incremental() {
    let ws = workspace();
    let mut ix = open(ws.path());
    ix.refresh().unwrap();
    let again = ix.refresh().unwrap();
    assert_eq!(
        (again.parsed, again.unchanged, again.removed),
        (0, 9, 0),
        "nothing changed, nothing re-read"
    );

    // Rewriting the same bytes changes only the modified time: hashed, not re-parsed.
    std::thread::sleep(Duration::from_millis(20));
    write(
        ws.path(),
        "08-knowledge/b.md",
        b"---\nid: n-2222cccc\n---\n# Note B\n",
    );
    let touched = ix.refresh().unwrap();
    assert_eq!((touched.parsed, touched.unchanged), (0, 9));
}

#[test]
fn one_file_update_is_fast() {
    let ws = workspace();
    let mut ix = open(ws.path());
    ix.refresh().unwrap();
    write(
        ws.path(),
        "08-knowledge/a.md",
        b"---\nid: n-1111bbbb\ntitle: Note A, edited\n---\nNew text about watchers.\n",
    );
    let start = Instant::now();
    let r = ix.update_paths(&["08-knowledge/a.md"]).unwrap();
    assert!(
        start.elapsed() < Duration::from_millis(100),
        "E4: one-file update under 100 ms"
    );
    assert_eq!(r.parsed, 1);
    assert_eq!(
        ix.search("watchers", 5).unwrap()[0].1.as_deref(),
        Some("Note A, edited")
    );
    assert!(
        ix.search("passkeys", 5).unwrap().is_empty(),
        "old text is gone from search"
    );
}

#[test]
fn moves_are_recognized_by_id_and_deletions_removed() {
    let ws = workspace();
    let mut ix = open(ws.path());
    ix.refresh().unwrap();
    fs::create_dir_all(ws.path().join("08-knowledge/sub")).unwrap();
    fs::rename(
        ws.path().join("08-knowledge/b.md"),
        ws.path().join("08-knowledge/sub/b.md"),
    )
    .unwrap();
    let r = ix.refresh().unwrap();
    assert_eq!(
        r.moved,
        [(
            "08-knowledge/b.md".to_owned(),
            "08-knowledge/sub/b.md".to_owned()
        )]
    );
    assert_eq!(r.removed, 1);

    fs::remove_file(ws.path().join("notes/loose.txt")).unwrap();
    let r = ix.update_paths(&["notes/loose.txt"]).unwrap();
    assert_eq!(r.removed, 1);
    assert!(ix.node("notes/loose.txt").unwrap().is_none());
}

#[test]
fn nested_repositories_are_boundaries() {
    let ws = workspace();
    write(
        ws.path(),
        "07-projects/app/src/main.ts",
        b"console.log('a separate project')",
    );
    fs::create_dir_all(ws.path().join("07-projects/app/.git")).unwrap();
    let mut ix = open(ws.path());
    let r = ix.refresh().unwrap();
    assert_eq!(r.seen, 9, "nothing inside the nested repository is indexed");
    assert_eq!(ix.nested_repos().unwrap(), ["07-projects/app"]);
    assert_eq!(ix.coverage().unwrap().nested_repos, 1);
    assert!(ix.search("separate", 5).unwrap().is_empty());
}

#[test]
fn reopening_keeps_the_index() {
    let ws = workspace();
    let db = tempfile::tempdir().unwrap();
    let path = db.path().join("idx.sqlite");
    let layout = || Layout::from_json(LAYOUT).unwrap();
    Index::open(&path, ws.path(), layout())
        .unwrap()
        .refresh()
        .unwrap();
    let r = Index::open(&path, ws.path(), layout())
        .unwrap()
        .refresh()
        .unwrap();
    assert_eq!(
        (r.parsed, r.unchanged),
        (0, 9),
        "a second launch re-reads nothing"
    );
}

/// The local T1 snapshot: E3 (full index under 3 s, release build) and Stage 0's counts.
/// SY_T1_ROOT=<snapshot> SY_LAYOUT=<layout.json> cargo test --release -p sy-index -- --ignored
#[test]
#[ignore = "needs the local T1 snapshot"]
fn t1_snapshot() {
    let root = std::env::var("SY_T1_ROOT").expect("set SY_T1_ROOT");
    let layout = Layout::from_json(
        &fs::read_to_string(std::env::var("SY_LAYOUT").expect("set SY_LAYOUT")).unwrap(),
    )
    .unwrap();
    let db = tempfile::tempdir().unwrap();
    let mut ix = Index::open(&db.path().join("t1.sqlite"), Path::new(&root), layout).unwrap();
    let first = ix.refresh().unwrap();
    let c = ix.coverage().unwrap();
    let again = ix.refresh().unwrap();
    println!("first {first:?}\nagain {again:?}\ncoverage {c:?}");
    assert_eq!(c.files, 2161);
    assert_eq!(c.typed + c.excluded + c.unknown, c.files);
    assert_eq!(c.frontmatter_invalid, 5, "the 5 found in the index spike");
    assert!(
        first.millis < 3000,
        "E3: full index took {} ms",
        first.millis
    );
    assert_eq!(again.parsed, 0);
}

#[cfg(unix)]
#[test]
fn the_index_is_readable_by_the_user_only() {
    use std::os::unix::fs::PermissionsExt;
    let ws = tempfile::tempdir().unwrap();
    std::fs::write(ws.path().join("AGENTS.md"), "# A\n").unwrap();
    let data = tempfile::tempdir().unwrap();
    let db = data.path().join("new-folder").join("ix.sqlite");
    let layout = sy_model::layout::Layout::from_json(
        r#"{"name": "t", "layout": [{"match": "AGENTS.md", "type": "workspace"}], "exclude": []}"#,
    )
    .unwrap();
    let mut ix = sy_index::Index::open(&db, ws.path(), layout).unwrap();
    ix.refresh().unwrap();
    let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(db.parent().unwrap()), 0o700);
    assert_eq!(mode(&db), 0o600);
    let wal = data.path().join("new-folder").join("ix.sqlite-wal");
    if wal.exists() {
        assert_eq!(mode(&wal), 0o600);
    }
}

#[test]
fn a_targeted_update_follows_the_walk_rules() {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    let write = |rel: &str, text: &str| {
        let p = r.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write("AGENTS.md", "# A\n");
    // Ignore files apply inside a git repository, as the walker reads them.
    std::fs::create_dir(r.join(".git")).unwrap();
    write(".gitignore", "ignored/\n*.tmp\n");
    write("notes/.gitignore", "local.md\n");
    write("nested/.git/HEAD", "ref: refs/heads/main\n");
    let layout = sy_model::layout::Layout::from_json(
        r#"{"name": "t", "layout": [{"match": "**", "type": "note"}], "exclude": []}"#,
    )
    .unwrap();
    let mut ix = sy_index::Index::open_in_memory(r, layout).unwrap();
    ix.refresh().unwrap();
    for rel in [
        "notes/a.md",
        "notes/local.md",
        "ignored/b.md",
        "c.tmp",
        "nested/d.md",
    ] {
        write(rel, "x\n");
    }
    let rels = [
        "notes/a.md",
        "notes/local.md",
        "ignored/b.md",
        "c.tmp",
        "nested/d.md",
        "../outside.md",
        "/etc/hosts",
    ];
    let report = ix.update_paths(&rels).unwrap();
    assert_eq!(report.parsed, 1, "only notes/a.md is read: {report:?}");
    let files: Vec<String> = ix.files().unwrap().into_iter().map(|f| f.path).collect();
    assert!(files.contains(&"notes/a.md".to_owned()));
    for not in ["notes/local.md", "ignored/b.md", "c.tmp", "nested/d.md"] {
        assert!(
            !files.contains(&not.to_owned()),
            "{not} follows the walk rules"
        );
    }
    // And the full walk agrees.
    let walked: Vec<String> = {
        ix.refresh().unwrap();
        ix.files().unwrap().into_iter().map(|f| f.path).collect()
    };
    assert_eq!(files, walked);
}

#[cfg(unix)]
#[test]
fn a_symlink_is_never_read_as_a_file() {
    let ws = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("secret.md"), "outside the workspace\n").unwrap();
    std::fs::write(ws.path().join("AGENTS.md"), "# A\n").unwrap();
    std::os::unix::fs::symlink(outside.path().join("secret.md"), ws.path().join("link.md"))
        .unwrap();
    let layout = sy_model::layout::Layout::from_json(
        r#"{"name": "t", "layout": [{"match": "**", "type": "note"}], "exclude": []}"#,
    )
    .unwrap();
    let mut ix = sy_index::Index::open_in_memory(ws.path(), layout).unwrap();
    ix.refresh().unwrap();
    assert!(!ix.contains("link.md").unwrap(), "the walk skips it");
    ix.update_paths(&["link.md"]).unwrap();
    assert!(
        !ix.contains("link.md").unwrap(),
        "and so does a targeted update"
    );
}

#[test]
fn check_runs_are_kept_newest_first() {
    let ws = tempfile::tempdir().unwrap();
    let layout =
        sy_model::layout::Layout::from_json(r#"{"name": "t", "layout": [], "exclude": []}"#)
            .unwrap();
    let ix = sy_index::Index::open_in_memory(ws.path(), layout).unwrap();
    ix.record_run("2026-10-16T10:00:00-07:00", [0, 52, 1, 1, 6])
        .unwrap();
    ix.record_run("2026-10-16T11:00:00-07:00", [0, 51, 1, 1, 6])
        .unwrap();
    let runs = ix.runs(10).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(
        (runs[0].at.as_str(), runs[0].high),
        ("2026-10-16T11:00:00-07:00", 51)
    );
}

#[test]
fn a_new_layout_reclassifies_files_that_didnt_change() {
    let ws = workspace();
    let db = tempfile::tempdir().unwrap();
    let path = db.path().join("idx.sqlite");
    let class = |ix: &Index| {
        ix.files()
            .unwrap()
            .into_iter()
            .find(|f| f.path == "notes/loose.txt")
            .map(|f| f.class)
    };
    let mut ix = Index::open(&path, ws.path(), Layout::from_json(LAYOUT).unwrap()).unwrap();
    ix.refresh().unwrap();
    assert_eq!(class(&ix).as_deref(), Some("unknown"));
    drop(ix);
    // An update adds an exclude rule; the file itself is untouched.
    let wider = LAYOUT.replace(
        r#""exclude": ["#,
        r#""exclude": [{"match": "notes/*.txt", "reason": "scratch"}, "#,
    );
    let mut ix = Index::open(&path, ws.path(), Layout::from_json(&wider).unwrap()).unwrap();
    ix.refresh().unwrap();
    assert_eq!(class(&ix).as_deref(), Some("excluded"));
}
