//! Proposals: every change to the workspace is one, with a diff, applied or rejected as a whole.
//!
//! Applying follows the watch-guard spike's rules:
//! - **Compare and swap:** each file is re-read just before writing; if its hash moved since the
//!   proposal was made, nothing is written and the proposal must be re-planned.
//! - **Quiet period:** a file changed in the last few seconds isn't written (unsaved typing in
//!   Obsidian lands about two seconds after it stops).
//! - **Atomic writes:** a dot-prefixed temp file in the same folder, then a rename.
//! - **Skip unchanged:** a change whose bytes equal the file's isn't written.
//! - **All or nothing:** every file is checked before any is written, and a failed write puts the
//!   earlier ones back.
//! - **Inside the workspace:** a path that is absolute, climbs out with `..`, or leads through a
//!   symlink is refused (security review, item 11).
//! - **No clashing names:** a path that differs only by case from one already there, or from
//!   another in the proposal, is refused ([`crate::names`]).
//! - **Removing a file** is a change too ([`Change::remove`], Stage L item L1.1): checked the same
//!   way, and undone by writing its bytes back. Moving or retiring an item is a new file plus a
//!   removal, in one proposal.
//! - **Folders count too** (Stage L item L2.6): applying records each folder it had to make, and
//!   undo removes those folders again once they are empty, so the whole tree comes back, not just
//!   its files.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Serialize;

/// The default quiet period after an outside change.
pub const QUIET: Duration = Duration::from_secs(3);

fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// One file's change: its bytes when the proposal was made, and after.
#[derive(Debug, Clone, Serialize)]
pub struct Change {
    pub path: String,
    #[serde(skip)]
    pub before: Vec<u8>,
    #[serde(skip)]
    pub after: Vec<u8>,
    pub before_hash: String,
    pub after_hash: String,
    /// The file goes away (its `after` is empty), rather than being left empty.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub removes: bool,
}

impl Change {
    pub fn new(path: &str, before: Vec<u8>, after: Vec<u8>) -> Change {
        Change {
            path: path.to_owned(),
            before_hash: hash(&before),
            after_hash: hash(&after),
            before,
            after,
            removes: false,
        }
    }

    /// A change that removes the file, whose bytes are `before` now.
    pub fn remove(path: &str, before: Vec<u8>) -> Change {
        Change {
            removes: true,
            ..Change::new(path, before, Vec::new())
        }
    }

    /// A unified diff of the change, for review.
    pub fn diff(&self) -> String {
        let a = String::from_utf8_lossy(&self.before);
        let b = String::from_utf8_lossy(&self.after);
        similar::TextDiff::from_lines(a.as_ref(), b.as_ref())
            .unified_diff()
            .context_radius(2)
            .header(&format!("a/{}", self.path), &format!("b/{}", self.path))
            .to_string()
    }
}

/// A set of changes, reviewed and applied as one.
#[derive(Debug, Clone, Serialize)]
pub struct Proposal {
    pub title: String,
    /// Why: the check, fact or request it comes from.
    pub why: String,
    pub changes: Vec<Change>,
}

impl Proposal {
    /// The changes that actually change something.
    pub fn effective(&self) -> impl Iterator<Item = &Change> {
        self.changes
            .iter()
            .filter(|c| c.before != c.after || (c.removes && !c.before.is_empty()))
    }

    /// The whole diff.
    pub fn diff(&self) -> String {
        self.effective().map(Change::diff).collect()
    }
}

/// What applying did: enough to undo it.
#[derive(Debug, Clone, Serialize)]
pub struct Applied {
    pub title: String,
    pub written: Vec<Change>,
    /// The folders applying made, shallowest first, as workspace-relative paths (Stage L L2.6).
    /// Undo removes each one that is empty again; a folder that was there before is never in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_dirs: Vec<String>,
}

/// Why a proposal wasn't applied. Nothing was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The file changed since the proposal was made: re-plan.
    Moved(String),
    /// The file changed a moment ago: try again after the quiet period.
    Busy(String),
    /// Reading or writing failed (the earlier writes were put back).
    Io(String),
    /// The write would put a sealed value into a plain file (item 15): nothing was written.
    Sealed(String),
    /// The first path differs only by case from the second, so some computers keep just one.
    Clash(String, String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Moved(p) => write!(f, "{p} changed since the proposal was made; re-plan it"),
            Refused::Busy(p) => write!(f, "{p} changed a moment ago; try again in a few seconds"),
            Refused::Io(e) => write!(f, "{e}"),
            Refused::Sealed(e) => write!(f, "{e}"),
            Refused::Clash(p, there) => write!(f, "{}", crate::names::clash_text(p, there)),
        }
    }
}

/// Writes atomically: a dot-prefixed temp file beside the target, then a rename.
fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.sy-tmp"));
    std::fs::write(&tmp, bytes)?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The current bytes of a file, or none when it doesn't exist.
fn current(path: &Path) -> Result<Option<Vec<u8>>, Refused> {
    match std::fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Refused::Io(format!("{}: {e}", path.display()))),
    }
}

fn recently_changed(path: &Path, quiet: Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < quiet)
}

/// The file a change writes, refused unless it is inside the workspace: a relative path without
/// `..`, and no symlink on the way (a symlink could lead anywhere).
pub fn inside(root: &Path, rel: &str) -> Result<PathBuf, Refused> {
    use std::path::Component;
    let refuse = |why: &str| {
        Refused::Io(format!(
            "{rel}: {why}; the writer only writes inside the workspace"
        ))
    };
    let path = Path::new(rel);
    if rel.is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(refuse("not a plain path inside the workspace"));
    }
    let mut at = root.to_path_buf();
    for part in path.components() {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => return Err(refuse("leads through a symlink")),
            Ok(_) => {}
            Err(_) => break, // the rest doesn't exist yet
        }
    }
    Ok(root.join(path))
}

/// Applies a proposal, all or nothing.
pub fn apply(root: &Path, proposal: &Proposal, quiet: Duration) -> Result<Applied, Refused> {
    let todo: Vec<(&Change, PathBuf)> = proposal
        .effective()
        .map(|c| inside(root, &c.path).map(|p| (c, p)))
        .collect::<Result<_, _>>()?;
    // Before the hashes: on a disk that ignores case, the other file's bytes would answer.
    let writes = todo.iter().filter(|(c, _)| !c.removes);
    if let Some((path, there)) = crate::names::clash(root, writes.map(|(c, _)| c.path.as_str())) {
        return Err(Refused::Clash(path, there));
    }
    for (c, path) in &todo {
        let now = current(path)?.unwrap_or_default();
        if hash(&now) != c.before_hash {
            return Err(Refused::Moved(c.path.clone()));
        }
        if !c.before.is_empty() && recently_changed(path, quiet) {
            return Err(Refused::Busy(c.path.clone()));
        }
    }
    // The sealed-facts guard (item 15): no write puts a sealed value into a plain file.
    for (c, _) in &todo {
        crate::sealed::check(root, &c.path, &c.before, &c.after).map_err(Refused::Sealed)?;
    }
    let created_dirs = missing_dirs(
        root,
        todo.iter()
            .filter(|(c, _)| !c.removes)
            .map(|(c, _)| c.path.as_str()),
    );
    let mut written: Vec<Change> = Vec::new();
    for (c, path) in &todo {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let wrote = if c.removes {
            std::fs::remove_file(path)
        } else {
            atomic_write(path, &c.after)
        };
        if let Err(e) = wrote {
            for w in written.iter().rev() {
                if let Ok(p) = inside(root, &w.path) {
                    // A file this apply created goes away again, rather than being left empty.
                    let _ = if w.before.is_empty() && !w.removes {
                        std::fs::remove_file(&p)
                    } else {
                        atomic_write(&p, &w.before)
                    };
                }
            }
            remove_empty_dirs(root, &created_dirs);
            return Err(Refused::Io(format!(
                "{}: {e}; earlier writes were put back",
                c.path
            )));
        }
        written.push((*c).clone());
    }
    Ok(Applied {
        title: proposal.title.clone(),
        written,
        created_dirs,
    })
}

/// The folders that writing `paths` would have to make, shallowest first, each once.
fn missing_dirs<'a>(root: &Path, paths: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for rel in paths {
        let parts: Vec<&str> = rel.split('/').collect();
        for n in 1..parts.len() {
            let dir = parts[..n].join("/");
            if !out.contains(&dir) && std::fs::symlink_metadata(root.join(&dir)).is_err() {
                out.push(dir);
            }
        }
    }
    out
}

/// Removes each of `dirs` that is empty, deepest first. A folder that holds anything stays.
fn remove_empty_dirs(root: &Path, dirs: &[String]) {
    let mut deepest_first: Vec<&String> = dirs.iter().collect();
    deepest_first.sort_by_key(|d| std::cmp::Reverse(d.matches('/').count()));
    for d in deepest_first {
        if let Ok(path) = inside(root, d)
            && std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir())
        {
            // `remove_dir` only removes an empty folder.
            let _ = std::fs::remove_dir(&path);
        }
    }
}

/// Undoes an applied proposal, with the same compare-and-swap: a file edited since is left alone
/// and the undo is refused. A file the proposal created (it had no bytes before) is removed, not
/// left empty, and so is each folder it created once that folder is empty again (L2.6).
pub fn undo(root: &Path, applied: &Applied) -> Result<(), Refused> {
    undo_with(root, applied, Vec::new())
}

/// [`undo`], with more changes written in the same all-or-nothing write: the change ledger's
/// closing verdict for the undone proposal (Stage L L1.5, [`crate::ledger::undo`]).
pub fn undo_with(root: &Path, applied: &Applied, extra: Vec<Change>) -> Result<(), Refused> {
    let reverse = Proposal {
        title: format!("Undo: {}", applied.title),
        why: "undo".to_owned(),
        changes: applied
            .written
            .iter()
            .map(|c| Change::new(&c.path, c.after.clone(), c.before.clone()))
            .chain(extra)
            .collect(),
    };
    apply(root, &reverse, Duration::ZERO)?;
    for c in applied.written.iter().filter(|c| c.before.is_empty()) {
        if let Ok(path) = inside(root, &c.path)
            && std::fs::metadata(&path).is_ok_and(|m| m.len() == 0)
        {
            let _ = std::fs::remove_file(&path);
        }
    }
    remove_empty_dirs(root, &applied.created_dirs);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.md"), "one\n").unwrap();
        std::fs::write(d.path().join("b.md"), "two\n").unwrap();
        d
    }

    fn change(root: &Path, path: &str, after: &str) -> Change {
        Change::new(
            path,
            std::fs::read(root.join(path)).unwrap_or_default(),
            after.as_bytes().to_vec(),
        )
    }

    #[test]
    fn applies_whole_and_undoes() {
        let d = ws();
        let r = d.path();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![
                change(r, "a.md", "ONE\n"),
                change(r, "b.md", "two\n"),
                change(r, "new.md", "fresh\n"),
            ],
        };
        assert!(p.diff().contains("-one\n+ONE"), "{}", p.diff());
        let done = apply(r, &p, Duration::ZERO).unwrap();
        assert_eq!(done.written.len(), 2, "the unchanged file isn't written");
        assert_eq!(std::fs::read_to_string(r.join("a.md")).unwrap(), "ONE\n");
        assert_eq!(
            std::fs::read_to_string(r.join("new.md")).unwrap(),
            "fresh\n"
        );
        assert!(
            std::fs::read_dir(r)
                .unwrap()
                .flatten()
                .all(|e| !e.file_name().to_string_lossy().ends_with(".sy-tmp"))
        );
        undo(r, &done).unwrap();
        assert_eq!(std::fs::read_to_string(r.join("a.md")).unwrap(), "one\n");
        assert!(
            !r.join("new.md").exists(),
            "a created file is removed on undo"
        );
    }

    #[test]
    fn a_moved_file_stops_everything() {
        let d = ws();
        let r = d.path();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![change(r, "a.md", "ONE\n"), change(r, "b.md", "TWO\n")],
        };
        std::fs::write(r.join("b.md"), "two, edited by hand\n").unwrap();
        assert_eq!(
            apply(r, &p, Duration::ZERO).unwrap_err(),
            Refused::Moved("b.md".into())
        );
        assert_eq!(
            std::fs::read_to_string(r.join("a.md")).unwrap(),
            "one\n",
            "nothing was written"
        );
    }

    #[test]
    fn the_quiet_period_waits_for_typing() {
        let d = ws();
        let r = d.path();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![change(r, "a.md", "ONE\n")],
        };
        assert_eq!(
            apply(r, &p, Duration::from_secs(60)).unwrap_err(),
            Refused::Busy("a.md".into())
        );
    }

    #[test]
    fn paths_stay_inside_the_workspace() {
        let d = ws();
        let r = d.path();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("x.md"), "x\n").unwrap();
        for bad in ["../x.md", "/etc/hosts", "a/../../x.md", ""] {
            let p = Proposal {
                title: "t".into(),
                why: "w".into(),
                changes: vec![Change::new(bad, vec![], b"pwned\n".to_vec())],
            };
            assert!(
                matches!(apply(r, &p, Duration::ZERO), Err(Refused::Io(e)) if e.contains("inside the workspace")),
                "{bad}"
            );
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside.path(), r.join("link")).unwrap();
            let p = Proposal {
                title: "t".into(),
                why: "w".into(),
                changes: vec![Change::new(
                    "link/x.md",
                    b"x\n".to_vec(),
                    b"pwned\n".to_vec(),
                )],
            };
            assert!(apply(r, &p, Duration::ZERO).is_err());
            assert_eq!(
                std::fs::read_to_string(outside.path().join("x.md")).unwrap(),
                "x\n"
            );
        }
    }

    #[test]
    fn undo_removes_a_file_the_proposal_created() {
        let d = ws();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![
                change(d.path(), "a.md", "uno\n"),
                change(d.path(), "history/2026-09.md", "# History\n"),
            ],
        };
        let applied = apply(d.path(), &p, Duration::ZERO).unwrap();
        assert!(d.path().join("history/2026-09.md").exists());
        undo(d.path(), &applied).unwrap();
        assert!(!d.path().join("history/2026-09.md").exists());
        assert_eq!(
            std::fs::read_to_string(d.path().join("a.md")).unwrap(),
            "one\n"
        );
    }

    #[test]
    fn undo_refuses_after_a_later_edit() {
        let d = ws();
        let r = d.path();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![change(r, "a.md", "ONE\n")],
        };
        let done = apply(r, &p, Duration::ZERO).unwrap();
        std::fs::write(r.join("a.md"), "ONE, then more\n").unwrap();
        assert!(matches!(undo(r, &done), Err(Refused::Moved(_))));
    }

    #[test]
    fn a_move_removes_the_old_file_and_undo_puts_back_the_exact_bytes() {
        let d = ws();
        let r = d.path();
        std::fs::write(r.join("a.md"), b"one\r\nno newline at end").unwrap();
        let old = std::fs::read(r.join("a.md")).unwrap();
        let p = Proposal {
            title: "Retire a".into(),
            why: "w".into(),
            changes: vec![
                Change::new("_archive/a.md", vec![], old.clone()),
                Change::remove("a.md", old.clone()),
            ],
        };
        let done = apply(r, &p, Duration::ZERO).unwrap();
        assert!(
            !r.join("a.md").exists(),
            "the old file is gone, not left empty"
        );
        assert_eq!(std::fs::read(r.join("_archive/a.md")).unwrap(), old);
        undo(r, &done).unwrap();
        assert_eq!(std::fs::read(r.join("a.md")).unwrap(), old, "byte for byte");
        assert!(!r.join("_archive/a.md").exists());
    }

    /// Every folder and file under `root`, with each file's bytes: the whole tree (L2.6).
    fn whole_tree(root: &Path) -> Vec<(String, Option<Vec<u8>>)> {
        fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Option<Vec<u8>>)>) {
            let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().collect();
            entries.sort_by_key(|e| e.file_name());
            for e in entries {
                let rel = e
                    .path()
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                if e.file_type().unwrap().is_dir() {
                    out.push((format!("{rel}/"), None));
                    walk(root, &e.path(), out);
                } else {
                    out.push((rel, Some(std::fs::read(e.path()).unwrap())));
                }
            }
        }
        let mut out = Vec::new();
        walk(root, root, &mut out);
        out
    }

    #[test]
    fn undo_removes_the_folders_the_proposal_made_and_keeps_the_rest() {
        let d = ws();
        let r = d.path();
        // An empty folder that was there before: it stays after undo, though it is empty again.
        std::fs::create_dir_all(r.join("skills/kept")).unwrap();
        std::fs::create_dir_all(r.join("notes")).unwrap();
        std::fs::write(r.join("notes/old.md"), "old\n").unwrap();
        let before = whole_tree(r);
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![
                Change::new("skills/new/sub/SKILL.md", vec![], b"x\n".to_vec()),
                Change::new("skills/new/README.md", vec![], b"y\n".to_vec()),
                Change::new("skills/kept/SKILL.md", vec![], b"z\n".to_vec()),
                Change::new("notes/new.md", vec![], b"n\n".to_vec()),
            ],
        };
        let done = apply(r, &p, Duration::ZERO).unwrap();
        assert_eq!(done.created_dirs, ["skills/new", "skills/new/sub"]);
        undo(r, &done).unwrap();
        assert_eq!(whole_tree(r), before, "folders and files, byte for byte");
    }

    #[test]
    fn undo_keeps_a_made_folder_that_holds_something_new() {
        let d = ws();
        let r = d.path();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![Change::new("made/a.md", vec![], b"a\n".to_vec())],
        };
        let done = apply(r, &p, Duration::ZERO).unwrap();
        std::fs::write(r.join("made/yours.md"), "yours\n").unwrap();
        undo(r, &done).unwrap();
        assert!(!r.join("made/a.md").exists());
        assert_eq!(
            std::fs::read_to_string(r.join("made/yours.md")).unwrap(),
            "yours\n",
            "a file someone else put there keeps its folder"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_write_takes_back_the_files_and_folders_it_made() {
        use std::os::unix::fs::PermissionsExt;
        let d = ws();
        let r = d.path();
        std::fs::create_dir(r.join("ro")).unwrap();
        let before = whole_tree(r);
        std::fs::set_permissions(r.join("ro"), std::fs::Permissions::from_mode(0o555)).unwrap();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![
                change(r, "a.md", "ONE\n"),
                Change::new("deep/er/f.md", vec![], b"f\n".to_vec()),
                Change::new("ro/g.md", vec![], b"g\n".to_vec()),
            ],
        };
        let refused = apply(r, &p, Duration::ZERO);
        std::fs::set_permissions(r.join("ro"), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(refused, Err(Refused::Io(_))), "{refused:?}");
        assert_eq!(whole_tree(r), before);
    }

    #[test]
    fn a_removal_is_refused_when_the_file_changed() {
        let d = ws();
        let r = d.path();
        let p = Proposal {
            title: "t".into(),
            why: "w".into(),
            changes: vec![Change::remove("a.md", b"one\n".to_vec())],
        };
        std::fs::write(r.join("a.md"), "one, edited\n").unwrap();
        assert!(matches!(
            apply(r, &p, Duration::ZERO),
            Err(Refused::Moved(_))
        ));
        assert!(r.join("a.md").exists());
    }
}
