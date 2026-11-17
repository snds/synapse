//! The live parser (Stage L item L3.1, plan 18 §5.1): the watcher's batches applied to the index,
//! re-reading only what changed, and saying what changed file by file.
//!
//! - **Only what changed is read.** Each batch is one targeted update ([`Index::update_delta`]).
//!   A folder in a batch is walked by the full walk's rules; a folder that's gone removes what
//!   it held. Ignored paths, paths inside `.git` or a nested repository, and an editor's temporary
//!   files cost a folder listing at most and are never parsed.
//! - **The whole workspace is walked only when it must be:** the system dropped events, an
//!   ignore file (`.gitignore`, `.ignore`) changed, or a nested repository appeared or went.
//! - **A move is seen as a move** ([`sy_index::delta`]), by permanent ID, by bytes or by a folder
//!   that moved, so a direction naming the old path can fail its check within one parse (exit
//!   test X8). A file removed in one batch and added in a later one, within [`WINDOW`], still
//!   pairs: a slow sync can split a move across batches.
//! - **The dialect is kept honest.** When files appear or go, the parser checks whether the
//!   workspace now fits a different dialect, and says so. Reopening the index under the new one
//!   (a rebuild of the cache) is the caller's choice.
//! - **Idle costs nothing.** The watcher's thread waits on the system's events; the parser does no
//!   work between batches.

use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use sy_index::{Delta, Detected, Dialects, FileRef, Index};

use crate::live::Change;
use crate::watch::Batch;

/// How long a removed file waits for its far end to show up in a later batch.
pub const WINDOW: Duration = Duration::from_secs(5);

/// What one batch did.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Update {
    /// What the app hears (the `change` event): the paths, whether everything was walked, the
    /// counts and the moves.
    pub change: Change,
    /// File by file, for directions, summaries and checks.
    pub delta: Delta,
    /// The workspace now fits a different dialect from the one the index reads it with.
    pub dialect: Option<DialectShift>,
}

/// The workspace's shape changed enough to fit another dialect.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DialectShift {
    /// The dialect the index reads with now.
    pub from: String,
    /// The one the files fit now, and why.
    pub to: Detected,
}

/// The live parser's memory between batches: removals that may yet turn out to be moves.
pub struct Parser {
    dialects: Dialects,
    window: Duration,
    recent: VecDeque<(Instant, FileRef)>,
}

impl Default for Parser {
    fn default() -> Self {
        Parser::new(Dialects::builtin())
    }
}

impl Parser {
    /// A parser that checks the workspace's fit against these dialects.
    pub fn new(dialects: Dialects) -> Self {
        Parser {
            dialects,
            window: WINDOW,
            recent: VecDeque::new(),
        }
    }

    /// The same, holding removals for `window` instead of [`WINDOW`].
    pub fn with_window(mut self, window: Duration) -> Self {
        self.window = window;
        self
    }

    /// Applies one batch to the index.
    pub fn apply(&mut self, ix: &mut Index, batch: &Batch) -> Result<Update, String> {
        // A nested repository's `.git` folder stands for the repository's folder.
        let paths: BTreeSet<&str> = batch
            .paths
            .iter()
            .map(|p| p.strip_suffix("/.git").unwrap_or(p))
            .collect();
        let walk_all = batch.overflow || paths.iter().any(|p| ignore_file(p));
        let rels: Vec<&str> = paths.into_iter().collect();
        let (mut report, mut delta) = if walk_all {
            ix.refresh_delta()
        } else {
            ix.update_delta(&rels)
        }
        .map_err(|e| e.to_string())?;
        self.pair_late(&mut delta, &mut report.moved);
        let dialect = if delta.reshaped() {
            self.refit(ix)?
        } else {
            None
        };
        Ok(Update {
            change: Change {
                paths: batch.paths.iter().cloned().collect(),
                full: delta.full,
                report,
            },
            delta,
            dialect,
        })
    }

    /// Pairs files added now with files removed by an earlier batch, then keeps this batch's
    /// unpaired removals for the next ones.
    fn pair_late(&mut self, delta: &mut Delta, moved: &mut Vec<(String, String)>) {
        let now = Instant::now();
        self.recent
            .retain(|(at, _)| now.duration_since(*at) < self.window);
        if !self.recent.is_empty() && !delta.added.is_empty() {
            // A path that went and came back is a change in place, not a move.
            let mut back = Vec::new();
            delta.added.retain(
                |a| match self.recent.iter().position(|(_, r)| r.path == a.path) {
                    Some(i) => {
                        let (_, r) = self.recent.remove(i).expect("found");
                        if r.hash != a.hash {
                            back.push(a.path.clone());
                        }
                        false
                    }
                    None => true,
                },
            );
            delta.changed.extend(back);
            let earlier: Vec<FileRef> = self.recent.iter().map(|(_, f)| f.clone()).collect();
            let (moves, left, kept) = sy_index::delta::pair(&earlier, &delta.added);
            if !moves.is_empty() {
                let left: BTreeSet<usize> = left.into_iter().collect();
                let mut i = 0;
                self.recent.retain(|_| {
                    i += 1;
                    left.contains(&(i - 1))
                });
                let added = std::mem::take(&mut delta.added);
                delta.added = kept.into_iter().map(|i| added[i].clone()).collect();
                moved.extend(moves.iter().map(|m| (m.from.clone(), m.to.clone())));
                delta.moved.extend(moves);
            }
        }
        self.recent
            .extend(delta.removed.iter().map(|f| (now, f.clone())));
    }

    /// The dialect the indexed files fit now, when it isn't the one the index reads with. Only a
    /// dialect from this parser's set is checked: an index opened with a plain layout map has
    /// chosen its shape.
    fn refit(&self, ix: &Index) -> Result<Option<DialectShift>, String> {
        let current = ix.dialect().id().to_owned();
        if self.dialects.get(&current).is_none() {
            return Ok(None);
        }
        let paths = ix.paths().map_err(|e| e.to_string())?;
        let files: Vec<&str> = paths.iter().map(String::as_str).collect();
        let (_, detected) = self.dialects.detect_files(&files);
        Ok((detected.dialect != current).then_some(DialectShift {
            from: current,
            to: detected,
        }))
    }
}

/// A file whose rules decide what the walk reads.
fn ignore_file(path: &str) -> bool {
    matches!(
        path.rsplit('/').next(),
        Some(".gitignore") | Some(".ignore")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sy_model::layout::Layout;

    const LAYOUT: &str =
        r#"{"name": "t", "layout": [{"match": "**/*.md", "type": "note"}], "exclude": []}"#;

    fn write(root: &std::path::Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn batch(paths: &[&str]) -> Batch {
        Batch {
            paths: paths.iter().map(|p| p.to_string()).collect(),
            overflow: false,
        }
    }

    fn open(root: &std::path::Path) -> Index {
        let mut ix = Index::open_in_memory(root, Layout::from_json(LAYOUT).unwrap()).unwrap();
        ix.refresh().unwrap();
        ix
    }

    #[test]
    fn a_move_split_across_batches_is_still_a_move() {
        let ws = tempfile::tempdir().unwrap();
        write(ws.path(), "a/note.md", "# Note\n");
        let mut ix = open(ws.path());
        let mut parser = Parser::default();
        std::fs::create_dir_all(ws.path().join("b")).unwrap();
        std::fs::rename(ws.path().join("a/note.md"), ws.path().join("b/note.md")).unwrap();
        let first = parser.apply(&mut ix, &batch(&["a/note.md"])).unwrap();
        assert_eq!(first.delta.removed.len(), 1);
        let second = parser.apply(&mut ix, &batch(&["b/note.md"])).unwrap();
        assert_eq!(second.delta.moved.len(), 1, "{:?}", second.delta);
        assert_eq!(second.delta.moved[0].from, "a/note.md");
        assert_eq!(second.change.report.moved.len(), 1);
        assert!(second.delta.added.is_empty());
    }

    #[test]
    fn a_late_add_after_the_window_is_an_add() {
        let ws = tempfile::tempdir().unwrap();
        write(ws.path(), "a.md", "# A\n");
        let mut ix = open(ws.path());
        let mut parser = Parser::default().with_window(Duration::ZERO);
        std::fs::rename(ws.path().join("a.md"), ws.path().join("b.md")).unwrap();
        parser.apply(&mut ix, &batch(&["a.md"])).unwrap();
        let second = parser.apply(&mut ix, &batch(&["b.md"])).unwrap();
        assert!(second.delta.moved.is_empty());
        assert_eq!(second.delta.added.len(), 1);
    }

    #[test]
    fn a_file_that_goes_and_comes_back_is_a_change() {
        let ws = tempfile::tempdir().unwrap();
        write(ws.path(), "a.md", "# A\n");
        let mut ix = open(ws.path());
        let mut parser = Parser::default();
        std::fs::remove_file(ws.path().join("a.md")).unwrap();
        parser.apply(&mut ix, &batch(&["a.md"])).unwrap();
        write(ws.path(), "a.md", "# A again\n");
        let u = parser.apply(&mut ix, &batch(&["a.md"])).unwrap();
        assert!(u.delta.moved.is_empty() && u.delta.added.is_empty());
        assert_eq!(u.delta.changed, ["a.md"]);
    }

    #[test]
    fn an_ignore_file_or_dropped_events_walk_everything() {
        let ws = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(ws.path().join(".git")).unwrap();
        write(ws.path(), "keep.md", "# K\n");
        write(ws.path(), "drop.md", "# D\n");
        let mut ix = open(ws.path());
        let mut parser = Parser::default();
        write(ws.path(), ".gitignore", "drop.md\n");
        let u = parser.apply(&mut ix, &batch(&[".gitignore"])).unwrap();
        assert!(u.change.full);
        assert!(
            !ix.contains("drop.md").unwrap(),
            "a newly ignored file leaves"
        );
        let u = parser
            .apply(
                &mut ix,
                &Batch {
                    paths: BTreeSet::new(),
                    overflow: true,
                },
            )
            .unwrap();
        assert!(u.change.full);
    }

    #[test]
    fn a_nested_repositorys_git_folder_stands_for_the_repository() {
        let ws = tempfile::tempdir().unwrap();
        write(ws.path(), "sub/a.md", "# A\n");
        let mut ix = open(ws.path());
        let mut parser = Parser::default();
        std::fs::create_dir_all(ws.path().join("sub/.git")).unwrap();
        let u = parser.apply(&mut ix, &batch(&["sub/.git"])).unwrap();
        assert!(u.change.full);
        assert_eq!(ix.nested_repos().unwrap(), ["sub"]);
        assert!(!ix.contains("sub/a.md").unwrap());
    }

    #[test]
    fn a_new_shape_says_which_dialect_it_fits() {
        let ws = tempfile::tempdir().unwrap();
        write(ws.path(), "notes/a.md", "# A\n");
        let dialects = Dialects::builtin();
        let neutral = dialects.fallback();
        let mut ix = Index::open_in_memory(ws.path(), neutral).unwrap();
        ix.refresh().unwrap();
        let mut parser = Parser::new(dialects);
        // An edit in place never re-checks the shape.
        write(ws.path(), "notes/a.md", "# A, edited\n");
        let u = parser.apply(&mut ix, &batch(&["notes/a.md"])).unwrap();
        assert!(u.dialect.is_none());
        // PARA's folders arrive.
        write(ws.path(), "Areas/health.md", "# Health\n");
        write(ws.path(), "Resources/r.md", "# R\n");
        write(ws.path(), "Projects/p.md", "# P\n");
        let u = parser
            .apply(&mut ix, &batch(&["Areas", "Resources", "Projects"]))
            .unwrap();
        let shift = u.dialect.expect("the shape changed");
        assert_eq!(shift.from, "neutral");
        assert_eq!(shift.to.dialect, "para");
    }

    #[test]
    fn a_plain_layout_map_is_never_re_fitted() {
        let ws = tempfile::tempdir().unwrap();
        let mut ix = open(ws.path());
        let mut parser = Parser::default();
        write(ws.path(), "Areas/a.md", "# A\n");
        write(ws.path(), "Resources/r.md", "# R\n");
        write(ws.path(), "Projects/p.md", "# P\n");
        let u = parser
            .apply(&mut ix, &batch(&["Areas", "Resources", "Projects"]))
            .unwrap();
        assert!(u.dialect.is_none());
    }
}
