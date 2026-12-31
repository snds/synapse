//! The SQLite index: files and their classes, identities, titles, frontmatter, edges and text,
//! with FTS5 full-text search. It is a cache in the app's data folder, rebuilt from files at any
//! time and never written inside the workspace (architecture §1).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};

use rayon::prelude::*;
use rusqlite::{Connection, OptionalExtension, params};
use sy_model::layout::{Class, Layout};

use crate::delta::{self, Delta, FileRef};
use crate::dialect::Dialect;
use crate::links::{Names, Resolved};
use crate::parse::{self, Frontmatter};

/// Bumped when the table layout changes, or when a file is read into different rows (an unchanged
/// file keeps the edges it was given); an older index is dropped and rebuilt (it's a cache).
const SCHEMA_VERSION: &str = "4";

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Sql(rusqlite::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "file error: {e}"),
            Error::Sql(e) => write!(f, "index error: {e}"),
        }
    }
}

impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Sql(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// What one refresh or update did.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Report {
    /// Files seen on disk (refresh) or asked about (update).
    pub seen: usize,
    /// Files read and parsed because they were new or changed.
    pub parsed: usize,
    pub unchanged: usize,
    pub removed: usize,
    /// (old path, new path) pairs: files that moved, recognized by permanent ID, by their bytes or
    /// by a folder that moved (the `delta` module).
    pub moved: Vec<(String, String)>,
    /// Sent as a plain JSON number, so TypeScript gets `number`, not `bigint`.
    #[ts(type = "number")]
    pub millis: u64,
}

/// The "100% accounted for" numbers (model v1, `coverage.accounted`).
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Coverage {
    pub files: usize,
    pub typed: usize,
    pub excluded: usize,
    pub unknown: usize,
    pub markdown_with_frontmatter: usize,
    pub frontmatter_invalid: usize,
    pub edges: usize,
    pub links: usize,
    /// Folders with their own `.git` inside the workspace: separate projects, never walked into.
    pub nested_repos: usize,
}

/// One indexed file: its layout class (`typed`, `excluded` or `unknown`), node type, permanent ID
/// and title.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export)]
pub struct NodeInfo {
    pub class: String,
    pub node_type: Option<String>,
    pub id: Option<String>,
    pub title: Option<String>,
}

pub struct Index {
    pub(crate) conn: Connection,
    pub(crate) root: PathBuf,
    dialect: Arc<dyn Dialect>,
}

pub(crate) struct Stat {
    pub(crate) rel: String,
    size: i64,
    mtime: i64,
}

struct Row {
    stat: Stat,
    hash: Vec<u8>,
    class: &'static str,
    node_type: Option<String>,
    subtype: Option<String>,
    reason: Option<String>,
    /// The bytes match what the index already has (only the modified time changed).
    same: bool,
    parsed: Option<parse::Parsed>,
}

impl Index {
    /// Where the index for `root` lives: the app's local data folder, keyed by the workspace's
    /// canonical path. macOS: ~/Library/Application Support/design.snds.sy/index/;
    /// Windows: %LOCALAPPDATA%\snds\sy\data\index\ (D37 identifiers, never the brand).
    pub fn default_path(root: &Path) -> Option<PathBuf> {
        let canonical = root.canonicalize().ok()?;
        let key = blake3::hash(canonical.to_string_lossy().as_bytes()).to_hex();
        Some(default_dir()?.join(format!("{}.sqlite", &key[..16])))
    }

    /// Opens (or creates) an index. It caches workspace text, so the file is readable by the user
    /// only, and so is its folder when the index created it or it's the app's own (item 11).
    ///
    /// `dialect` classifies the files: a [`Layout`] on its own, or one picked by
    /// [`crate::Dialects::detect`].
    pub fn open(db: &Path, root: &Path, dialect: impl Dialect + 'static) -> Result<Self> {
        if let Some(dir) = db.parent() {
            let fresh = !dir.exists();
            std::fs::create_dir_all(dir)?;
            if fresh || default_dir().is_some_and(|d| d == dir) {
                private(dir, 0o700);
            }
            if default_dir().is_some_and(|d| d == dir) {
                exclude_from_backups(dir);
            }
        }
        let conn = Connection::open(db)?;
        private(db, 0o600); // before the WAL files exist, which SQLite creates with its mode
        let ix = Self::setup(conn, root, Arc::new(dialect))?;
        for suffix in ["-wal", "-shm"] {
            let mut p = db.as_os_str().to_owned();
            p.push(suffix);
            private(Path::new(&p), 0o600);
        }
        Ok(ix)
    }

    pub fn open_in_memory(root: &Path, dialect: impl Dialect + 'static) -> Result<Self> {
        Self::setup(Connection::open_in_memory()?, root, Arc::new(dialect))
    }

    fn setup(conn: Connection, root: &Path, dialect: Arc<dyn Dialect>) -> Result<Self> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        conn.execute_batch("CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT)")?;
        // History, not cache: kept when the cache's tables are rebuilt.
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS check_runs(
               rowid INTEGER PRIMARY KEY, at TEXT NOT NULL,
               critical INTEGER, high INTEGER, medium INTEGER, low INTEGER, info INTEGER)",
        )?;
        prepare(&conn, dialect.as_ref())?;
        crate::items::setup(&conn)?;
        Ok(Self {
            conn,
            root: root.to_path_buf(),
            dialect,
        })
    }

    /// Brings the index up to date with the whole workspace. Only new or changed files (by size
    /// and modified time, then content hash) are read and parsed.
    pub fn refresh(&mut self) -> Result<Report> {
        Ok(self.refresh_delta()?.0)
    }

    /// [`Index::refresh`], and what it did file by file.
    pub fn refresh_delta(&mut self) -> Result<(Report, Delta)> {
        let start = Instant::now();
        let (stats, nested) = self.walk();
        self.conn.execute("DELETE FROM boundaries", [])?;
        for path in &nested {
            self.conn.execute(
                "INSERT INTO boundaries VALUES (?1, 'nested repository: a separate project')",
                [path],
            )?;
        }
        let known = self.known()?;
        let seen: HashSet<&str> = stats.iter().map(|s| s.rel.as_str()).collect();
        let removed: Vec<String> = known
            .keys()
            .filter(|k| !seen.contains(k.as_str()))
            .cloned()
            .collect();
        let (changed, unchanged): (Vec<Stat>, Vec<Stat>) = stats.into_iter().partition(|s| {
            known
                .get(&s.rel)
                .is_none_or(|k| k.size != s.size || k.mtime != s.mtime)
        });
        let (mut report, mut delta) = self.apply(changed, &removed, &known)?;
        report.seen += unchanged.len();
        report.unchanged += unchanged.len();
        report.millis = start.elapsed().as_millis() as u64;
        delta.full = true;
        Ok((report, delta))
    }

    /// Updates just these workspace-relative paths (`/` separators), for the file watcher.
    /// A path that no longer exists is removed.
    pub fn update_paths(&mut self, rels: &[&str]) -> Result<Report> {
        let start = Instant::now();
        let known = self.known()?;
        let mut changed = Vec::new();
        let mut removed = Vec::new();
        for rel in rels {
            // Not following symlinks, as the walk doesn't: a link is never read as a file.
            match std::fs::symlink_metadata(self.root.join(rel)) {
                Ok(m) if m.is_file() && self.walkable(rel) => {
                    changed.push(stat(rel.to_string(), &m));
                }
                _ if known.contains_key(*rel) => removed.push(rel.to_string()),
                _ => {}
            }
        }
        let (mut report, _) = self.apply(changed, &removed, &known)?;
        report.millis = start.elapsed().as_millis() as u64;
        Ok(report)
    }

    /// Updates just what these workspace-relative paths cover, for the live parser (Stage L L3.1),
    /// and says what changed file by file. Unlike [`Index::update_paths`], a path may name a
    /// folder: one that exists is walked by the full walk's rules, and the files the index holds
    /// under one that's gone are removed. So a folder that moves is one update, and its files are
    /// seen as moves.
    ///
    /// Paths the full walk wouldn't read (ignored, inside `.git` or a nested repository) are
    /// skipped, and so is a path that's gone and was never indexed (an editor's temporary file).
    /// When a nested repository appears or goes, the whole workspace is walked instead, since
    /// its boundary decides what the index holds.
    pub fn update_delta(&mut self, rels: &[&str]) -> Result<(Report, Delta)> {
        let start = Instant::now();
        let boundaries: Vec<String> = self.nested_repos()?;
        let mut lister = Lister::default();
        let mut found: BTreeMap<String, Stat> = BTreeMap::new();
        let mut gone: BTreeSet<String> = BTreeSet::new();
        let plain = |rel: &str| {
            !rel.is_empty()
                && Path::new(rel)
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)))
        };
        let rels: BTreeSet<&str> = rels.iter().copied().filter(|r| plain(r)).collect();
        for rel in rels {
            if let Some(b) = boundaries
                .iter()
                .find(|b| rel == b.as_str() || under(rel, b))
            {
                if rel == b && !self.root.join(b).join(".git").exists() {
                    return self.refresh_delta(); // a nested repository went away
                }
                continue; // inside a separate project
            }
            match std::fs::symlink_metadata(self.root.join(rel)) {
                Ok(m) if m.is_file() => {
                    if self.walkable_with(rel, &mut lister) {
                        found.insert(rel.to_owned(), stat(rel.to_owned(), &m));
                    } else {
                        gone.insert(rel.to_owned());
                    }
                }
                Ok(m) if m.is_dir() && self.walkable_with(rel, &mut lister) => {
                    if self.root.join(rel).join(".git").exists() {
                        return self.refresh_delta(); // a nested repository appeared
                    }
                    let (stats, nested) = walk_from(&self.root, rel);
                    if !nested.is_empty() {
                        return self.refresh_delta();
                    }
                    for s in stats {
                        found.insert(s.rel.clone(), s);
                    }
                    gone.extend(self.paths_under(rel)?);
                }
                // A folder the walk skips, a link, or nothing there any more.
                _ => {
                    gone.insert(rel.to_owned());
                    gone.extend(self.paths_under(rel)?);
                }
            }
        }
        let wanted: Vec<&str> = found
            .keys()
            .chain(gone.iter())
            .map(String::as_str)
            .collect();
        let known = self.known_of(&wanted)?;
        // Only what the index holds can be removed; what's still on disk stays.
        let removed: Vec<String> = gone
            .into_iter()
            .filter(|p| known.contains_key(p) && !found.contains_key(p))
            .collect();
        let (changed, unchanged): (Vec<Stat>, Vec<Stat>) = found.into_values().partition(|s| {
            known
                .get(&s.rel)
                .is_none_or(|k| k.size != s.size || k.mtime != s.mtime)
        });
        let (mut report, delta) = self.apply(changed, &removed, &known)?;
        report.seen += unchanged.len();
        report.unchanged += unchanged.len();
        report.millis = start.elapsed().as_millis() as u64;
        Ok((report, delta))
    }

    /// Every indexed path, in order: a cheap list for picking a dialect.
    pub fn paths(&self) -> Result<Vec<String>> {
        let mut st = self.conn.prepare("SELECT path FROM files ORDER BY path")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The indexed paths inside a folder.
    fn paths_under(&self, dir: &str) -> Result<Vec<String>> {
        // Every path under `dir/` sorts between `dir/` and `dir0` ('0' follows '/').
        let mut st = self
            .conn
            .prepare("SELECT path FROM files WHERE path >= ?1 AND path < ?2")?;
        let rows = st.query_map([format!("{dir}/"), format!("{dir}0")], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Records one run of the checks: when (RFC 3339), and its issue counts from critical to info.
    /// Only the latest thousand runs are kept.
    pub fn record_run(&self, at: &str, counts: [usize; 5]) -> Result<()> {
        let c = counts.map(|n| n as i64);
        self.conn.execute(
            "INSERT INTO check_runs(at, critical, high, medium, low, info) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![at, c[0], c[1], c[2], c[3], c[4]],
        )?;
        self.conn.execute(
            "DELETE FROM check_runs WHERE rowid <= (SELECT max(rowid) FROM check_runs) - 1000",
            [],
        )?;
        Ok(())
    }

    /// The latest runs of the checks, newest first.
    pub fn runs(&self, limit: usize) -> Result<Vec<Run>> {
        let mut st = self.conn.prepare(
            "SELECT at, critical, high, medium, low, info FROM check_runs ORDER BY rowid DESC LIMIT ?1",
        )?;
        let rows = st.query_map([limit as i64], |r| {
            Ok(Run {
                at: r.get(0)?,
                critical: r.get::<_, i64>(1)? as usize,
                high: r.get::<_, i64>(2)? as usize,
                medium: r.get::<_, i64>(3)? as usize,
                low: r.get::<_, i64>(4)? as usize,
                info: r.get::<_, i64>(5)? as usize,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// True when the index holds this file.
    pub fn contains(&self, rel: &str) -> Result<bool> {
        let n: i64 =
            self.conn
                .query_row("SELECT count(*) FROM files WHERE path = ?1", [rel], |r| {
                    r.get(0)
                })?;
        Ok(n > 0)
    }

    /// True when a full walk would read this path: a plain relative path, outside `.git` and
    /// nested repositories (D86), and not ignored. Each folder on the way, and then the file, must
    /// be one the walker yields from its parent, so the ignore rules come from the walker itself
    /// and a targeted update never disagrees with a full walk.
    pub fn walkable(&self, rel: &str) -> bool {
        self.walkable_with(rel, &mut Lister::default())
    }

    /// [`Index::walkable`], remembering each folder's listing, so a burst of paths in the same
    /// folders lists each folder once.
    fn walkable_with(&self, rel: &str, lister: &mut Lister) -> bool {
        use std::path::Component;
        let path = Path::new(rel);
        if rel.is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
            return false;
        }
        let mut dir = self.root.clone();
        let parts: Vec<_> = path.components().collect();
        for (i, part) in parts.iter().enumerate() {
            let next = dir.join(part);
            let yielded = lister.yields(&self.root, &dir, &next);
            let last = i + 1 == parts.len();
            if !yielded || part.as_os_str() == ".git" || (!last && next.join(".git").exists()) {
                return false;
            }
            dir = next;
        }
        true
    }

    pub fn coverage(&self) -> Result<Coverage> {
        let count = |sql: &str| -> Result<usize> {
            Ok(self.conn.query_row(sql, [], |r| r.get::<_, i64>(0))? as usize)
        };
        Ok(Coverage {
            files: count("SELECT count(*) FROM files")?,
            typed: count("SELECT count(*) FROM files WHERE class='typed'")?,
            excluded: count("SELECT count(*) FROM files WHERE class='excluded'")?,
            unknown: count("SELECT count(*) FROM files WHERE class='unknown'")?,
            markdown_with_frontmatter: count(
                "SELECT count(*) FROM files WHERE fm_status IN ('ok','invalid')",
            )?,
            frontmatter_invalid: count("SELECT count(*) FROM files WHERE fm_status='invalid'")?,
            edges: count("SELECT count(*) FROM edges WHERE kind NOT IN ('link','embed')")?,
            links: count("SELECT count(*) FROM edges WHERE kind IN ('link','embed')")?,
            nested_repos: count("SELECT count(*) FROM boundaries")?,
        })
    }

    /// Nested repositories found by the last refresh: folders with their own `.git`, which belong in
    /// the Projects folder (model v1, D62) and are never walked into.
    pub fn nested_repos(&self) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT path FROM boundaries ORDER BY path")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Full-text search over titles and text: (path, title), best first.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<(String, Option<String>)>> {
        let mut st = self.conn.prepare(
            "SELECT f.path, f.title FROM fts JOIN files f ON f.rowid = fts.rowid WHERE fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = st.query_map(params![query, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Files whose frontmatter no YAML reader accepts: (path, message).
    pub fn invalid_frontmatter(&self) -> Result<Vec<(String, String)>> {
        let mut st = self
            .conn
            .prepare("SELECT path, fm_error FROM files WHERE fm_status='invalid' ORDER BY path")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// What the index holds for one path.
    pub fn node(&self, rel: &str) -> Result<Option<NodeInfo>> {
        Ok(self
            .conn
            .query_row(
                "SELECT class, node_type, id, title FROM files WHERE path = ?1",
                [rel],
                |r| {
                    Ok(NodeInfo {
                        class: r.get(0)?,
                        node_type: r.get(1)?,
                        id: r.get(2)?,
                        title: r.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    /// The workspace folder this index describes.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The layout it reads files with: the dialect's full layout map.
    pub fn layout(&self) -> &Layout {
        self.dialect.layout()
    }

    /// The dialect it reads files with.
    pub fn dialect(&self) -> &dyn Dialect {
        self.dialect.as_ref()
    }

    /// Reads the workspace with another dialect from now on (Stage L L3.2: the live parser follows
    /// a [`crate::Detected`] shift). The files cache is rebuilt, since each file's class may
    /// differ, then the whole workspace is read again; the delta lists every file as added.
    /// History (check runs) and every other source's items are kept.
    pub fn reopen_as(&mut self, dialect: Arc<dyn Dialect>) -> Result<(Report, Delta)> {
        prepare(&self.conn, dialect.as_ref())?;
        self.dialect = dialect;
        self.refresh_delta()
    }

    /// Every indexed file, by path, as the checks read it.
    pub fn files(&self) -> Result<Vec<FileRow>> {
        let mut st = self.conn.prepare(
            "SELECT path, class, node_type, subtype, id, title, fm_status, fm_error, frontmatter, size
             FROM files ORDER BY path",
        )?;
        let rows = st.query_map([], |r| {
            let fm: Option<String> = r.get(8)?;
            Ok(FileRow {
                path: r.get(0)?,
                class: r.get(1)?,
                node_type: r.get(2)?,
                subtype: r.get(3)?,
                id: r.get(4)?,
                title: r.get(5)?,
                fm_status: r.get(6)?,
                fm_error: r.get(7)?,
                frontmatter: fm.and_then(|t| serde_json::from_str(&t).ok()),
                size: r.get::<_, i64>(9)? as u64,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The index's hash: blake3 over every file's path and content hash, in path order. Two
    /// indexes of the same bytes agree; any change to a file's text, or a file added or removed,
    /// changes it. Modified times don't count. A harness plan is keyed by it (Stage H, H1).
    pub fn content_hash(&self) -> Result<String> {
        let mut st = self
            .conn
            .prepare("SELECT path, hash FROM files ORDER BY path")?;
        let mut h = blake3::Hasher::new();
        let rows = st.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<Vec<u8>>>(1)?))
        })?;
        for row in rows {
            let (path, hash) = row?;
            h.update(path.as_bytes());
            h.update(&[0]);
            h.update(hash.as_deref().unwrap_or_default());
            h.update(&[0]);
        }
        Ok(h.finalize().to_hex().to_string())
    }

    /// Every edge and link, by source path, in the order the file declares them.
    pub fn edges(&self) -> Result<Vec<EdgeRow>> {
        let mut st = self.conn.prepare(
            "SELECT f.path, e.kind, e.target, e.origin, e.wiki, e.heading, e.block, e.alias, e.line
             FROM edges e JOIN files f ON f.rowid = e.file
             ORDER BY f.path, e.rowid",
        )?;
        let rows = st.query_map([], |r| {
            Ok(EdgeRow {
                source: r.get(0)?,
                kind: r.get(1)?,
                target: r.get(2)?,
                origin: r.get(3)?,
                wiki: r.get(4)?,
                heading: r.get(5)?,
                block: r.get(6)?,
                alias: r.get(7)?,
                line: r.get::<_, Option<i64>>(8)?.map(|n| n as usize),
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Every file and the names links can use for it, ready to resolve with.
    pub fn names(&self) -> Result<Names> {
        let mut aliases: HashMap<String, Vec<String>> = HashMap::new();
        let mut st = self
            .conn
            .prepare("SELECT f.path, a.name FROM aliases a JOIN files f ON f.rowid = a.file")?;
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (path, name) = row?;
            aliases.entry(path).or_default().push(name);
        }
        let mut names = Names::default();
        let mut st = self.conn.prepare("SELECT path, id FROM files")?;
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (path, id): (String, Option<String>) = row?;
            names.add(&path, aliases.remove(&path).unwrap_or_default());
            if let Some(id) = id {
                names.add_id(&path, id);
            }
        }
        Ok(names)
    }
}

/// Makes the files cache fit this dialect: the tables are dropped and made again when the schema
/// or the dialect changed (an unchanged file keeps the class it was given, so a new dialect means
/// reading everything again).
fn prepare(conn: &Connection, dialect: &dyn Dialect) -> Result<()> {
    let version: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key='schema'", [], |r| {
            r.get(0)
        })
        .optional()?;
    // The dialect decides each file's class, and an unchanged file keeps the class it was given;
    // so a different one (an update that adds a rule) rebuilds the cache, as a schema does. A
    // bare layout map's fingerprint is the layout itself, as it was before dialects.
    let layout_now = blake3::hash(dialect.fingerprint().as_bytes())
        .to_hex()
        .to_string();
    let layout_was: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key='layout'", [], |r| {
            r.get(0)
        })
        .optional()?;
    if version.as_deref() != Some(SCHEMA_VERSION) || layout_was.as_deref() != Some(&layout_now) {
        conn.execute_batch(
        "DROP TABLE IF EXISTS edges; DROP TABLE IF EXISTS aliases; DROP TABLE IF EXISTS fts; DROP TABLE IF EXISTS files; DROP TABLE IF EXISTS boundaries;
         CREATE TABLE files(
           rowid INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, class TEXT NOT NULL,
           node_type TEXT, subtype TEXT, reason TEXT, size INTEGER, mtime INTEGER, hash BLOB,
           id TEXT, title TEXT, fm_status TEXT, fm_error TEXT, frontmatter TEXT, binary INTEGER);
         CREATE INDEX files_id ON files(id);
         CREATE TABLE edges(file INTEGER NOT NULL, kind TEXT NOT NULL, target TEXT NOT NULL, origin TEXT NOT NULL,
           wiki INTEGER NOT NULL, heading TEXT, block TEXT, alias TEXT, line INTEGER);
         CREATE TABLE aliases(file INTEGER NOT NULL, name TEXT NOT NULL);
         CREATE INDEX aliases_file ON aliases(file);
         CREATE INDEX edges_file ON edges(file);
         CREATE INDEX edges_target ON edges(target);
         CREATE VIRTUAL TABLE fts USING fts5(title, body, tokenize='unicode61 remove_diacritics 2');
         CREATE TABLE boundaries(path TEXT PRIMARY KEY, reason TEXT NOT NULL);",
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO meta VALUES ('schema', ?1)",
            [SCHEMA_VERSION],
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO meta VALUES ('layout', ?1)",
            [&layout_now],
        )?;
    }
    Ok(())
}

/// One run of the checks, for Health's history (Stage 2 item 7).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Run {
    pub at: String,
    pub critical: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    pub info: usize,
}

/// One indexed file, as the checks read it.
#[derive(Debug, Clone, PartialEq)]
pub struct FileRow {
    pub path: String,
    /// `typed`, `excluded` or `unknown`.
    pub class: String,
    pub node_type: Option<String>,
    pub subtype: Option<String>,
    pub id: Option<String>,
    pub title: Option<String>,
    /// `ok`, `invalid`, or none when the file has no frontmatter.
    pub fm_status: Option<String>,
    pub fm_error: Option<String>,
    /// The parsed frontmatter, when it parsed.
    pub frontmatter: Option<serde_json::Value>,
    /// Bytes. A file over `sy_model::text::READ_MAX` is indexed by path and hash only.
    pub size: u64,
}

/// One edge from a file's frontmatter, or a link in its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeRow {
    pub source: String,
    /// An edge kind (`hub`, `prerequisite`…), or `link` and `embed` for links in the text.
    pub kind: String,
    pub target: String,
    /// The field that declared it, or `body` for a link in the text.
    pub origin: String,
    /// A `[[wikilink]]` or a frontmatter name, which resolves by name; else a Markdown link's
    /// address.
    pub wiki: bool,
    /// The `#heading` or `#^block` a link points at, and the `|alias` it shows.
    pub heading: Option<String>,
    pub block: Option<String>,
    pub alias: Option<String>,
    /// The link's line, 1-based; none for a frontmatter field.
    pub line: Option<usize>,
}

impl EdgeRow {
    /// Where it goes.
    pub fn resolve(&self, names: &Names) -> Resolved {
        if !self.wiki {
            return names.resolve_address(&self.target, &self.source);
        }
        if self.origin == "body" {
            names.resolve(&self.target, &self.source)
        } else {
            names.resolve_field(&self.target, &self.source)
        }
    }
}

impl Index {
    fn walk(&self) -> (Vec<Stat>, Vec<String>) {
        walk(&self.root)
    }

    /// What the index holds for just these paths.
    fn known_of(&self, paths: &[&str]) -> Result<HashMap<String, Known>> {
        let mut st = self
            .conn
            .prepare_cached("SELECT size, mtime, hash, id FROM files WHERE path = ?1")?;
        let mut out = HashMap::new();
        for p in paths {
            if let Some(k) = st
                .query_row([p], |r| {
                    Ok(Known {
                        size: r.get(0)?,
                        mtime: r.get(1)?,
                        hash: r.get(2)?,
                        id: r.get(3)?,
                    })
                })
                .optional()?
            {
                out.insert((*p).to_owned(), k);
            }
        }
        Ok(out)
    }

    fn known(&self) -> Result<HashMap<String, Known>> {
        let mut st = self
            .conn
            .prepare("SELECT path, size, mtime, hash, id FROM files")?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Known {
                    size: r.get(1)?,
                    mtime: r.get(2)?,
                    hash: r.get(3)?,
                    id: r.get(4)?,
                },
            ))
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    fn apply(
        &mut self,
        changed: Vec<Stat>,
        removed: &[String],
        known: &HashMap<String, Known>,
    ) -> Result<(Report, Delta)> {
        let root = self.root.clone();
        let dialect = &self.dialect;
        // Read, hash, classify and parse in parallel. A file whose bytes didn't change (only its
        // modified time did) is recorded without re-parsing.
        let rows: Vec<Option<Row>> = changed
            .into_par_iter()
            .map(|s| {
                // A file over the read limit is hashed as a stream and never parsed.
                let too_large = s.size as u64 > sy_model::text::READ_MAX;
                let bytes = if too_large {
                    Vec::new()
                } else {
                    std::fs::read(root.join(&s.rel)).ok()?
                };
                let hash = if too_large {
                    let mut h = blake3::Hasher::new();
                    h.update_reader(std::fs::File::open(root.join(&s.rel)).ok()?)
                        .ok()?;
                    h.finalize().as_bytes().to_vec()
                } else {
                    blake3::hash(&bytes).as_bytes().to_vec()
                };
                let same = known
                    .get(&s.rel)
                    .is_some_and(|k| k.hash.as_deref() == Some(hash.as_slice()));
                let (class, node_type, subtype, reason) = match dialect.classify(&s.rel) {
                    Class::Typed { node_type, subtype } => {
                        ("typed", Some(node_type), subtype.map(str::to_owned), None)
                    }
                    Class::Excluded { reason } => ("excluded", None, None, Some(reason.to_owned())),
                    Class::Unknown => ("unknown", None, None, None),
                };
                let parsed = (!same && class != "excluded").then(|| {
                    if too_large {
                        parse::Parsed::unread()
                    } else {
                        parse::parse(&s.rel, &bytes, node_type)
                    }
                });
                Some(Row {
                    stat: s,
                    hash,
                    class,
                    node_type: node_type.map(|t| t.as_str().to_owned()),
                    subtype,
                    reason,
                    same,
                    parsed,
                })
            })
            .collect();
        let rows: Vec<Row> = rows.into_iter().flatten().collect();

        // What changed, file by file; then moves: a removed file showing up at a new path.
        let hex = |h: &[u8]| h.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let gone: Vec<FileRef> = removed
            .iter()
            .map(|p| {
                let k = known.get(p);
                FileRef {
                    path: p.clone(),
                    hash: k
                        .and_then(|k| k.hash.as_deref())
                        .map(hex)
                        .unwrap_or_default(),
                    id: k.and_then(|k| k.id.clone()),
                    size: k.map_or(0, |k| k.size as u64),
                }
            })
            .collect();
        let mut born = Vec::new();
        let mut changed_paths = Vec::new();
        for r in &rows {
            if !known.contains_key(&r.stat.rel) {
                born.push(FileRef {
                    path: r.stat.rel.clone(),
                    hash: hex(&r.hash),
                    id: r.parsed.as_ref().and_then(|p| p.id.clone()),
                    size: r.stat.size as u64,
                });
            } else if !r.same {
                changed_paths.push(r.stat.rel.clone());
            }
        }
        let (moves, left_gone, left_born) = delta::pair(&gone, &born);
        let delta = Delta {
            added: left_born.into_iter().map(|i| born[i].clone()).collect(),
            changed: changed_paths,
            removed: left_gone.into_iter().map(|i| gone[i].clone()).collect(),
            moved: moves,
            full: false,
        };

        let mut report = Report {
            seen: rows.len() + removed.len(),
            removed: removed.len(),
            moved: delta
                .moved
                .iter()
                .map(|m| (m.from.clone(), m.to.clone()))
                .collect(),
            ..Default::default()
        };
        let tx = self.conn.transaction()?;
        for p in removed {
            if let Some(rowid) = tx
                .query_row("SELECT rowid FROM files WHERE path=?1", [p], |r| {
                    r.get::<_, i64>(0)
                })
                .optional()?
            {
                tx.execute("DELETE FROM edges WHERE file=?1", [rowid])?;
                tx.execute("DELETE FROM aliases WHERE file=?1", [rowid])?;
                tx.execute("DELETE FROM fts WHERE rowid=?1", [rowid])?;
                tx.execute("DELETE FROM files WHERE rowid=?1", [rowid])?;
            }
        }
        for r in rows {
            let Some(p) = r.parsed else {
                // Unchanged bytes (or an excluded file): refresh the stat and class only.
                tx.execute(
                    "INSERT INTO files(path, class, node_type, subtype, reason, size, mtime, hash) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
                     ON CONFLICT(path) DO UPDATE SET class=?2, node_type=?3, subtype=?4, reason=?5, size=?6, mtime=?7, hash=?8",
                    params![r.stat.rel, r.class, r.node_type, r.subtype, r.reason, r.stat.size, r.stat.mtime, r.hash],
                )?;
                if r.same {
                    report.unchanged += 1
                } else {
                    report.parsed += 1
                }
                continue;
            };
            let (fm_status, fm_error, fm_json) = match &p.frontmatter {
                Frontmatter::None => (None, None, None),
                Frontmatter::Ok(v) => (Some("ok"), None, Some(v.to_string())),
                Frontmatter::Invalid(e) => (Some("invalid"), Some(e.clone()), None),
            };
            let rowid: i64 = tx.query_row(
                "INSERT INTO files(path, class, node_type, subtype, reason, size, mtime, hash, id, title, fm_status, fm_error, frontmatter, binary)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)
                 ON CONFLICT(path) DO UPDATE SET class=?2, node_type=?3, subtype=?4, reason=?5, size=?6, mtime=?7, hash=?8,
                   id=?9, title=?10, fm_status=?11, fm_error=?12, frontmatter=?13, binary=?14
                 RETURNING rowid",
                params![r.stat.rel, r.class, r.node_type, r.subtype, r.reason, r.stat.size, r.stat.mtime, r.hash,
                        p.id, p.title, fm_status, fm_error, fm_json, p.binary],
                |row| row.get(0),
            )?;
            tx.execute("DELETE FROM edges WHERE file=?1", [rowid])?;
            tx.execute("DELETE FROM aliases WHERE file=?1", [rowid])?;
            tx.execute("DELETE FROM fts WHERE rowid=?1", [rowid])?;
            for l in &p.links {
                tx.execute(
                    "INSERT INTO edges VALUES (?1,?2,?3,'body',?4,?5,?6,?7,?8)",
                    params![
                        rowid,
                        l.kind,
                        l.target,
                        l.wiki,
                        l.heading,
                        l.block,
                        l.alias,
                        l.line as i64
                    ],
                )?;
            }
            for a in &p.aliases {
                tx.execute("INSERT INTO aliases VALUES (?1,?2)", params![rowid, a])?;
            }
            for e in &p.edges {
                tx.execute(
                    "INSERT INTO edges VALUES (?1,?2,?3,?4,1,NULL,NULL,NULL,NULL)",
                    params![rowid, e.kind.as_str(), e.target, e.origin],
                )?;
            }
            if let Some(text) = &p.text {
                tx.execute(
                    "INSERT INTO fts(rowid, title, body) VALUES (?1,?2,?3)",
                    params![rowid, p.title, text],
                )?;
            }
            report.parsed += 1;
        }
        tx.commit()?;
        Ok((report, delta))
    }
}

/// Every file to index, plus the nested repositories met on the way. A folder holding its own
/// `.git` is a separate project: it is recorded once and never walked into, so its code and
/// files stay out of this workspace's index.
pub(crate) fn walk(root: &Path) -> (Vec<Stat>, Vec<String>) {
    walk_from(root, "")
}

/// [`walk`] from one folder inside the workspace (`""` for all of it), by the same rules: ignore
/// files in the folders above count, as they do for the full walk.
pub(crate) fn walk_from(root: &Path, rel: &str) -> (Vec<Stat>, Vec<String>) {
    let base = root.to_path_buf();
    let start = if rel.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    };
    let nested = Arc::new(std::sync::Mutex::new(Vec::new()));
    let found = nested.clone();
    let above = Above::new(root, &start);
    let walker = walker(root, &start)
        .filter_entry(move |e| {
            if e.file_name() == ".git" || above.ignores(e) {
                return false;
            }
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            if is_dir && e.depth() > 0 && e.path().join(".git").exists() {
                if let Some(rel) = relative(&base, e.path()) {
                    found.lock().unwrap().push(rel);
                }
                return false;
            }
            true
        })
        .build();
    let stats = walker
        .flatten()
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
        .filter_map(|e| {
            let rel = relative(root, e.path())?;
            e.metadata().ok().map(|m| stat(rel, &m))
        })
        .collect();
    let nested = std::mem::take(&mut *nested.lock().unwrap());
    (stats, nested)
}

/// The walker every read of a workspace starts from, at `start` inside `root`.
///
/// In a git repository the usual ignore rules hold. A workspace without git keeps its own
/// `.gitignore` files all the same: Create's wall around `06-context/personal.md` is one of them,
/// and without this the file would be indexed and reach an agent. Only the workspace's rules count
/// then, nothing above its folder. Starting below `root`, pair it with [`Above`].
pub fn walker(root: &Path, start: &Path) -> ignore::WalkBuilder {
    let mut b = ignore::WalkBuilder::new(start);
    b.hidden(false);
    if !in_git(root) {
        b.require_git(false).parents(false);
    }
    b
}

/// True when `root` is in a git repository, its own or one around it.
fn in_git(root: &Path) -> bool {
    root.ancestors().any(|d| d.join(".git").exists())
}

/// The ignore files between a workspace without git and the folder a walk starts in, deepest
/// first. Empty in a git repository, where the walker reads them itself.
struct Above(Vec<ignore::gitignore::Gitignore>);

impl Above {
    fn new(root: &Path, start: &Path) -> Above {
        if start == root || in_git(root) {
            return Above(Vec::new());
        }
        Above(
            start
                .ancestors()
                .skip(1)
                .take_while(|d| d.starts_with(root))
                .map(|d| {
                    let mut b = ignore::gitignore::GitignoreBuilder::new(d);
                    // The last match wins, and `.ignore` outranks `.gitignore`. A missing file
                    // adds no rule.
                    b.add(d.join(".gitignore"));
                    b.add(d.join(".ignore"));
                    b.build()
                        .unwrap_or_else(|_| ignore::gitignore::Gitignore::empty())
                })
                .collect(),
        )
    }

    fn ignores(&self, e: &ignore::DirEntry) -> bool {
        let is_dir = e.file_type().is_some_and(|t| t.is_dir());
        self.0
            .iter()
            .map(|g| g.matched(e.path(), is_dir))
            .find(|m| !m.is_none())
            .is_some_and(|m| m.is_ignore())
    }
}

/// Folder listings as the walker yields them, each read once.
#[derive(Default)]
struct Lister {
    seen: HashMap<PathBuf, HashSet<PathBuf>>,
}

impl Lister {
    /// True when the walker, listing `dir`, yields `child`.
    fn yields(&mut self, root: &Path, dir: &Path, child: &Path) -> bool {
        self.seen
            .entry(dir.to_path_buf())
            .or_insert_with(|| {
                let above = Above::new(root, dir);
                walker(root, dir)
                    .max_depth(Some(1))
                    .build()
                    .flatten()
                    .filter(|e| e.depth() == 1 && !above.ignores(e))
                    .map(|e| e.path().to_path_buf())
                    .collect()
            })
            .contains(child)
    }
}

/// True when `path` is inside the folder `dir`.
fn under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir).is_some_and(|r| r.starts_with('/'))
}

struct Known {
    size: i64,
    mtime: i64,
    hash: Option<Vec<u8>>,
    id: Option<String>,
}

/// The app's own folder for indexes.
fn default_dir() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("design", "snds", "sy")?;
    Some(dirs.data_local_dir().join("index"))
}

/// Keeps the app's index folder out of backups: it's a cache, rebuilt from the workspace, and it
/// holds workspace text (Stage 1 security review). On the Mac that's Time Machine's own exclusion,
/// set once; a marker file records it. Windows' backup tools leave local app data out by default.
fn exclude_from_backups(dir: &Path) {
    #[cfg(target_os = "macos")]
    {
        let marker = dir.join(".backup-excluded");
        if marker.exists() {
            return;
        }
        let done = std::process::Command::new("tmutil")
            .arg("addexclusion")
            .arg(dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if done {
            let _ = std::fs::write(
                &marker,
                "excluded from Time Machine by tmutil addexclusion\n",
            );
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = dir;
}

/// Narrows a file's or folder's permissions to the user (Unix). On Windows the app's data folder
/// is already the user's own.
fn private(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.exists() {
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
        }
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

fn stat(rel: String, m: &std::fs::Metadata) -> Stat {
    let mtime = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as i64);
    Stat {
        rel,
        size: m.len() as i64,
        mtime,
    }
}

/// Workspace-relative path with `/` separators on every OS, or None for a path outside the root.
fn relative(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}
