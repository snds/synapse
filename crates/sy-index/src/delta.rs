//! What one update did to the index, file by file (Stage L item L3.1, the watcher).
//!
//! A [`Delta`] names every file that was added, changed, removed or moved. Later work reads it to
//! update only what a change touched: directions, summaries and checks (plan 18 §5.1).
//!
//! **A move is seen as a move.** A file that goes from one path and appears at another in the
//! same update is paired, so a direction that names the old path can fail its check (exit test
//! X8). The pairing tries, in order:
//!
//! 1. **The permanent ID** in the frontmatter. This holds even when the file was edited too.
//! 2. **The same bytes,** when exactly one removed file and one added file share a content hash.
//!    When several share it, files with the same name are paired. Empty files only pair by name.
//! 3. **The same folder move.** The pairs found so far say which folders moved (`a/` became `b/`).
//!    A file still unpaired under `a/` pairs with the same path under `b/`, even when its bytes
//!    changed or match other files (such as `.gitkeep`).
//!
//! What is left over is an honest add or remove.

use std::collections::{BTreeMap, HashMap, HashSet};

/// One file, as an update saw it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FileRef {
    /// Workspace-relative, with `/`.
    pub path: String,
    /// The blake3 hash of its bytes, in hex.
    pub hash: String,
    /// Its permanent ID, when its frontmatter has one.
    pub id: Option<String>,
    pub size: u64,
}

/// How a move was recognised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MovedBy {
    /// The same permanent ID.
    Id,
    /// The same bytes.
    Content,
    /// The same place inside a folder that moved.
    Folder,
}

/// A file that went from one path to another.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Move {
    pub from: String,
    pub to: String,
    pub by: MovedBy,
    /// Its bytes changed as well.
    pub edited: bool,
}

/// What one update did, file by file.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Delta {
    /// New files that aren't the far end of a move.
    pub added: Vec<FileRef>,
    /// Files whose bytes changed in place (paths).
    pub changed: Vec<String>,
    /// Files gone that aren't the near end of a move.
    pub removed: Vec<FileRef>,
    pub moved: Vec<Move>,
    /// The whole workspace was walked.
    pub full: bool,
}

impl Delta {
    /// Files appeared, went or moved: the workspace's shape changed, not just some text.
    pub fn reshaped(&self) -> bool {
        !(self.added.is_empty() && self.removed.is_empty() && self.moved.is_empty())
    }

    /// Nothing changed at all.
    pub fn is_empty(&self) -> bool {
        !self.reshaped() && self.changed.is_empty()
    }

    /// Every path this update touched: added, changed, removed and both ends of each move.
    pub fn paths(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .added
            .iter()
            .chain(&self.removed)
            .map(|f| f.path.clone())
            .chain(self.changed.iter().cloned())
            .chain(
                self.moved
                    .iter()
                    .flat_map(|m| [m.from.clone(), m.to.clone()]),
            )
            .collect();
        all.sort();
        all.dedup();
        all
    }
}

/// Pairs removed files with added ones. Returns the moves and the indexes of the removed and
/// added files left unpaired, in their original order.
pub fn pair(removed: &[FileRef], added: &[FileRef]) -> (Vec<Move>, Vec<usize>, Vec<usize>) {
    let mut p = Pairing {
        removed,
        added,
        moves: Vec::new(),
        gone: vec![false; removed.len()],
        took: vec![false; added.len()],
    };

    // 1. The permanent ID, when it's unique on each side.
    let (rid, aid) = (ids(removed), ids(added));
    let mut by_id: Vec<(usize, usize)> = rid
        .iter()
        .filter_map(
            |(id, r)| match (r.as_slice(), aid.get(id).map(Vec::as_slice)) {
                ([r], Some([a])) => Some((*r, *a)),
                _ => None,
            },
        )
        .collect();
    by_id.sort();
    for (r, a) in by_id {
        p.link(r, a, MovedBy::Id);
    }

    // 2. The same bytes: unique on each side, or else the same file name.
    let mut groups: BTreeMap<&str, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (i, f) in removed.iter().enumerate().filter(|(i, _)| !p.gone[*i]) {
        groups.entry(&f.hash).or_default().0.push(i);
    }
    for (i, f) in added.iter().enumerate().filter(|(i, _)| !p.took[*i]) {
        groups.entry(&f.hash).or_default().1.push(i);
    }
    for (rs, ads) in groups.values() {
        if rs.is_empty() || ads.is_empty() {
            continue;
        }
        if let ([r], [a]) = (rs.as_slice(), ads.as_slice())
            && removed[*r].size > 0
        {
            p.link(*r, *a, MovedBy::Content);
            continue;
        }
        // Several share the bytes (or they're empty): pair by a name unique on each side.
        let (rn, an) = (names(rs, removed), names(ads, added));
        let mut pairs: Vec<(usize, usize)> = rn
            .iter()
            .filter_map(
                |(n, r)| match (r.as_slice(), an.get(n).map(Vec::as_slice)) {
                    ([r], Some([a])) => Some((*r, *a)),
                    _ => None,
                },
            )
            .collect();
        pairs.sort();
        for (r, a) in pairs {
            p.link(r, a, MovedBy::Content);
        }
    }

    // 3. Folder moves the pairs so far reveal: `a/x/f` → `b/x/f` says `a/` became `b/`.
    let folders: HashSet<(String, String)> = p.moves.iter().filter_map(folder_move).collect();
    if !folders.is_empty() {
        let open: HashMap<&str, usize> = added
            .iter()
            .enumerate()
            .filter(|(i, _)| !p.took[*i])
            .map(|(i, f)| (f.path.as_str(), i))
            .collect();
        let mut folders: Vec<_> = folders.into_iter().collect();
        // The deepest folder first, so a nested move wins over its parent's.
        folders.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.cmp(b)));
        let mut late = Vec::new();
        for (r, f) in removed.iter().enumerate().filter(|(i, _)| !p.gone[*i]) {
            let target = folders.iter().find_map(|(from, to)| {
                let rest = f.path.strip_prefix(from.as_str())?.strip_prefix('/')?;
                let to = if to.is_empty() {
                    rest.to_owned()
                } else {
                    format!("{to}/{rest}")
                };
                open.get(to.as_str()).copied()
            });
            if let Some(a) = target {
                late.push((r, a));
            }
        }
        let mut used = HashSet::new();
        for (r, a) in late {
            if used.insert(a) {
                p.link(r, a, MovedBy::Folder);
            }
        }
    }

    let left_r = (0..removed.len()).filter(|i| !p.gone[*i]).collect();
    let left_a = (0..added.len()).filter(|i| !p.took[*i]).collect();
    (p.moves, left_r, left_a)
}

struct Pairing<'a> {
    removed: &'a [FileRef],
    added: &'a [FileRef],
    moves: Vec<Move>,
    gone: Vec<bool>,
    took: Vec<bool>,
}

impl Pairing<'_> {
    fn link(&mut self, r: usize, a: usize, by: MovedBy) {
        self.gone[r] = true;
        self.took[a] = true;
        self.moves.push(Move {
            from: self.removed[r].path.clone(),
            to: self.added[a].path.clone(),
            by,
            edited: self.removed[r].hash != self.added[a].hash,
        });
    }
}

/// Files with a permanent ID, by ID.
fn ids(files: &[FileRef]) -> HashMap<&str, Vec<usize>> {
    let mut m: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        if let Some(id) = f.id.as_deref() {
            m.entry(id).or_default().push(i);
        }
    }
    m
}

/// Some of the files, by file name.
fn names<'a>(ix: &[usize], files: &'a [FileRef]) -> HashMap<&'a str, Vec<usize>> {
    let mut m: HashMap<&str, Vec<usize>> = HashMap::new();
    for &i in ix {
        m.entry(name(&files[i].path)).or_default().push(i);
    }
    m
}

/// The last part of a path.
fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The folder move a file move implies: strip the parts both paths end with (at least the file
/// name); what's left on each side is the folder that moved. None for a rename in place, or when
/// the file name changed.
fn folder_move(m: &Move) -> Option<(String, String)> {
    let from: Vec<&str> = m.from.split('/').collect();
    let to: Vec<&str> = m.to.split('/').collect();
    let mut same = 0;
    while same < from.len().min(to.len()) && from[from.len() - 1 - same] == to[to.len() - 1 - same]
    {
        same += 1;
    }
    if same == 0 {
        return None;
    }
    let old = from[..from.len() - same].join("/");
    let new = to[..to.len() - same].join("/");
    // Both empty would be the same path; one empty is a move to or from the top.
    (old != new && !old.is_empty()).then_some((old, new))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(path: &str, hash: &str, id: Option<&str>) -> FileRef {
        FileRef {
            path: path.into(),
            hash: hash.into(),
            id: id.map(str::to_owned),
            size: if hash == "empty" { 0 } else { 10 },
        }
    }

    fn moves(removed: &[FileRef], added: &[FileRef]) -> Vec<(String, String, MovedBy)> {
        let mut m: Vec<_> = pair(removed, added)
            .0
            .into_iter()
            .map(|m| (m.from, m.to, m.by))
            .collect();
        m.sort();
        m
    }

    #[test]
    fn the_id_wins_even_when_the_text_changed() {
        let (m, r, a) = pair(
            &[f("a.md", "h1", Some("x"))],
            &[f("b/a2.md", "h2", Some("x"))],
        );
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].by, m[0].edited), (MovedBy::Id, true));
        assert!(r.is_empty() && a.is_empty());
    }

    #[test]
    fn unique_bytes_pair_and_shared_bytes_pair_by_name() {
        let got = moves(
            &[
                f("a.md", "h1", None),
                f("x/n.md", "dup", None),
                f("y/o.md", "dup", None),
            ],
            &[
                f("b.md", "h1", None),
                f("z/n.md", "dup", None),
                f("w/o.md", "dup", None),
            ],
        );
        assert_eq!(
            got,
            [
                ("a.md".into(), "b.md".into(), MovedBy::Content),
                ("x/n.md".into(), "z/n.md".into(), MovedBy::Content),
                ("y/o.md".into(), "w/o.md".into(), MovedBy::Content),
            ]
        );
    }

    #[test]
    fn a_moved_folder_brings_its_lookalike_files() {
        // Two .gitkeep files share their (empty) bytes and their name; the folder move pairs them.
        let got = moves(
            &[
                f("a/one.md", "h1", None),
                f("a/x/.gitkeep", "empty", None),
                f("a/y/.gitkeep", "empty", None),
                f("a/y/edited.md", "old", None),
            ],
            &[
                f("b/one.md", "h1", None),
                f("b/x/.gitkeep", "empty", None),
                f("b/y/.gitkeep", "empty", None),
                f("b/y/edited.md", "new", None),
            ],
        );
        assert_eq!(got.len(), 4, "{got:?}");
        assert!(got.iter().filter(|m| m.2 == MovedBy::Folder).count() == 3);
    }

    #[test]
    fn unrelated_files_stay_adds_and_removes() {
        let (m, r, a) = pair(
            &[f("a.md", "h1", None), f("e.md", "empty", None)],
            &[f("b.md", "h2", None), f("g.md", "empty", None)],
        );
        assert!(m.is_empty());
        assert_eq!((r, a), (vec![0, 1], vec![0, 1]));
    }

    #[test]
    fn folder_moves_come_from_the_shared_tail() {
        let m = |from: &str, to: &str| Move {
            from: from.into(),
            to: to.into(),
            by: MovedBy::Content,
            edited: false,
        };
        assert_eq!(
            folder_move(&m("a/x/f.md", "b/x/f.md")),
            Some(("a".into(), "b".into()))
        );
        assert_eq!(
            folder_move(&m("a/f.md", "f.md")),
            Some(("a".into(), String::new()))
        );
        assert_eq!(folder_move(&m("a/f.md", "a/g.md")), None);
        assert_eq!(folder_move(&m("f.md", "a/f.md")), None);
    }
}
