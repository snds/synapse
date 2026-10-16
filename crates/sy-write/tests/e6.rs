//! Exit test E6, byte safety: files the writer touches change nowhere outside the intended edit.
//!
//! For every text file: a file with frontmatter gets a new key (D79), placed just before the
//! closing `---`; any other file gets a one-character insert mid-file. The result must equal the
//! original plus exactly that edit, and taking the edit back out must give the original, byte for
//! byte. Invalid UTF-8 must be refused.
//!
//! The edge-case corpus (line endings, BOM, NFD, emoji, NUL, a 100 KB line…) runs everywhere and
//! also goes through a real apply and undo on disk. The T1 snapshot runs where it exists:
//!   SY_T1_ROOT=<snapshot> cargo test --release -p sy-write --test e6 -- --ignored --nocapture

use std::path::{Path, PathBuf};
use std::time::Duration;

use sy_write::encoding::{decode, encode};
use sy_write::frontmatter::{FmValue, remove, set};
use sy_write::{Change, Proposal, apply, edits, undo};

#[derive(Default, Debug)]
struct Stats {
    files: usize,
    frontmatter_edits: usize,
    text_edits: usize,
    refused: usize,
    collateral: Vec<String>,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let name = e.file_name();
        if name == ".git" || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

const SKIP: [&str; 8] = ["png", "jpg", "jpeg", "gif", "pdf", "ico", "woff2", "zip"];

/// The edit for one file, checked; returns the edited bytes for an on-disk round trip.
fn check_file(path: &Path, rel: &str, s: &mut Stats) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let Ok((text, enc)) = decode(&bytes) else {
        s.refused += 1;
        return None;
    };
    s.files += 1;
    let probe = format!("sy_probe: probe{}", enc.ending);
    let edited = match set(
        &text,
        "sy_probe",
        &FmValue::Text("probe".into()),
        enc.ending,
    ) {
        Ok(after) => {
            s.frontmatter_edits += 1;
            let at = after.find(&probe);
            let exact = at.is_some_and(|i| {
                let mut without = after.clone();
                without.replace_range(i..i + probe.len(), "");
                without == text && after[i + probe.len()..].starts_with("---")
            });
            if !exact || remove(&after, "sy_probe") != text {
                s.collateral.push(rel.to_owned());
            }
            after
        }
        Err(_) => {
            s.text_edits += 1;
            let mut mid = text.len() / 2;
            while !text.is_char_boundary(mid) {
                mid += 1;
            }
            let after =
                edits::replace_ranges(&text, &[(mid, mid, "X".into())]).expect("a boundary");
            let back = edits::replace_ranges(&after, &[(mid, mid + 1, String::new())])
                .expect("a boundary");
            if after != format!("{}X{}", &text[..mid], &text[mid..]) || back != text {
                s.collateral.push(rel.to_owned());
            }
            after
        }
    };
    if encode(&text, enc) != bytes {
        s.collateral.push(format!("{rel} (decode/encode)"));
    }
    Some(encode(&edited, enc))
}

fn run(root: &Path, on_disk: bool) -> Stats {
    let mut files = Vec::new();
    walk(root, &mut files);
    let mut s = Stats::default();
    let tmp = tempfile::tempdir().unwrap();
    for path in files {
        let rel = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let ext = rel.rsplit('.').next().unwrap_or("").to_lowercase();
        if SKIP.contains(&ext.as_str()) {
            continue;
        }
        let Some(edited) = check_file(&path, &rel, &mut s) else {
            continue;
        };
        if on_disk {
            // The real path: a proposal applied and undone, in a copy.
            let copy = tmp.path().join(&rel);
            std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
            let original = std::fs::read(&path).unwrap();
            std::fs::write(&copy, &original).unwrap();
            let p = Proposal {
                title: "probe".into(),
                why: "E6".into(),
                changes: vec![Change::new(&rel, original.clone(), edited.clone())],
            };
            let done = apply(tmp.path(), &p, Duration::ZERO).unwrap();
            if std::fs::read(&copy).unwrap() != edited {
                s.collateral.push(format!("{rel} (apply)"));
            }
            undo(tmp.path(), &done).unwrap();
            if std::fs::read(&copy).unwrap() != original {
                s.collateral.push(format!("{rel} (undo)"));
            }
        }
    }
    s
}

#[test]
fn edge_case_corpus() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spikes/editor-roundtrip/fixtures");
    let s = run(&root, true);
    println!("{s:?}");
    assert!(s.files >= 14, "the edge-case corpus is there: {s:?}");
    assert_eq!(s.refused, 1, "the invalid-UTF-8 file is refused");
    assert!(s.collateral.is_empty(), "E6: {:?}", s.collateral);
}

#[test]
#[ignore = "needs the local T1 snapshot"]
fn t1_snapshot() {
    let root = PathBuf::from(std::env::var("SY_T1_ROOT").expect("set SY_T1_ROOT"));
    let s = run(&root, false);
    println!(
        "E6 on T1: {} text files, {} frontmatter edits, {} text edits, {} refused, {} changed outside the edit",
        s.files,
        s.frontmatter_edits,
        s.text_edits,
        s.refused,
        s.collateral.len()
    );
    assert!(s.files > 1900);
    assert!(
        s.collateral.is_empty(),
        "E6: {:?}",
        &s.collateral[..s.collateral.len().min(10)]
    );
}
