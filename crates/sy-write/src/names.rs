//! File names: lowercase for the ones Synapse chooses, and never two that differ only by case.
//!
//! A Mac or Windows disk keeps one of `a2.md` and `A2.md`; git and Linux keep both, so a
//! workspace shared between them silently loses one. [`crate::apply`] refuses a write that would
//! make such a pair, on every disk ([`clash`]). [`lowercase`] is the name a new file gets.
//!
//! Names that came from somewhere else are kept as they are: files copied from a source, whose
//! own links name them, and a name a person typed. They still can't clash.

use std::collections::{HashMap, HashSet};
use std::path::Path;

/// What is on the disk, one folder at a time, spelled as the disk spells it. `Path::exists`
/// can't tell: on a disk that ignores case it says yes to either spelling.
struct Disk<'a> {
    root: &'a Path,
    folders: HashMap<String, Vec<String>>,
}

impl Disk<'_> {
    fn names(&mut self, folder: &str) -> &[String] {
        let root = self.root;
        self.folders.entry(folder.to_owned()).or_insert_with(|| {
            std::fs::read_dir(root.join(folder))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
    }
}

fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// The first of `paths` (workspace-relative, about to be written) whose name, or a folder's on
/// the way, differs only by case from one on the disk or earlier in `paths`: the path as it was
/// going to be written, and the one it clashes with. A file that is already there under exactly
/// that name is only being changed, so it never clashes, even in a workspace that has a pair.
pub fn clash<'a>(
    root: &Path,
    paths: impl IntoIterator<Item = &'a str>,
) -> Option<(String, String)> {
    let mut disk = Disk {
        root,
        folders: HashMap::new(),
    };
    // Each path and folder already looked at, and the new ones by their lowercase spelling.
    let mut seen: HashSet<String> = HashSet::new();
    let mut new: HashMap<String, String> = HashMap::new();
    for path in paths {
        let mut folder = String::new();
        for name in path.split('/') {
            let at = join(&folder, name);
            if seen.insert(at.clone()) {
                let there = disk.names(&folder);
                if !there.iter().any(|n| n == name) {
                    let low = name.to_lowercase();
                    if let Some(n) = there.iter().find(|n| n.to_lowercase() == low) {
                        return Some((at, join(&folder, n)));
                    }
                    if let Some(other) = new.insert(at.to_lowercase(), at.clone()) {
                        return Some((at, other));
                    }
                }
            }
            folder = at;
        }
    }
    None
}

/// Why a clash stops a write, for the person or agent who asked for it.
pub fn clash_text(path: &str, there: &str) -> String {
    format!(
        "{path} and {there} differ only by upper and lower case, and a Mac or Windows computer keeps just one of them. Use {there}, or pick another name"
    )
}

/// A name tools or people look for in capitals: `README.md`, `SESSION-STATE.md`, `LICENSE`. An
/// id such as `A2` has a digit or is too short, so it isn't one.
fn fixed(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    stem.chars().filter(char::is_ascii_uppercase).count() >= 3
        && stem
            .chars()
            .all(|c| c.is_ascii_uppercase() || matches!(c, '-' | '_'))
}

/// The files the naming rule is about: notes and records. Code keeps the names its language
/// and tools expect (`Button.tsx`, `Cargo.toml`).
fn named_by_us(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "md" | "mdc" | "txt" | "json" | "jsonl" | "yaml" | "yml" | "csv"
        )
    })
}

/// `path` as a new file should be named: lowercase, ids too (`warpcore-a2.md`). A folder that is
/// there already keeps its spelling, and so do fixed names (`README.md`) and code files.
pub fn lowercase(root: &Path, path: &str) -> String {
    if !named_by_us(path) {
        return path.to_owned();
    }
    let mut disk = Disk {
        root,
        folders: HashMap::new(),
    };
    let mut out = String::new();
    for name in path.split('/') {
        let keep = fixed(name) || disk.names(&out).iter().any(|n| n == name);
        let name = if keep {
            name.to_owned()
        } else {
            name.to_lowercase()
        };
        out = join(&out, &name);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Change, Proposal, Refused, apply, undo};
    use std::time::Duration;

    fn ws(files: &[&str]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for f in files {
            let p = d.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x\n").unwrap();
        }
        d
    }

    fn proposal(changes: Vec<Change>) -> Proposal {
        Proposal {
            title: "t".into(),
            why: "w".into(),
            changes,
        }
    }

    fn add(path: &str) -> Change {
        Change::new(path, vec![], b"new\n".to_vec())
    }

    #[test]
    fn new_names_are_lowercase_and_fixed_ones_stay() {
        let d = ws(&["07-projects/Old-Name/README.md"]);
        for (given, named) in [
            ("handoffs/warpcore-A2.md", "handoffs/warpcore-a2.md"),
            ("A2.md", "a2.md"),
            ("Notes/Plan.JSON", "notes/plan.json"),
            ("07-projects/new/README.md", "07-projects/new/README.md"),
            (
                "07-projects/new/SESSION-STATE.md",
                "07-projects/new/SESSION-STATE.md",
            ),
            (
                "07-projects/Old-Name/Next-Step.md",
                "07-projects/Old-Name/next-step.md",
            ),
            ("app/Button.tsx", "app/Button.tsx"),
            ("Cargo.toml", "Cargo.toml"),
        ] {
            assert_eq!(lowercase(d.path(), given), named);
        }
    }

    #[test]
    fn a_name_that_differs_only_by_case_is_refused() {
        let d = ws(&["handoffs/warpcore-A2.md"]);
        let r = d.path();
        for (path, new, there) in [
            (
                "handoffs/warpcore-a2.md",
                "handoffs/warpcore-a2.md",
                "handoffs/warpcore-A2.md",
            ),
            ("Handoffs/b.md", "Handoffs", "handoffs"),
        ] {
            let got = apply(r, &proposal(vec![add("ok.md"), add(path)]), Duration::ZERO);
            assert_eq!(
                got.unwrap_err(),
                Refused::Clash(new.to_owned(), there.to_owned())
            );
            assert!(!r.join("ok.md").exists(), "nothing was written");
        }
        assert_eq!(
            std::fs::read_to_string(r.join("handoffs/warpcore-A2.md")).unwrap(),
            "x\n"
        );
    }

    #[test]
    fn two_new_names_in_one_proposal_clash_too() {
        let d = ws(&[]);
        let p = proposal(vec![add("n/a2.md"), add("n/A2.md")]);
        assert!(matches!(
            apply(d.path(), &p, Duration::ZERO),
            Err(Refused::Clash(..))
        ));
    }

    /// Writing `a2.md` and removing `A2.md` would remove both on a disk that ignores case.
    #[test]
    fn changing_only_the_case_is_refused() {
        let d = ws(&["A2.md"]);
        let p = proposal(vec![add("a2.md"), Change::remove("A2.md", b"x\n".to_vec())]);
        assert!(matches!(
            apply(d.path(), &p, Duration::ZERO),
            Err(Refused::Clash(..))
        ));
        assert!(d.path().join("A2.md").exists());
    }

    #[test]
    fn a_file_that_is_there_can_still_be_changed_and_undone() {
        let d = ws(&["A2.md"]);
        let r = d.path();
        // A pair from before the rule, where the disk can hold one.
        std::fs::write(r.join("a2.md"), "x\n").unwrap();
        let p = proposal(vec![Change::new("A2.md", b"x\n".to_vec(), b"y\n".to_vec())]);
        let done = apply(r, &p, Duration::ZERO).unwrap();
        undo(r, &done).unwrap();
        assert_eq!(std::fs::read_to_string(r.join("A2.md")).unwrap(), "x\n");
    }
}
