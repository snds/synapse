//! The dialect layer against today's index (Stage L, L0.3; the full X1 run is L0.4).
//!
//! "Today" is the layout map the engine picks now: `sy_plan::dialect::detect`, then its layout.
//! "The dialect layer" is `sy_index::Dialects::builtin().detect`. For the layered shape the two
//! must give the same index, row for row: every file's class, type, subtype, id, title and
//! frontmatter, every edge and link, the coverage counts and the content hash.

use std::path::{Path, PathBuf};

use sy_index::{Coverage, Dialect, Dialects, EdgeRow, FileRow, Index};

fn corpus(set: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus")
        .join(set)
}

/// Everything the index holds that a reader can see.
#[derive(Debug, PartialEq)]
struct Snapshot {
    files: Vec<FileRow>,
    edges: Vec<EdgeRow>,
    coverage: Coverage,
    hash: String,
    nested: Vec<String>,
}

fn snapshot(root: &Path, dialect: impl Dialect + 'static) -> Snapshot {
    let mut ix = Index::open_in_memory(root, dialect).unwrap();
    ix.refresh().unwrap();
    Snapshot {
        files: ix.files().unwrap(),
        edges: ix.edges().unwrap(),
        coverage: ix.coverage().unwrap(),
        hash: ix.content_hash().unwrap(),
        nested: ix.nested_repos().unwrap(),
    }
}

/// Today's index and the dialect layer's, for one workspace. Returns the two dialect names.
fn compare(root: &Path) -> (String, String) {
    let today = sy_plan::dialect::detect(root).dialect;
    let (dialect, detected) = Dialects::builtin().detect(root);
    let old = snapshot(root, sy_plan::dialect::layout(&today).unwrap());
    let new = snapshot(root, dialect);
    assert_eq!(old.files.len(), new.files.len(), "{}", root.display());
    for (a, b) in old.files.iter().zip(&new.files) {
        assert_eq!(a, b, "{}: {}", root.display(), a.path);
    }
    assert_eq!(old, new, "{}", root.display());
    (today, detected.dialect)
}

#[test]
fn every_t2_workspace_indexes_the_same_through_the_layered_dialect() {
    let mut n = 0;
    for entry in std::fs::read_dir(corpus("t2")).unwrap().flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let (today, now) = compare(&dir);
        assert_eq!(
            (today.as_str(), now.as_str()),
            ("wsx", "layered"),
            "{}",
            dir.display()
        );
        n += 1;
    }
    assert_eq!(n, 10, "the ten T2 workspaces");
}

/// Sean's own shape: a T2 workspace without the files wsx adds, which today reads with
/// `snds-workspace.layout.json` alone. The layered dialect adds nothing and loses nothing.
#[test]
fn seans_shape_indexes_the_same_through_the_layered_dialect() {
    let src = corpus("t2/priya-nair");
    let dest = tempfile::tempdir().unwrap();
    copy(
        &src,
        dest.path(),
        &[
            ".wsx",
            "wsx.py",
            "wsx.cmd",
            "COMMANDS.md",
            "HOME.md",
            "adapters",
        ],
    );
    let (today, now) = compare(dest.path());
    assert_eq!(
        (today.as_str(), now.as_str()),
        ("snds-workspace", "layered")
    );
}

/// The other formats lose no file and leave none unknown, whichever dialect reads them.
#[test]
fn every_t4_format_keeps_every_file() {
    for entry in std::fs::read_dir(corpus("t4")).unwrap().flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let today = sy_plan::dialect::detect(&dir).dialect;
        let old = snapshot(&dir, sy_plan::dialect::layout(&today).unwrap());
        let (dialect, _) = Dialects::builtin().detect(&dir);
        let new = snapshot(&dir, dialect);
        let paths = |s: &Snapshot| s.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
        assert_eq!(paths(&old), paths(&new), "{}", dir.display());
        assert_eq!(old.hash, new.hash, "{}", dir.display());
        assert_eq!(new.coverage.unknown, 0, "{}", dir.display());
    }
}

/// Sean's workspace itself, from a local snapshot (L0.4 runs this for X1):
/// SY_T1_ROOT=<snapshot> cargo test -p sy-plan --test dialect_parity -- --ignored
#[test]
#[ignore = "needs the local T1 snapshot"]
fn t1_indexes_the_same_through_the_layered_dialect() {
    let root = std::env::var("SY_T1_ROOT").expect("set SY_T1_ROOT");
    let (today, now) = compare(Path::new(&root));
    assert_eq!(
        (today.as_str(), now.as_str()),
        ("snds-workspace", "layered")
    );
}

fn copy(from: &Path, to: &Path, skip_top: &[&str]) {
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let name = entry.file_name();
        if skip_top.iter().any(|s| name == *s) {
            continue;
        }
        let (src, dst) = (entry.path(), to.join(&name));
        if src.is_dir() {
            std::fs::create_dir_all(&dst).unwrap();
            copy(&src, &dst, &[]);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}
