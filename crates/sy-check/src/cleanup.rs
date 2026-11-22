//! The clean-up scan (Stage L item L6.10; plan 18 §7.4, D264; journeys J6 and J7; screen SY-53).
//!
//! After an import, and any time after, the scan finds what to tidy in a workspace. Each finding
//! names its rule and carries one proposal. Nothing is deleted, and nothing is written here: the
//! service saves each proposal for a person to apply, with exact undo.
//!
//! | Rule | Finds | Proposal |
//! |---|---|---|
//! | `cleanup.duplicate` | exact copies (the same bytes); items that do the same job (L2.7's overlap detector) | archive the copy, with `superseded_by` (L7.1); or combine through chat (L2.8) |
//! | `cleanup.stale` | items past `valid_until`, `superseded_by` or `status: deprecated` (L7.4); copies behind their source (L2.5's drift audit) | archive; or decide in Sources |
//! | `cleanup.orphan` | items nothing links to and no agent app loaded within the window | archive |
//! | `cleanup.misplaced` | items the layout map puts in another folder | move, as a course correction (L3.7) |
//! | `cleanup.baton` | batons over 12 KB whose older history can move out | the `batons.size` fix |
//! | `cleanup.broken-link` | `[[links]]` whose target isn't there | point it at the file now there, or keep the words |
//!
//! **Safe to remove (D264).** An archive finding is ticked by default, and all of them are archived
//! in one step. The person isn't asked about each one. A finding is **held back** instead, and
//! never archived without a person, when archiving it could seriously damage the workspace: a
//! file agent apps read at start names it, a baton links to it, or an agent app loaded it within
//! the window. "Not loaded" needs a route log that runs at least [`Config::min_cover_days`]; with
//! a shorter one an orphan is held back too.
//!
//! **Settling an import's unsure items.** The holding area's sort (L6.9) leaves an item unsure when
//! its evidence is mixed or missing. [`settle`] runs the same rules over the holding area and
//! suggests a verdict where a rule is clear (an exact copy, a retired item, nothing links to it),
//! but never for an item an agent app loaded within the window. The person's word settles it.
//!
//! Reference: `docs/model/cleanup.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::Serialize;
use serde_json::Value;
use sy_index::{Dialect, Dialects, Index};
use sy_model::layout::Class;
use sy_model::node::NodeType;
use sy_model::sources::ItemKind;
use sy_write::archive::{self, Retire};
use sy_write::{Change, Proposal};

use crate::{Issue, Severity, Snapshot};

/// The rule ids, as each finding names them.
pub const DUPLICATE: &str = "cleanup.duplicate";
pub const STALE: &str = "cleanup.stale";
pub const ORPHAN: &str = "cleanup.orphan";
pub const MISPLACED: &str = "cleanup.misplaced";
pub const BATON: &str = "cleanup.baton";
pub const BROKEN_LINK: &str = "cleanup.broken-link";

/// How far back the evidence looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Config {
    /// Loaded or changed within this many days is in use.
    pub window_days: i64,
    /// A route log shorter than this can't show what isn't loaded.
    pub min_cover_days: i64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            window_days: 90,
            min_cover_days: 30,
        }
    }
}

/// Where an item belongs: its own path when the layout types it as its kind, else the folder the
/// layout map gives that kind. The service passes the holding area's placement (L6.9).
pub type Place<'a> = &'a dyn Fn(&str, ItemKind) -> String;

/// What the scan reads. Nothing here is written.
pub struct Inputs<'a> {
    pub root: &'a Path,
    /// Routed turns from the route log: `ts`, `host`, `targets`.
    pub routes: &'a [Value],
    pub now: DateTime<Utc>,
    /// The archive folder, workspace-relative.
    pub archive: &'a str,
    /// Each tracked path's last change, `YYYY-MM-DD`, from git (empty when there's no history).
    pub changed: &'a BTreeMap<String, String>,
    pub place: Option<Place<'a>>,
    /// Paths the person chose to keep: listed, never ticked.
    pub kept: &'a BTreeSet<String>,
    pub cfg: Config,
}

/// What a finding proposes.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[ts(export, rename = "CleanupRemedy")]
pub enum Remedy {
    /// Move it to the archive with provenance (L7.1).
    Archive {
        /// The item that replaced it, as a wikilink.
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        superseded_by: Option<String>,
    },
    /// Combine it with the others through chat (L2.8). `overlap` is the cluster the chat takes.
    Combine {
        with: Vec<String>,
        #[ts(type = "unknown")]
        overlap: Value,
    },
    /// Move it where the layout map puts it (a course correction, L3.7).
    Move { to: String },
    /// Move a baton's older history to `history/` (the `batons.size` fix).
    Trim,
    /// Point a broken link at the file now there, or, with none, keep its words without the link.
    Relink {
        link: String,
        #[ts(optional)]
        #[serde(skip_serializing_if = "Option::is_none")]
        to: Option<String>,
    },
    /// A copy behind its source: kept or put back in Sources (L2.5).
    Sources,
}

impl Remedy {
    fn archives(&self) -> bool {
        matches!(self, Remedy::Archive { .. })
    }
}

/// One thing to tidy.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CleanupFinding")]
pub struct Finding {
    /// `<group>:<path>`, stable across scans.
    pub id: String,
    /// The rule it breaks: `cleanup.orphan`…
    pub rule: String,
    /// Its group on the screen ([`GROUPS`]).
    pub group: String,
    /// The file the proposal starts from: a skill's `SKILL.md`, or the file.
    pub path: String,
    pub name: String,
    /// `skill`, `knowledge`…, or `file`.
    pub kind: String,
    /// One short line: "Last loaded 12 Jun", "Same as 03-skills/a".
    pub detail: String,
    /// Bytes on disk, every file of the item.
    #[ts(type = "number")]
    pub bytes: u64,
    /// Tokens it costs at every session start (a skill's name and description).
    #[ts(type = "number")]
    pub start_tokens: u64,
    pub remedy: Remedy,
    /// Ticked by default and archived in the one step.
    pub safe: bool,
    /// Why it is held back, when archiving it could damage the workspace.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
    /// The person chose to keep it.
    pub kept: bool,
    /// The last time an agent app loaded it, `YYYY-MM-DD`.
    #[ts(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_loaded: Option<String>,
}

/// One group of findings, as SY-53 lists them.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CleanupGroup")]
pub struct Group {
    pub key: String,
    pub rule: String,
    pub title: String,
    /// Its reason, in a few plain words.
    pub reason: String,
    pub count: usize,
    #[ts(type = "number")]
    pub bytes: u64,
    /// Its findings archive in the one step.
    pub archives: bool,
}

/// Each group: key, rule, title, reason. In the order the screen lists them.
pub const GROUPS: [(&str, &str, &str, &str); 8] = [
    (
        "orphan",
        ORPHAN,
        "Items nothing uses",
        "No links, not loaded in 90 days",
    ),
    (
        "stale",
        STALE,
        "Items past their date",
        "Expired, replaced or deprecated",
    ),
    (
        "copy",
        DUPLICATE,
        "Exact copies",
        "The same file lives elsewhere",
    ),
    (
        "alike",
        DUPLICATE,
        "Items that do the same job",
        "Combine them into one",
    ),
    (
        "misplaced",
        MISPLACED,
        "Items in the wrong folder",
        "The layout map puts them elsewhere",
    ),
    (
        "baton",
        BATON,
        "Batons over 12 KB",
        "Older history can move out",
    ),
    (
        "broken-link",
        BROKEN_LINK,
        "Broken links",
        "The target isn't there",
    ),
    (
        "behind",
        STALE,
        "Copies behind their source",
        "The source has changed",
    ),
];

/// The whole scan.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CleanupScan")]
pub struct Scan {
    /// When it ran, an ISO date-time.
    pub finished: String,
    /// Files checked.
    pub files: usize,
    pub groups: Vec<Group>,
    pub findings: Vec<Finding>,
    /// Findings safe to remove: ticked, archived in the one step.
    pub safe: usize,
    /// What archiving them frees: bytes, and tokens at every session start.
    #[ts(type = "number")]
    pub bytes: u64,
    #[ts(type = "number")]
    pub tokens: u64,
    /// The route log runs long enough to show what isn't loaded.
    pub route_log: bool,
    /// What the scan couldn't judge, in plain words.
    pub notes: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Reading the evidence

fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        return Some(t.with_timezone(&Utc));
    }
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|n| n.and_utc())
}

fn day(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d").to_string()
}

/// `12 Jun` from `2026-06-12`.
fn short_day(d: &str) -> String {
    parse_ts(d).map_or_else(|| d.to_owned(), |t| t.format("%-d %b").to_string())
}

fn under(target: &str, key: &str) -> bool {
    target == key || target.starts_with(&format!("{key}/"))
}

fn is_archived(path: &str, archive: &str) -> bool {
    archive::archived(path, archive) || path.starts_with("_archive/") || path.contains("/_archive/")
}

/// Files agent apps read at session start: naming an item there makes it reachable by every app.
fn is_entry(t: NodeType) -> bool {
    matches!(
        t,
        NodeType::Workspace | NodeType::Adapter | NodeType::Route | NodeType::Surface
    )
}

/// A link's target as keys to look up: as written, resolved from the linking file's folder, and
/// each with `.md`.
fn link_keys(source: &str, target: &str) -> Vec<String> {
    let t = sy_model::validity::target_of(target.trim());
    let t = t.split('#').next().unwrap_or("").trim().to_owned();
    if t.is_empty() || t.contains("://") {
        return Vec::new();
    }
    let mut out = vec![t.trim_start_matches("./").to_owned()];
    let dir = source.rsplit_once('/').map_or("", |(d, _)| d);
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    let mut ok = true;
    for p in t.split('/') {
        match p {
            "" | "." => {}
            ".." => ok &= parts.pop().is_some(),
            p => parts.push(p),
        }
    }
    if ok {
        out.push(parts.join("/"));
    }
    let more: Vec<String> = out
        .iter()
        .filter(|k| !k.ends_with(".md"))
        .map(|k| format!("{k}.md"))
        .collect();
    out.extend(more);
    out.sort();
    out.dedup();
    out
}

fn stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn kind_word(k: ItemKind) -> String {
    serde_json::to_value(k)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "file".to_owned())
}

/// One workspace item and what the scan learns about it.
struct Item {
    key: String,
    file: String,
    kind: ItemKind,
    name: String,
    hash: String,
    bytes: u64,
    start_tokens: u64,
    loads_recent: usize,
    last_loaded: Option<String>,
    named_by: BTreeSet<String>,
    batons: BTreeSet<String>,
    linked_from: BTreeSet<String>,
    changed: Option<String>,
    fm: Option<Value>,
}

fn size_of(root: &Path, file: &str) -> u64 {
    archive::files_of(root, file)
        .unwrap_or_else(|_| vec![file.to_owned()])
        .iter()
        .filter_map(|f| std::fs::metadata(root.join(f)).ok())
        .map(|m| m.len())
        .sum()
}

fn text_field(fm: Option<&Value>, k: &str) -> Option<String> {
    fm.and_then(|v| v.get(k))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

// ---------------------------------------------------------------------------------------------
// The scan

/// Runs every clean-up rule over the workspace at `i.root`. Reads only.
pub fn scan(i: &Inputs) -> Result<Scan, String> {
    let root = i.root;
    let files = sy_source::workspace::files(root);
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    let (dialect, _) = Dialects::builtin().detect_files(&refs);
    let mut ix = Index::open_in_memory(root, dialect.clone()).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    let snap = Snapshot::read(&ix)?;
    let schemas = sy_model::schema::Schemas::load()?;
    let report = crate::run_on(&snap, &schemas);
    scan_with(i, &snap, &report.issues, &dialect)
}

/// The scan over a snapshot the caller already read, with its checks' issues.
pub fn scan_with(
    i: &Inputs,
    snap: &Snapshot,
    issues: &[Issue],
    dialect: &dyn Dialect,
) -> Result<Scan, String> {
    let root = i.root;
    let today = day(i.now);
    let window_start = i.now - Duration::days(i.cfg.window_days);

    let typed: Vec<(&str, Option<NodeType>)> = snap
        .files
        .iter()
        .filter(|f| f.class != "excluded")
        .map(|f| match dialect.classify(&f.path) {
            Class::Typed { node_type, .. } => (f.path.as_str(), Some(node_type)),
            _ => (f.path.as_str(), None),
        })
        .collect();
    let type_of: BTreeMap<&str, NodeType> = typed
        .iter()
        .filter_map(|(f, t)| Some((*f, (*t)?)))
        .collect();
    let fm_of: BTreeMap<&str, &Value> = snap
        .files
        .iter()
        .filter_map(|f| Some((f.path.as_str(), f.frontmatter.as_ref()?)))
        .collect();

    // The items, outside the archive.
    let mut items: Vec<Item> = Vec::new();
    for w in sy_index::items::workspace_items(&typed) {
        if is_archived(&w.path, i.archive) {
            continue;
        }
        let fm = fm_of.get(w.file.as_str()).map(|v| (*v).clone());
        let listed = sy_index::items::workspace_listed(root, &w, fm.as_ref())?;
        let start_tokens = if w.kind == ItemKind::Skill {
            let words = listed.name.len() + listed.description.as_deref().map_or(0, str::len);
            (words as u64).div_ceil(4)
        } else {
            0
        };
        items.push(Item {
            bytes: size_of(root, &w.file),
            key: w.path.clone(),
            file: w.file.clone(),
            kind: w.kind,
            name: listed.name,
            hash: listed.hash.unwrap_or_default(),
            start_tokens,
            loads_recent: 0,
            last_loaded: None,
            named_by: BTreeSet::new(),
            batons: BTreeSet::new(),
            linked_from: BTreeSet::new(),
            changed: None,
            fm,
        });
    }

    // Loads, from the route log.
    let route_from = i
        .routes
        .iter()
        .filter_map(|r| r.get("ts").and_then(Value::as_str).and_then(parse_ts))
        .min();
    let route_log = route_from.is_some_and(|f| i.now - f >= Duration::days(i.cfg.min_cover_days));
    for r in i.routes {
        let Some(t) = r.get("ts").and_then(Value::as_str).and_then(parse_ts) else {
            continue;
        };
        let targets: Vec<&str> = r
            .get("targets")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        for it in &mut items {
            if targets.iter().any(|x| under(x, &it.key)) {
                if t >= window_start {
                    it.loads_recent += 1;
                }
                let d = day(t);
                if it.last_loaded.as_ref().is_none_or(|l| *l < d) {
                    it.last_loaded = Some(d);
                }
            }
        }
    }

    // Git: each item's last change.
    for it in &mut items {
        it.changed = i
            .changed
            .iter()
            .filter(|(p, _)| under(p, &it.key))
            .map(|(_, d)| d.clone())
            .max();
    }

    // Links: which item each edge points at, and from where.
    let mut lookup: BTreeMap<String, usize> = BTreeMap::new();
    for (n, it) in items.iter().enumerate() {
        for f in typed.iter().map(|(f, _)| *f).filter(|f| under(f, &it.key)) {
            lookup.entry(f.to_owned()).or_insert(n);
        }
        lookup.entry(it.key.clone()).or_insert(n);
        let s = if it.kind == ItemKind::Skill {
            stem(&it.key)
        } else {
            stem(&it.file)
        };
        lookup.entry(s).or_insert(n);
    }
    let resolve = |src: &str, target: &str| -> Option<usize> {
        link_keys(src, target).into_iter().find_map(|k| {
            lookup
                .get(&k)
                .or_else(|| lookup.get(&k.to_lowercase()))
                .or_else(|| lookup.get(&stem(&k)))
                .copied()
        })
    };
    for e in &snap.edges {
        if is_archived(&e.source, i.archive) {
            continue;
        }
        let Some(to) = resolve(&e.source, &e.target) else {
            continue;
        };
        if under(&e.source, &items[to].key) {
            continue;
        }
        if type_of.get(e.source.as_str()).is_some_and(|t| is_entry(*t)) {
            items[to].named_by.insert(e.source.clone());
        } else if crate::batons::is_baton(&e.source) {
            items[to].batons.insert(e.source.clone());
        } else {
            items[to].linked_from.insert(e.source.clone());
        }
    }

    // Why archiving an item could damage the workspace.
    let held_for = |it: &Item| -> Option<String> {
        if let Some(f) = it.named_by.iter().next() {
            return Some(format!("{f} names it"));
        }
        match it.batons.len() {
            0 => {}
            1 => return Some("A baton still links to it".to_owned()),
            n => return Some(format!("{n} batons still link to it")),
        }
        (it.loads_recent > 0).then(|| {
            format!(
                "Agent apps loaded it on {}",
                short_day(it.last_loaded.as_deref().unwrap_or_default())
            )
        })
    };

    let mut out: Vec<Finding> = Vec::new();
    let mut notes = Vec::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let finding = |group: &str,
                   rule: &str,
                   it: &Item,
                   detail: String,
                   remedy: Remedy,
                   held: Option<String>| Finding {
        id: format!("{group}:{}", it.key),
        rule: rule.to_owned(),
        group: group.to_owned(),
        path: it.file.clone(),
        name: it.name.clone(),
        kind: kind_word(it.kind),
        detail,
        bytes: it.bytes,
        start_tokens: it.start_tokens,
        safe: remedy.archives() && held.is_none() && !i.kept.contains(&it.file),
        kept: i.kept.contains(&it.file),
        remedy,
        held,
        last_loaded: it.last_loaded.clone(),
    };

    // Stale: retired by its own frontmatter (L7.4), or past its date.
    for it in &items {
        let fm = it.fm.as_ref();
        let status = fm
            .and_then(|v| {
                v.get("status")
                    .or_else(|| v.get("metadata").and_then(|m| m.get("status")))
            })
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_lowercase());
        let validity = fm.and_then(|v| sy_model::validity::Validity::of(v).ok());
        let by = validity.as_ref().and_then(|v| v.superseded_by.clone());
        let detail = if let Some(b) = &by {
            Some(format!(
                "Superseded by {}",
                sy_model::validity::target_of(b)
            ))
        } else if let Some(v) = validity
            .as_ref()
            .filter(|v| v.status(&today) == sy_model::validity::Status::Expired)
        {
            Some(format!(
                "Valid until {}",
                short_day(v.until.as_deref().unwrap_or_default())
            ))
        } else {
            status
                .filter(|s| {
                    ["deprecated", "archived", "retired", "superseded", "dead"]
                        .contains(&s.as_str())
                })
                .map(|s| format!("Its status says {s}"))
        };
        if let Some(d) = detail {
            let superseded_by = by.map(|b| {
                let t = sy_model::validity::target_of(&b);
                format!("[[{t}]]")
            });
            out.push(finding(
                "stale",
                STALE,
                it,
                d,
                Remedy::Archive { superseded_by },
                held_for(it),
            ));
            taken.insert(it.key.clone());
        }
    }

    // Exact copies: the same bytes. The copy that is used most stays.
    let mut by_hash: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (n, it) in items.iter().enumerate() {
        if !it.hash.is_empty() {
            by_hash.entry(&it.hash).or_default().push(n);
        }
    }
    let mut copies: BTreeSet<(usize, usize)> = BTreeSet::new();
    for group in by_hash.values().filter(|g| g.len() > 1) {
        let mut ranked = group.clone();
        ranked.sort_by_key(|n| {
            let it = &items[*n];
            (
                std::cmp::Reverse(it.named_by.len() + it.batons.len()),
                std::cmp::Reverse(it.loads_recent),
                std::cmp::Reverse(it.linked_from.len()),
                it.key.len(),
                it.key.clone(),
            )
        });
        let keep = &items[ranked[0]];
        for n in &ranked[1..] {
            copies.insert((ranked[0].min(*n), ranked[0].max(*n)));
            let it = &items[*n];
            if taken.contains(&it.key) {
                continue;
            }
            out.push(finding(
                "copy",
                DUPLICATE,
                it,
                format!("Same as {}", keep.key),
                Remedy::Archive {
                    superseded_by: Some(sy_model::validity::file_link(&keep.file)),
                },
                held_for(it),
            ));
            taken.insert(it.key.clone());
        }
    }

    // Items that do the same job: L2.7's detector, each item its own source so every pair is
    // compared.
    let candidates: Vec<sy_overlap::Candidate> = items
        .iter()
        .filter(|it| !taken.contains(&it.key))
        .filter_map(|it| {
            let text = it
                .file
                .ends_with(".md")
                .then(|| sy_model::text::read_to_string_capped(root.join(&it.file)).ok())
                .flatten()?;
            let (_, body) = sy_index::parse::split_frontmatter(&text);
            let triggers = it
                .fm
                .as_ref()
                .and_then(|v| v.get("triggers"))
                .map(|v| match v {
                    Value::Array(a) => a
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                    Value::String(s) => s.split(',').map(|p| p.trim().to_owned()).collect(),
                    _ => Vec::new(),
                })
                .unwrap_or_default();
            Some(sy_overlap::Candidate {
                source: it.key.clone(),
                path: it.key.clone(),
                kind: it.kind,
                name: it.name.clone(),
                description: text_field(it.fm.as_ref(), "description"),
                triggers,
                body: body.to_owned(),
            })
        })
        .collect();
    let found = sy_overlap::detect(
        &candidates,
        &sy_index::sources::SourceIndex::default(),
        &sy_overlap::EvidenceMap::new(),
        &sy_overlap::Options::new(i.now.to_rfc3339()),
    );
    let at: BTreeMap<&str, usize> = items
        .iter()
        .enumerate()
        .map(|(n, it)| (it.key.as_str(), n))
        .collect();
    for c in found
        .clusters
        .iter()
        .filter(|c| c.overlap.kind == sy_overlap::Kind::Duplicate)
    {
        let members: Vec<usize> = c
            .overlap
            .members
            .iter()
            .filter_map(|m| at.get(m.item.path.as_str()).copied())
            .collect();
        let Some((&first, rest)) = members.split_first() else {
            continue;
        };
        if rest.is_empty()
            || rest
                .iter()
                .all(|r| copies.contains(&(first.min(*r), first.max(*r))))
        {
            continue;
        }
        // Inside one workspace, short notes share links and headings. Two items do the same job
        // only when what they say they do agrees too: their name, triggers or description.
        let says = c.overlap.signals.iter().any(|a| {
            matches!(
                a.signal,
                sy_overlap::Signal::Name
                    | sy_overlap::Signal::Triggers
                    | sy_overlap::Signal::Description
            )
        });
        if !says {
            continue;
        }
        // The cluster as the combine chat takes it: every member from this workspace.
        let mut overlap = c.overlap.clone();
        for m in &mut overlap.members {
            m.item.source = "workspace".to_owned();
        }
        let refs: Vec<_> = overlap.members.iter().map(|m| m.item.clone()).collect();
        overlap.id = sy_overlap::cluster_id(&refs);
        let with: Vec<String> = rest.iter().map(|r| items[*r].key.clone()).collect();
        let it = &items[first];
        let mut f = finding(
            "alike",
            DUPLICATE,
            it,
            format!("Does the same job as {}", with.join(", ")),
            Remedy::Combine {
                with,
                overlap: serde_json::to_value(&overlap).map_err(|e| e.to_string())?,
            },
            None,
        );
        f.bytes = members.iter().map(|m| items[*m].bytes).sum();
        out.push(f);
    }

    // Orphans: nothing links to it, no app loaded it, and it hasn't changed lately.
    if route_from.is_none() {
        notes.push("No route log on this device, so nothing can be shown unused.".to_owned());
    } else if !route_log {
        notes.push(format!(
            "The route log began on {}; under {} days can't show what isn't loaded.",
            route_from.map(day).unwrap_or_default(),
            i.cfg.min_cover_days
        ));
    }
    for it in &items {
        if taken.contains(&it.key)
            || !it.named_by.is_empty()
            || !it.linked_from.is_empty()
            || it.loads_recent > 0
        {
            continue;
        }
        let recent = it
            .changed
            .as_deref()
            .and_then(parse_ts)
            .is_some_and(|t| t >= window_start);
        // With no route log, only git's silence speaks, and it never ticks an item on its own.
        if recent || (route_from.is_none() && it.changed.is_none()) {
            continue;
        }
        let detail = match (&it.last_loaded, &it.changed, route_from) {
            (Some(l), _, _) => format!("Last loaded {}", short_day(l)),
            (None, Some(c), None) => format!("Unchanged since {}", short_day(c)),
            _ => "Never loaded".to_owned(),
        };
        let held = held_for(it).or_else(|| {
            if route_from.is_none() {
                Some("No route log to show it isn't loaded".to_owned())
            } else {
                (!route_log).then(|| "The route log is too short to be sure".to_owned())
            }
        });
        out.push(finding(
            "orphan",
            ORPHAN,
            it,
            detail,
            Remedy::Archive {
                superseded_by: None,
            },
            held,
        ));
        taken.insert(it.key.clone());
    }

    // Misplaced: the layout map puts it elsewhere. A frontmatter `type` that differs from where
    // the file sits says which kind it is.
    if let Some(place) = i.place {
        // An item found by another rule may be misplaced too: each is its own proposal.
        for it in &items {
            let said = text_field(it.fm.as_ref(), "type")
                .and_then(|t| NodeType::from_frontmatter(&t).map(|(n, _)| n))
                .and_then(sy_index::items::item_kind)
                .filter(|_| it.kind != ItemKind::Skill);
            let kind = said.unwrap_or(it.kind);
            let to = place(&it.key, kind);
            if to == it.key || to.is_empty() {
                continue;
            }
            out.push(finding(
                "misplaced",
                MISPLACED,
                it,
                format!("Belongs in {}", to.rsplit_once('/').map_or("", |(d, _)| d)),
                Remedy::Move { to },
                None,
            ));
        }
    }

    // From the checks: batons over the limit, broken links, copies behind their source.
    let names: BTreeMap<String, String> = snap
        .files
        .iter()
        .filter(|f| f.class != "excluded" && !is_archived(&f.path, i.archive))
        .map(|f| {
            let s = if f.path.ends_with("/SKILL.md") {
                stem(f.path.trim_end_matches("/SKILL.md"))
            } else {
                stem(&f.path)
            };
            (s, f.path.clone())
        })
        .collect();
    let mut stems: BTreeMap<String, usize> = BTreeMap::new();
    for f in snap.files.iter().filter(|f| f.class != "excluded") {
        *stems.entry(stem(&f.path)).or_default() += 1;
    }
    let file_item = |path: &str| Item {
        key: path.to_owned(),
        file: path.to_owned(),
        kind: ItemKind::Folder,
        name: path.rsplit('/').next().unwrap_or(path).to_owned(),
        hash: String::new(),
        bytes: std::fs::metadata(root.join(path)).map_or(0, |m| m.len()),
        start_tokens: 0,
        loads_recent: 0,
        last_loaded: None,
        named_by: BTreeSet::new(),
        batons: BTreeSet::new(),
        linked_from: BTreeSet::new(),
        changed: None,
        fm: None,
    };
    for issue in issues {
        let Some(path) = issue.nodes.first() else {
            continue;
        };
        if is_archived(path, i.archive) {
            continue;
        }
        match issue.check.as_str() {
            "batons.size" if issue.fix_kind == "mechanical" => {
                let it = file_item(path);
                let mut f = finding(
                    "baton",
                    BATON,
                    &it,
                    format!("{} KB", it.bytes.div_ceil(1024)),
                    Remedy::Trim,
                    None,
                );
                f.kind = "baton".to_owned();
                out.push(f);
            }
            // Info: a broken link in an adopted copy, which keeps its pinned bytes.
            "links.resolve" if issue.severity == Severity::Info => {}
            "links.resolve" => {
                let Some(link) = issue
                    .summary
                    .split_once("[[")
                    .and_then(|(_, r)| r.split_once("]]"))
                    .map(|(l, _)| l.to_owned())
                else {
                    continue;
                };
                // The file now there: one file with the link's name, in the archive or elsewhere.
                let s = stem(&link);
                let to = (stems.get(&s) == Some(&1))
                    .then(|| names.get(&s).cloned())
                    .flatten()
                    .or_else(|| {
                        snap.files
                            .iter()
                            .filter(|f| is_archived(&f.path, i.archive) && stem(&f.path) == s)
                            .map(|f| f.path.clone())
                            .next()
                    })
                    .map(|p| {
                        p.strip_suffix("/SKILL.md")
                            .map(|d| d.rsplit('/').next().unwrap_or(d).to_owned())
                            .unwrap_or_else(|| p.strip_suffix(".md").unwrap_or(&p).to_owned())
                    });
                let it = file_item(path);
                let detail = match &to {
                    Some(t) => format!("[[{link}]] could point to {t}"),
                    None => format!("[[{link}]] has no target"),
                };
                let mut f = finding(
                    "broken-link",
                    BROKEN_LINK,
                    &it,
                    detail,
                    Remedy::Relink {
                        link: link.clone(),
                        to,
                    },
                    None,
                );
                f.id = format!("broken-link:{path}#{link}");
                f.kind = "link".to_owned();
                f.bytes = 0;
                out.push(f);
            }
            "sources.upstream-drift" if path != sy_model::sources::FILE => {
                let it = file_item(path);
                let mut f = finding(
                    "behind",
                    STALE,
                    &it,
                    issue.summary.clone(),
                    Remedy::Sources,
                    None,
                );
                f.kind = "copy".to_owned();
                out.push(f);
            }
            _ => {}
        }
    }

    // In the screen's order: by group, then path.
    let order = |g: &str| GROUPS.iter().position(|x| x.0 == g).unwrap_or(GROUPS.len());
    out.sort_by(|a, b| {
        order(&a.group)
            .cmp(&order(&b.group))
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.id.cmp(&b.id))
    });
    out.dedup_by(|a, b| a.id == b.id);
    let groups: Vec<Group> = GROUPS
        .iter()
        .filter_map(|(key, rule, title, reason)| {
            let mine: Vec<&Finding> = out.iter().filter(|f| f.group == *key).collect();
            (!mine.is_empty()).then(|| Group {
                key: (*key).to_owned(),
                rule: (*rule).to_owned(),
                title: (*title).to_owned(),
                reason: if *key == "orphan" {
                    format!("No links, not loaded in {} days", i.cfg.window_days)
                } else {
                    (*reason).to_owned()
                },
                count: mine.len(),
                bytes: mine.iter().map(|f| f.bytes).sum(),
                archives: mine.iter().all(|f| f.remedy.archives()),
            })
        })
        .collect();
    let safe: Vec<&Finding> = out.iter().filter(|f| f.safe).collect();
    Ok(Scan {
        finished: i.now.to_rfc3339(),
        files: snap.files.len(),
        safe: safe.len(),
        bytes: safe.iter().map(|f| f.bytes).sum(),
        tokens: safe.iter().map(|f| f.start_tokens).sum(),
        groups,
        findings: out,
        route_log,
        notes,
    })
}

// ---------------------------------------------------------------------------------------------
// Proposals

/// One proposal that archives every finding named, each with provenance (L7.1). Only archive
/// findings that aren't held back may go in it: a held one needs a person on its own.
pub fn archive_all(
    root: &Path,
    findings: &[&Finding],
    archive: &str,
    today: &str,
) -> Result<Proposal, String> {
    if findings.is_empty() {
        return Err("nothing to archive".to_owned());
    }
    let mut reasons: Vec<String> = Vec::new();
    for f in findings {
        if !f.remedy.archives() {
            return Err(format!("{} isn't archived: {}", f.path, f.detail));
        }
        if let Some(h) = &f.held {
            return Err(format!("{} is held back: {h}", f.path));
        }
        reasons.push(format!("clean-up scan, {}: {}", f.rule, f.detail));
    }
    let items: Vec<Retire> = findings
        .iter()
        .zip(&reasons)
        .map(|(f, reason)| Retire {
            path: &f.path,
            archive,
            today,
            valid_until: Some(today),
            superseded_by: match &f.remedy {
                Remedy::Archive { superseded_by } => superseded_by.as_deref(),
                _ => None,
            },
            reason,
        })
        .collect();
    let changes = archive::retire_all(root, &items)?;
    let n = findings.len();
    Ok(Proposal {
        title: if n == 1 {
            format!("Archive {}", findings[0].name)
        } else {
            format!("Archive {n} items from the clean-up scan")
        },
        why: format!(
            "The clean-up scan found {} dead or safe to remove (D264). Each moves to {archive} with a line in its log; nothing is deleted, and undo puts every byte back.",
            if n == 1 {
                "one item".to_owned()
            } else {
                format!("{n} items")
            }
        ),
        changes,
    })
}

/// The proposal for one finding that doesn't archive: a move, a baton's history moved out, or a
/// link put right. A combine is drafted through chat (L2.8) and a copy behind its source is
/// decided in Sources (L2.5), so neither has one here.
pub fn proposal(root: &Path, f: &Finding) -> Result<Proposal, String> {
    match &f.remedy {
        Remedy::Move { to } => moved(root, f, to),
        Remedy::Trim => trim(root, f),
        Remedy::Relink { link, to } => relink(root, f, link, to.as_deref()),
        Remedy::Archive { .. } => Err("an archive goes through archive_all".to_owned()),
        Remedy::Combine { .. } => Err("combining is drafted through chat".to_owned()),
        Remedy::Sources => Err("a copy behind its source is decided in Sources".to_owned()),
    }
}

fn read(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    let p = sy_write::proposal::inside(root, rel).map_err(|e| e.to_string())?;
    sy_model::text::read_capped(&p).map_err(|e| format!("{rel}: {e}"))
}

/// Every file of the item moves to `to` (a skill with its whole folder).
fn moved(root: &Path, f: &Finding, to: &str) -> Result<Proposal, String> {
    let (from_dir, to_dir) = match f.path.strip_suffix("/SKILL.md") {
        Some(dir) => (dir.to_owned(), to.trim_end_matches("/SKILL.md").to_owned()),
        None => (f.path.clone(), to.to_owned()),
    };
    let mut changes = Vec::new();
    for file in archive::files_of(root, &f.path)? {
        let dest = format!("{to_dir}{}", &file[from_dir.len()..]);
        if sy_write::proposal::inside(root, &dest)
            .map_err(|e| e.to_string())?
            .exists()
        {
            return Err(format!("{dest} is already there"));
        }
        let bytes = read(root, &file)?;
        changes.push(Change::new(&dest, Vec::new(), bytes.clone()));
        changes.push(Change::remove(&file, bytes));
    }
    Ok(Proposal {
        title: format!("Move {} to {to_dir}", f.name),
        why: format!(
            "The clean-up scan ({MISPLACED}): the layout map puts this {} in {}. Moving it keeps every byte; undo puts it back.",
            f.kind,
            to_dir.rsplit_once('/').map_or(to_dir.as_str(), |(d, _)| d)
        ),
        changes,
    })
}

/// The baton's `batons.size` fix: older history to `history/YYYY-MM.md`, by month.
fn trim(root: &Path, f: &Finding) -> Result<Proposal, String> {
    let files = sy_source::workspace::files(root);
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    let (dialect, _) = Dialects::builtin().detect_files(&refs);
    let mut ix = Index::open_in_memory(root, dialect).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    let snap = Snapshot::read(&ix)?;
    let mut issues = Vec::new();
    crate::batons::check(&snap, &mut issues);
    issues.retain(|i| i.check == "batons.size" && i.nodes.first() == Some(&f.path));
    if issues.is_empty() {
        return Err(format!("{} is no longer over the limit", f.path));
    }
    let fixed = crate::fixes::fixes(&snap, &issues, &sy_write::linter::Rules::load(root));
    if fixed.proposal.changes.is_empty() {
        return Err(format!("{}: nothing in it can move to history/", f.path));
    }
    if let Some(lost) = crate::batons::loses(&fixed.proposal.changes) {
        return Err(lost);
    }
    let limit = crate::batons::limit_for(&crate::batons::allowances(root), &f.path);
    Ok(Proposal {
        title: format!("Move {}'s older history to history/", f.path),
        why: format!(
            "The clean-up scan ({BATON}): the baton is {}, over the {} KB an agent reads at every start. Finished entries move whole to history/, by month; nothing is dropped.",
            f.detail,
            limit / 1024
        ),
        changes: fixed.proposal.changes,
    })
}

/// `[[link]]` and `[[link|words]]` in `text` pointed at `to`, or, with none, left as their words.
fn relinked(text: &str, link: &str, to: Option<&str>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let Some(len) = rest[start + 2..].find("]]") else {
            break;
        };
        let inner = &rest[start + 2..start + 2 + len];
        let (target, label) = match inner.split_once('|') {
            Some((t, l)) => (t, Some(l)),
            None => (inner, None),
        };
        let (base, part) = match target.split_once('#') {
            Some((b, p)) => (b, Some(p)),
            None => (target, None),
        };
        out.push_str(&rest[..start]);
        if base.trim() == link {
            match to {
                Some(t) => {
                    out.push_str("[[");
                    out.push_str(t);
                    if let Some(p) = part {
                        out.push('#');
                        out.push_str(p);
                    }
                    if let Some(l) = label {
                        out.push('|');
                        out.push_str(l);
                    }
                    out.push_str("]]");
                }
                None => out.push_str(label.unwrap_or(base).trim()),
            }
        } else {
            out.push_str(&rest[start..start + 2 + len + 2]);
        }
        rest = &rest[start + 2 + len + 2..];
    }
    out.push_str(rest);
    out
}

fn relink(root: &Path, f: &Finding, link: &str, to: Option<&str>) -> Result<Proposal, String> {
    let before = read(root, &f.path)?;
    let text = String::from_utf8(before.clone()).map_err(|_| format!("{} isn't text", f.path))?;
    let after = relinked(&text, link, to);
    if after == text {
        return Err(format!("{} no longer has [[{link}]]", f.path));
    }
    Ok(Proposal {
        title: match to {
            Some(t) => format!("Point [[{link}]] at {t} in {}", f.path),
            None => format!("Keep the words of [[{link}]] in {}", f.path),
        },
        why: match to {
            Some(t) => format!(
                "The clean-up scan ({BROKEN_LINK}): nothing is named {link} now, and {t} is the one file with that name."
            ),
            None => format!(
                "The clean-up scan ({BROKEN_LINK}): nothing is named {link}, so the link keeps its words and loses the brackets."
            ),
        },
        changes: vec![Change::new(&f.path, before, after.into_bytes())],
    })
}

// ---------------------------------------------------------------------------------------------
// Settling an import's unsure items

/// An unsure item from the holding area's sort.
pub struct Unsure<'a> {
    /// Its key in the holding area: a skill's folder, or the file.
    pub path: &'a str,
    /// An agent app loaded it within the window: it is never settled dead here.
    pub loaded: bool,
}

/// A verdict the scan suggests for an unsure item, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export, rename = "CleanupSettle")]
pub struct Settle {
    pub path: String,
    /// `dead`: what the person confirms with holding_overrule.
    pub verdict: String,
    pub rule: String,
    pub why: String,
}

/// The scan's suggestion for each unsure item a clear rule speaks to: an exact copy, a retired
/// item, or one nothing uses. Mixed evidence that includes a recent load stays with the person.
pub fn settle(scan: &Scan, unsure: &[Unsure]) -> Vec<Settle> {
    let mut out = Vec::new();
    for u in unsure.iter().filter(|u| !u.loaded) {
        let mine =
            |f: &&Finding| f.path == u.path || f.path.strip_suffix("/SKILL.md") == Some(u.path);
        let Some(f) = scan
            .findings
            .iter()
            .filter(mine)
            .find(|f| matches!(f.group.as_str(), "copy" | "stale" | "orphan"))
        else {
            continue;
        };
        out.push(Settle {
            path: u.path.to_owned(),
            verdict: "dead".to_owned(),
            rule: f.rule.clone(),
            why: f.detail.clone(),
        });
    }
    out
}

#[cfg(test)]
#[path = "cleanup_tests.rs"]
mod tests;
