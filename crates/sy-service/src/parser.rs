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
//!   workspace now fits a different dialect, and says so. It then reopens the index under the new
//!   one (a rebuild of the cache), at most once per [`FOLLOW_GAP`], so a workspace on the edge
//!   between two shapes can't make it rebuild over and over (Stage L L3.2). A shift inside the gap
//!   is reported but not followed, and is checked again on the next batch that adds or removes
//!   files. [`Parser::holding_dialect`] turns following off. An index opened with a plain layout
//!   map has chosen its shape, so it is never re-checked at all.
//! - **One index over every source** (Stage L L3.2). After each batch the workspace's items are
//!   brought up to date ([`Index::sync_items`]): only the items a change touched are hashed again,
//!   and a change to `sources.lock` re-reads the switches.
//! - **Idle costs nothing.** The watcher's thread waits on the system's events; the parser does no
//!   work between batches.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sy_index::{Delta, Detected, Dialect, Dialects, FileRef, Index, ItemsChange};

use crate::live::Change;
use crate::watch::Batch;

/// How long a removed file waits for its far end to show up in a later batch.
pub const WINDOW: Duration = Duration::from_secs(5);

/// The least time between two dialect switches.
pub const FOLLOW_GAP: Duration = Duration::from_secs(10 * 60);

/// What one batch did.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Update {
    /// What the app hears (the `change` event): the paths, whether everything was walked, the
    /// counts and the moves.
    pub change: Change,
    /// File by file, for directions, summaries and checks.
    pub delta: Delta,
    /// The workspace now fits a different dialect from the one the index read it with.
    pub dialect: Option<DialectShift>,
    /// The workspace's items this batch added, removed or changed in the one index.
    pub items: ItemsChange,
}

/// The workspace's shape changed enough to fit another dialect.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DialectShift {
    /// The dialect the index reads with now.
    pub from: String,
    /// The one the files fit now, and why.
    pub to: Detected,
    /// The index now reads with `to`: its cache was rebuilt and every file read again. False
    /// when following is off, or the last switch was less than [`FOLLOW_GAP`] ago.
    pub reopened: bool,
}

/// The live parser's memory between batches: removals that may yet turn out to be moves.
pub struct Parser {
    dialects: Dialects,
    window: Duration,
    recent: VecDeque<(Instant, FileRef)>,
    /// The least time between dialect switches; none when the parser never switches.
    follow: Option<Duration>,
    switched: Option<Instant>,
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
            follow: Some(FOLLOW_GAP),
            switched: None,
        }
    }

    /// The same, never switching the index's dialect: a shift is only reported.
    pub fn holding_dialect(mut self) -> Self {
        self.follow = None;
        self
    }

    /// The same, switching at most once per `gap` instead of [`FOLLOW_GAP`].
    pub fn following_every(mut self, gap: Duration) -> Self {
        self.follow = Some(gap);
        self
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
        let mut dialect = None;
        if delta.reshaped()
            && let Some((to, mut shift)) = self.refit(ix)?
        {
            let now = Instant::now();
            let due = self
                .follow
                .is_some_and(|gap| self.switched.is_none_or(|t| now.duration_since(t) >= gap));
            if due {
                // Every file is read again under the new dialect; the update reports that walk.
                let (r, d) = ix.reopen_as(to).map_err(|e| e.to_string())?;
                (report, delta) = (r, d);
                self.recent.clear();
                self.switched = Some(now);
                shift.reopened = true;
            }
            dialect = Some(shift);
        }
        let items = ix.sync_items(Some(&delta)).map_err(|e| e.to_string())?;
        Ok(Update {
            change: Change {
                paths: batch.paths.iter().cloned().collect(),
                full: delta.full,
                report,
            },
            delta,
            dialect,
            items,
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
    fn refit(&self, ix: &Index) -> Result<Option<Refit>, String> {
        let current = ix.dialect().id().to_owned();
        if self.dialects.get(&current).is_none() {
            return Ok(None);
        }
        let paths = ix.paths().map_err(|e| e.to_string())?;
        let files: Vec<&str> = paths.iter().map(String::as_str).collect();
        let (to, detected) = self.dialects.detect_files(&files);
        Ok((detected.dialect != current).then_some((
            to,
            DialectShift {
                from: current,
                to: detected,
                reopened: false,
            },
        )))
    }
}

/// A dialect the files fit now, and the shift to report.
type Refit = (Arc<dyn Dialect>, DialectShift);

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
        // The parser follows: the index now reads PARA, every file read again.
        assert!(shift.reopened);
        assert_eq!(ix.dialect().id(), "para");
        assert!(u.delta.full && u.change.full);
        assert!(ix.contains("notes/a.md").unwrap());

        // Inside the gap, a second shift is reported but not followed.
        for f in ["Areas/health.md", "Resources/r.md", "Projects/p.md"] {
            std::fs::remove_file(ws.path().join(f)).unwrap();
        }
        let u = parser
            .apply(&mut ix, &batch(&["Areas", "Resources", "Projects"]))
            .unwrap();
        let shift = u.dialect.expect("the shape changed back");
        assert!(!shift.reopened);
        assert_eq!(ix.dialect().id(), "para");
    }

    #[test]
    fn a_parser_holding_its_dialect_only_reports_a_shift() {
        let ws = tempfile::tempdir().unwrap();
        write(ws.path(), "notes/a.md", "# A\n");
        let dialects = Dialects::builtin();
        let mut ix = Index::open_in_memory(ws.path(), dialects.fallback()).unwrap();
        ix.refresh().unwrap();
        let mut parser = Parser::new(dialects).holding_dialect();
        write(ws.path(), "Areas/health.md", "# Health\n");
        write(ws.path(), "Resources/r.md", "# R\n");
        write(ws.path(), "Projects/p.md", "# P\n");
        let u = parser
            .apply(&mut ix, &batch(&["Areas", "Resources", "Projects"]))
            .unwrap();
        assert!(!u.dialect.expect("reported").reopened);
        assert_eq!(ix.dialect().id(), "neutral");
    }

    #[test]
    fn each_batch_brings_the_workspaces_items_up_to_date() {
        // Stage L L3.2: the one index's workspace items follow the watcher.
        let ws = tempfile::tempdir().unwrap();
        write(ws.path(), "skills/pdf/SKILL.md", "# PDF\n");
        let dialects = Dialects::builtin();
        let mut ix = Index::open_in_memory(ws.path(), dialects.fallback()).unwrap();
        ix.refresh().unwrap();
        let mut parser = Parser::new(dialects);
        write(ws.path(), "skills/xlsx/SKILL.md", "# XLSX\n");
        let u = parser.apply(&mut ix, &batch(&["skills/xlsx"])).unwrap();
        // The first sync reads every item; both skills are new to the one index.
        assert_eq!(u.items.added.len(), 2, "{:?}", u.items);
        write(ws.path(), "skills/pdf/notes.md", "# Notes\n");
        let u = parser
            .apply(&mut ix, &batch(&["skills/pdf/notes.md"]))
            .unwrap();
        assert_eq!(u.items.changed.len(), 1, "{:?}", u.items);
        assert_eq!(u.items.changed[0].path, "skills/pdf");
        let pdf = ix.item("workspace", "skills/pdf").unwrap().unwrap();
        assert!(pdf.live);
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
