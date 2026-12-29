//! Import through the holding area (Stage L item L6.9; plan 18 §7.4, D242, D243, D264; journey
//! J6; screens SY-100 to SY-104; exit test X17).
//!
//! An experienced user's workspace comes in through a holding area. Stage 3's Import made the
//! read-only snapshot ([`crate::snapshot`]); this module does the rest:
//!
//! 1. **Connect** ([`connect`]): the snapshot becomes a `holding-area` source in `sources.lock`,
//!    muted. Its originals are never touched: the snapshot is a copy, and the original folder is
//!    only read (its fingerprints are checked again at the end, [`fingerprints`]).
//! 2. **Sort** ([`sort`]): every item is **live**, **dead** or **unsure**, from evidence, not a
//!    questionnaire: the route log (what agent apps loaded, and which apps), the change ledger's
//!    verdicts, git history, the item's own frontmatter, and links from the files agent apps read
//!    at start or from items that are live. Dead needs clear evidence: a route log long enough to
//!    show it isn't loaded, or a verdict or status that says so. Mixed or missing evidence is
//!    unsure, never dead (J6's named risk is a wrong dead verdict).
//! 3. **Map the layout** ([`layout_map`]): each top folder of the holding area, the kind it maps
//!    to, how sure, and why. The person's own folder names are kept wherever the workspace's
//!    dialect types them the same way.
//! 4. **Promote in batches** ([`batches`], [`promote`]): live items, grouped by kind, each one
//!    through the adopt gate (hidden text stops it; every hook, MCP server and script needs a yes),
//!    and each batch is one proposal: the items' bytes, copied exactly, and their pins in
//!    `sources.lock` (the snapshot's commit and the item's hash: its provenance).
//! 5. **Dead items stay** in the holding area. They are switched off in its source entry, and the
//!    record beside the snapshot ([`Record`], `<snapshot>.holding.json`) keeps each one with its
//!    hash, pin and evidence. Nobody is asked about them one by one (D264); the clean-up scan
//!    (L6.10) archives them together.
//!
//! The holding area is never listened to (L2.3): nothing in it changes, so there's nothing to hear.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sy_index::{Dialect, Dialects, Index};
use sy_model::layout::Class;
use sy_model::node::NodeType;
use sy_model::sources::{ItemKind, Source, SourceKind, SourcesLock};
use sy_source::adopt::{self, Answer, Ask, Gate};
use sy_write::{Change, Proposal};

/// How far back the evidence looks, and how long a route log must run before "not loaded" counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// An item loaded or changed within this many days is live.
    pub window_days: i64,
    /// A route log shorter than this can't show an item isn't used.
    pub min_cover_days: i64,
    /// The most items one batch holds.
    pub batch_max: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            window_days: 90,
            min_cover_days: 30,
            batch_max: 40,
        }
    }
}

/// What the sort reads. Nothing here is written.
pub struct Inputs<'a> {
    /// The holding area: the read-only snapshot.
    pub snapshot: &'a Path,
    /// The original folder, read for its git history and fingerprints only. With none, the
    /// manifest's source is used when it is a git workspace.
    pub original: Option<&'a Path>,
    /// Routed turns from the route log (`sy_harness::changes::read_routes`): `ts`, `host`,
    /// `session`, `targets`.
    pub routes: &'a [Value],
    pub now: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Live,
    Dead,
    Unsure,
}

impl Verdict {
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Live => "Live",
            Verdict::Dead => "Dead",
            Verdict::Unsure => "Unsure",
        }
    }
}

/// What the route log says about one item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loads {
    /// Routed turns that reached it within the window.
    pub recent: usize,
    /// Routed turns that reached it, all told.
    pub total: usize,
    /// The last one, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// The agent apps that loaded it (`claude-code`, `cursor`…).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<String>,
}

/// Every piece of evidence for one item, each as a plain line too.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub loads: Loads,
    /// The last commit that changed it, `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<String>,
    /// The change ledger's latest verdict on a change that fires it, and its day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledger: Option<(String, String)>,
    /// Its frontmatter retires it: `status: deprecated`, a `valid_until` that has passed, a
    /// `superseded_by`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired: Option<String>,
    /// Files agent apps read at start (the contract, adapters, route files) that name it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named_by: Vec<String>,
    /// Live items that link to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linked_from: Vec<String>,
    /// The evidence for the verdict, strongest first, in plain words.
    pub why: Vec<String>,
    /// Route log, change ledger, agent apps, git: one line each, for SY-102's panel.
    pub lines: Vec<(String, String)>,
}

/// One item of the holding area, sorted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sorted {
    /// Its key in the holding area: a skill's folder, or the file.
    pub path: String,
    pub kind: ItemKind,
    pub name: String,
    /// Its content hash (`sources.lock`'s).
    pub hash: String,
    pub verdict: Verdict,
    /// The strongest piece of evidence, for the row's meta line.
    pub headline: String,
    pub evidence: Evidence,
}

/// The whole sort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sort {
    pub dialect: String,
    pub items: Vec<Sorted>,
    pub live: usize,
    pub dead: usize,
    pub unsure: usize,
    /// The route log's first day, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_log_from: Option<String>,
    /// The route log runs long enough to show what isn't loaded.
    pub route_log_covers: bool,
    /// The original's git history was read.
    pub history: bool,
    pub config: Config,
}

fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        return Some(t.with_timezone(&Utc));
    }
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%SZ")
        .ok()
        .map(|n| n.and_utc())
        .or_else(|| {
            NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(0, 0, 0))
                .map(|n| n.and_utc())
        })
}

fn day(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d").to_string()
}

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// The snapshot's manifest, as Stage 3 writes it.
fn manifest(snapshot: &Path) -> Option<crate::snapshot::Manifest> {
    let text = std::fs::read_to_string(crate::snapshot::manifest_path(snapshot)).ok()?;
    serde_json::from_str(&text).ok()
}

/// The folder whose git history the sort reads: the one named, else the manifest's source when it
/// is a git workspace.
fn history_root(inputs: &Inputs) -> Option<PathBuf> {
    let named = inputs.original.map(Path::to_path_buf).or_else(|| {
        manifest(inputs.snapshot)
            .map(|m| PathBuf::from(m.source))
            .filter(|p| p.is_dir())
    })?;
    crate::snapshot::is_git_top(&named).then_some(named)
}

/// Each tracked path's last change, `YYYY-MM-DD`, from one read of the history. Read only.
pub fn last_changes(repo: &Path) -> BTreeMap<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "log",
            "--no-renames",
            "--format=%x1e%cI",
            "--name-only",
            "--no-color",
        ])
        .stderr(Stdio::null())
        .output();
    let Ok(out) = out else {
        return BTreeMap::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut map = BTreeMap::new();
    for rec in text.split('\u{1e}').skip(1) {
        let mut lines = rec.lines();
        let Some(when) = lines.next().and_then(|l| parse_ts(l.trim())).map(day) else {
            continue;
        };
        for f in lines.map(str::trim).filter(|l| !l.is_empty()) {
            // Newest first: the first time a path is seen is its last change.
            map.entry(f.to_owned()).or_insert_with(|| when.clone());
        }
    }
    map
}

/// Whether `target` (a path an app loaded, or a file) belongs to the item at `key`.
fn under(target: &str, key: &str) -> bool {
    target == key || target.starts_with(&format!("{key}/"))
}

/// The node types whose files agent apps read at session start: naming an item there makes it
/// reachable by every app.
fn is_entry(t: NodeType) -> bool {
    matches!(
        t,
        NodeType::Workspace | NodeType::Adapter | NodeType::Route | NodeType::Surface
    )
}

/// A link's target, as a key to look up: `[[note|label]]`, `../x/y.md#part`, `y.md`.
fn link_keys(source: &str, target: &str) -> Vec<String> {
    let t = sy_model::validity::target_of(target.trim());
    let t = t.split('#').next().unwrap_or("").trim().to_owned();
    if t.is_empty() || t.contains("://") {
        return Vec::new();
    }
    let mut out = vec![t.trim_start_matches("./").to_owned()];
    // A relative link, resolved from the file's own folder.
    let dir = source.rsplit_once('/').map_or("", |(d, _)| d);
    let mut parts: Vec<&str> = if dir.is_empty() {
        Vec::new()
    } else {
        dir.split('/').collect()
    };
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

/// Sorts every item of the holding area. Reads only.
pub fn sort(inputs: &Inputs, cfg: Config) -> Result<Sort, String> {
    let root = inputs.snapshot;
    let files = sy_source::workspace::files(root);
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    let (dialect, _) = Dialects::builtin().detect_files(&refs);
    let typed: Vec<(&str, Option<NodeType>)> = refs
        .iter()
        .map(|f| match dialect.classify(f) {
            Class::Typed { node_type, .. } => (*f, Some(node_type)),
            _ => (*f, None),
        })
        .collect();
    let type_of: BTreeMap<&str, NodeType> = typed
        .iter()
        .filter_map(|(f, t)| Some((*f, (*t)?)))
        .collect();
    let witems = sy_index::items::workspace_items(&typed);

    // The route log.
    let window_start = inputs.now - Duration::days(cfg.window_days);
    let route_times: Vec<DateTime<Utc>> = inputs
        .routes
        .iter()
        .filter_map(|r| r.get("ts").and_then(Value::as_str).and_then(parse_ts))
        .collect();
    let route_from = route_times.iter().min().copied();
    let route_covers =
        route_from.is_some_and(|f| inputs.now - f >= Duration::days(cfg.min_cover_days));

    // The change ledger: which paths each change fires, and its latest verdict.
    let ledger_rows: Vec<Value> = std::fs::read_to_string(root.join(sy_write::ledger::LEDGER))
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                .collect()
        })
        .unwrap_or_default();
    let mut fires: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut verdicts: BTreeMap<String, (String, String)> = BTreeMap::new();
    for r in &ledger_rows {
        let id = r.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
        match r.get("kind").and_then(Value::as_str) {
            Some("change") => {
                let mut paths = strs(r.get("fires"));
                paths.extend(strs(r.get("paths")));
                fires.insert(id, paths);
            }
            Some("verdict") => {
                let v = r.get("verdict").and_then(Value::as_str).unwrap_or("");
                let ts = r.get("ts").and_then(Value::as_str).unwrap_or("");
                // Rows are appended, so the last one stands.
                verdicts.insert(id, (v.to_owned(), ts.get(..10).unwrap_or(ts).to_owned()));
            }
            _ => {}
        }
    }

    // Git history, from the original.
    let hist_root = history_root(inputs);
    let changes = hist_root.as_deref().map(last_changes).unwrap_or_default();
    let history = !changes.is_empty();

    // Links: the index's edges in the holding area.
    let mut ix = Index::open_in_memory(root, dialect.clone()).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    let edges = ix.edges().map_err(|e| e.to_string())?;

    // Which item a path or name points at.
    let mut lookup: BTreeMap<String, usize> = BTreeMap::new();
    let mut item_files: Vec<Vec<&str>> = Vec::new();
    for (n, w) in witems.iter().enumerate() {
        let mine: Vec<&str> = refs.iter().copied().filter(|f| under(f, &w.path)).collect();
        for f in &mine {
            lookup.entry((*f).to_owned()).or_insert(n);
        }
        lookup.entry(w.path.clone()).or_insert(n);
        let stem = Path::new(
            if w.kind == ItemKind::Skill && w.file.ends_with("SKILL.md") {
                &w.path
            } else {
                &w.file
            },
        )
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase());
        if let Some(s) = stem {
            lookup.entry(s).or_insert(n);
        }
        item_files.push(mine);
    }
    let owner = |f: &str| -> Option<usize> {
        witems
            .iter()
            .enumerate()
            .filter(|(_, w)| under(f, &w.path))
            .max_by_key(|(_, w)| w.path.len())
            .map(|(n, _)| n)
    };
    let resolve = |src: &str, target: &str| -> Option<usize> {
        link_keys(src, target).into_iter().find_map(|k| {
            lookup
                .get(&k)
                .or_else(|| lookup.get(&k.to_lowercase()))
                .or_else(|| {
                    let stem = Path::new(&k).file_stem()?.to_string_lossy().to_lowercase();
                    lookup.get(&stem)
                })
                .copied()
        })
    };
    // (target item) -> files that name it, and items that link to it.
    let mut named_by: Vec<BTreeSet<String>> = vec![BTreeSet::new(); witems.len()];
    let mut linked_by: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); witems.len()];
    for e in &edges {
        let Some(to) = resolve(&e.source, &e.target) else {
            continue;
        };
        if type_of.get(e.source.as_str()).is_some_and(|t| is_entry(*t)) {
            named_by[to].insert(e.source.clone());
        } else if let Some(from) = owner(&e.source)
            && from != to
        {
            linked_by[to].insert(from);
        }
    }

    // First pass: each item's own evidence.
    let today = day(inputs.now);
    let mut out: Vec<Sorted> = Vec::new();
    let mut direct_live: Vec<bool> = Vec::new();
    for (n, w) in witems.iter().enumerate() {
        let fm = if w.file.ends_with(".md") {
            sy_model::text::read_to_string_capped(root.join(&w.file))
                .ok()
                .and_then(|t| match sy_index::parse::frontmatter_of(&t) {
                    sy_index::parse::Frontmatter::Ok(v) => Some(v),
                    _ => None,
                })
        } else {
            None
        };
        let listed = sy_index::items::workspace_listed(root, w, fm.as_ref())?;
        let mut ev = Evidence::default();

        // Loads.
        let mut apps = BTreeSet::new();
        for r in inputs.routes {
            let Some(t) = r.get("ts").and_then(Value::as_str).and_then(parse_ts) else {
                continue;
            };
            if strs(r.get("targets")).iter().any(|x| under(x, &w.path)) {
                ev.loads.total += 1;
                if t >= window_start {
                    ev.loads.recent += 1;
                }
                let d = day(t);
                if ev.loads.last.as_ref().is_none_or(|l| *l < d) {
                    ev.loads.last = Some(d);
                }
                if let Some(h) = r.get("host").and_then(Value::as_str) {
                    apps.insert(h.to_owned());
                }
            }
        }
        ev.loads.apps = apps.into_iter().collect();

        // Git.
        ev.changed = item_files[n]
            .iter()
            .filter_map(|f| changes.get(*f))
            .max()
            .cloned();

        // The ledger: the latest verdict on any change that fires it.
        ev.ledger = fires
            .iter()
            .filter(|(_, ps)| ps.iter().any(|p| under(p, &w.path) || under(&w.path, p)))
            .filter_map(|(id, _)| verdicts.get(id))
            .max_by(|a, b| a.1.cmp(&b.1))
            .cloned();

        // Frontmatter.
        if let Some(fm) = &fm {
            let status = fm
                .get("status")
                .or_else(|| fm.get("metadata").and_then(|m| m.get("status")))
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase());
            if let Some(s) = status.filter(|s| {
                ["deprecated", "archived", "retired", "superseded", "dead"].contains(&s.as_str())
            }) {
                ev.retired = Some(format!("Its status says {s}"));
            } else if let Ok(v) = sy_model::validity::Validity::of(fm) {
                if let Some(by) = &v.superseded_by {
                    ev.retired = Some(format!("Superseded by {by}"));
                } else if v.status(&today) == sy_model::validity::Status::Expired {
                    ev.retired = Some(format!(
                        "Valid until {}, which has passed",
                        v.until.unwrap_or_default()
                    ));
                }
            }
        }
        ev.named_by = named_by[n].iter().cloned().collect();

        let recent_change = ev
            .changed
            .as_deref()
            .and_then(parse_ts)
            .is_some_and(|t| t >= window_start);
        let holds = ev.ledger.as_ref().is_some_and(|(v, _)| v == "holds");
        let live = ev.loads.recent > 0 || recent_change || holds || !ev.named_by.is_empty();
        direct_live.push(live);
        out.push(Sorted {
            path: w.path.clone(),
            kind: w.kind,
            name: listed.name,
            hash: listed.hash.unwrap_or_default(),
            verdict: Verdict::Unsure,
            headline: String::new(),
            evidence: ev,
        });
    }

    // Second pass: links from live items, then the verdict.
    let w = cfg.window_days;
    for n in 0..out.len() {
        let linked: Vec<String> = linked_by[n]
            .iter()
            .filter(|f| direct_live[**f])
            .map(|f| out[*f].path.clone())
            .collect();
        let ev = &mut out[n].evidence;
        ev.linked_from = linked;
        let mut live_why = Vec::new();
        if ev.loads.recent > 0 {
            live_why.push(format!(
                "Loaded {} time{} in {w} days",
                ev.loads.recent,
                if ev.loads.recent == 1 { "" } else { "s" }
            ));
        }
        if let Some(c) = ev
            .changed
            .as_deref()
            .filter(|c| parse_ts(c).is_some_and(|t| t >= window_start))
        {
            live_why.push(format!("Changed on {c}"));
        }
        if let Some((v, d)) = ev.ledger.as_ref().filter(|(v, _)| v == "holds") {
            live_why.push(format!("The change ledger says it {v} ({d})"));
        }
        if let Some(f) = ev.named_by.first() {
            live_why.push(format!("Named in {f}, which agent apps read at start"));
        }
        if let Some(f) = ev.linked_from.first() {
            live_why.push(format!("Linked from {f}, which is live"));
        }
        let mut dead_why = Vec::new();
        if let Some((v, d)) = ev.ledger.as_ref().filter(|(v, _)| v == "dead") {
            dead_why.push(format!("The change ledger found it {v} on {d}"));
        }
        if let Some(r) = &ev.retired {
            dead_why.push(r.clone());
        }
        let mut quiet = Vec::new();
        if route_covers && ev.loads.recent == 0 {
            quiet.push(match &ev.loads.last {
                Some(l) => {
                    let days = parse_ts(l).map_or(0, |t| (inputs.now - t).num_days());
                    format!("Not loaded in {days} days")
                }
                None => format!(
                    "Not loaded since the route log began on {}",
                    route_from.map(day).unwrap_or_default()
                ),
            });
            match &ev.changed {
                Some(c) => quiet.push(format!("Unchanged since {c}")),
                None if history => quiet.push("No change in its git history".to_owned()),
                None => {}
            }
            quiet.push("Nothing live links to it".to_owned());
        }
        let (verdict, why) = match (dead_why.is_empty(), live_why.is_empty()) {
            (false, false) => {
                let mut why = vec!["Mixed evidence".to_owned()];
                why.extend(live_why.iter().cloned());
                why.extend(dead_why.iter().cloned());
                (Verdict::Unsure, why)
            }
            (false, true) => {
                let mut why = dead_why.clone();
                why.extend(quiet.iter().cloned());
                (Verdict::Dead, why)
            }
            (true, false) => (Verdict::Live, live_why.clone()),
            (true, true) if !quiet.is_empty() => (Verdict::Dead, quiet.clone()),
            (true, true) => (
                Verdict::Unsure,
                vec![if route_from.is_none() {
                    "No route log to judge by".to_owned()
                } else {
                    format!(
                        "The route log is too short to judge by (it began on {})",
                        route_from.map(day).unwrap_or_default()
                    )
                }],
            ),
        };
        ev.lines = vec![
            (
                "Route log".to_owned(),
                match (&ev.loads.last, route_from) {
                    (_, None) => "No route log on this device".to_owned(),
                    (Some(l), _) if ev.loads.recent > 0 => {
                        format!("Loaded {} times in {w} days, last on {l}", ev.loads.recent)
                    }
                    (Some(l), _) => format!("Last loaded on {l}"),
                    (None, Some(f)) => format!("Not loaded since {}", day(f)),
                },
            ),
            (
                "Change ledger".to_owned(),
                match &ev.ledger {
                    Some((v, d)) => format!("Verdict {v} on {d}"),
                    None => "No verdicts".to_owned(),
                },
            ),
            (
                "Agent apps".to_owned(),
                if ev.loads.apps.is_empty() {
                    if ev.named_by.is_empty() {
                        "None load it".to_owned()
                    } else {
                        format!("Named in {}", ev.named_by.join(", "))
                    }
                } else {
                    format!("Loaded by {}", ev.loads.apps.join(", "))
                },
            ),
            (
                "Git".to_owned(),
                match (&ev.changed, history) {
                    (Some(c), _) => format!("Last changed on {c}"),
                    (None, true) => "No change in its history".to_owned(),
                    (None, false) => "No history to read".to_owned(),
                },
            ),
        ];
        out[n].headline = why.first().cloned().unwrap_or_default();
        out[n].verdict = verdict;
        out[n].evidence.why = why;
    }

    let count = |v: Verdict| out.iter().filter(|i| i.verdict == v).count();
    Ok(Sort {
        dialect: dialect.id().to_owned(),
        live: count(Verdict::Live),
        dead: count(Verdict::Dead),
        unsure: count(Verdict::Unsure),
        items: out,
        route_log_from: route_from.map(day),
        route_log_covers: route_covers,
        history,
        config: cfg,
    })
}

/// Marks items live by the person's word ("It is still used", SY-102), or dead.
pub fn overrule(sort: &mut Sort, path: &str, verdict: Verdict) -> Result<(), String> {
    let i = sort
        .items
        .iter_mut()
        .find(|i| i.path == path)
        .ok_or_else(|| format!("the holding area has no item {path}"))?;
    i.verdict = verdict;
    i.headline = format!("You said it is {}", verdict.word().to_lowercase());
    i.evidence.why.insert(0, i.headline.clone());
    let count = |v: Verdict| sort.items.iter().filter(|i| i.verdict == v).count();
    sort.live = count(Verdict::Live);
    sort.dead = count(Verdict::Dead);
    sort.unsure = count(Verdict::Unsure);
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// The layout map (SY-104)

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sure {
    Sure,
    FairlySure,
    Unsure,
}

/// One top folder of the holding area and the kind it maps to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderMap {
    /// `03-skills/`, or `(top level)` for files at the root.
    pub folder: String,
    /// The node type most of its files have; none when it isn't mapped yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<NodeType>,
    pub sure: Sure,
    pub why: String,
    pub files: usize,
    /// The person chose the kind.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chosen: bool,
}

/// The layout map and its count: every file accounted for against the snapshot's index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutMap {
    pub dialect: String,
    pub folders: Vec<FolderMap>,
    pub files: usize,
    /// Files typed or excluded: nothing lost when it equals `files`.
    pub accounted: usize,
    /// A dialect of the person's own: the detected one, extended with a rule per folder they
    /// chose a kind for (`dialect.schema.json`). None when they chose nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_dialect: Option<Value>,
}

pub const TOP: &str = "(top level)";

fn kind_word(t: NodeType) -> &'static str {
    match t {
        NodeType::Skill | NodeType::SkillResource => "skills",
        NodeType::Knowledge | NodeType::Note => "notes",
        NodeType::Project => "project files",
        NodeType::Archive => "archived files",
        NodeType::Tool => "tools",
        NodeType::Code => "code",
        NodeType::Framework => "frameworks",
        NodeType::Reference => "references",
        NodeType::Memory | NodeType::Context | NodeType::Session => "context files",
        NodeType::Adapter => "agent app settings",
        NodeType::AppConfig => "app settings",
        NodeType::Data => "data files",
        NodeType::Asset => "images and media",
        NodeType::Template => "templates",
        NodeType::Nav => "navigation pages",
        NodeType::Route => "route files",
        NodeType::Workspace => "contract files",
        _ => "files",
    }
}

/// The type a file counts as when a folder's kind is read: supporting files (data, assets, code,
/// settings, templates, navigation) don't decide it, and a skill's own files count as the skill.
fn primary(t: NodeType) -> Option<NodeType> {
    match t {
        NodeType::SkillResource => Some(NodeType::Skill),
        NodeType::Memory | NodeType::Session => Some(NodeType::Context),
        NodeType::Data
        | NodeType::Asset
        | NodeType::Code
        | NodeType::AppConfig
        | NodeType::Template
        | NodeType::Nav
        | NodeType::Unknown => None,
        t => Some(t),
    }
}

/// How sure a share makes a mapping.
fn sure_of(share: f64) -> Sure {
    if share >= 0.9 {
        Sure::Sure
    } else if share >= 0.6 {
        Sure::FairlySure
    } else {
        Sure::Unsure
    }
}

/// The layout map of the holding area. `chosen` holds the person's answers: folder → kind.
pub fn layout_map(snapshot: &Path, chosen: &BTreeMap<String, NodeType>) -> LayoutMap {
    let files = sy_source::workspace::files(snapshot);
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    let (dialect, _) = Dialects::builtin().detect_files(&refs);
    #[derive(Default)]
    struct Folder {
        total: usize,
        all: BTreeMap<NodeType, usize>,
        primary: BTreeMap<NodeType, usize>,
        skills: usize,
        subfolders: BTreeSet<String>,
        projects: BTreeSet<String>,
    }
    let mut by: BTreeMap<String, Folder> = BTreeMap::new();
    let mut accounted = 0;
    for f in &refs {
        let (folder, sub) = match f.split_once('/') {
            Some((top, rest)) => (format!("{top}/"), rest.split_once('/').map(|(s, _)| s)),
            None => (TOP.to_owned(), None),
        };
        let e = by.entry(folder).or_default();
        e.total += 1;
        if let Some(s) = sub {
            e.subfolders.insert(s.to_owned());
        }
        match dialect.classify(f) {
            Class::Typed { node_type, .. } => {
                accounted += 1;
                *e.all.entry(node_type).or_default() += 1;
                if let Some(p) = primary(node_type) {
                    *e.primary.entry(p).or_default() += 1;
                }
                if node_type == NodeType::Skill && f.ends_with("/SKILL.md") {
                    e.skills += 1;
                }
                if node_type == NodeType::Project
                    && let Some(s) = sub
                {
                    e.projects.insert(s.to_owned());
                }
            }
            Class::Excluded { .. } => accounted += 1,
            Class::Unknown => {}
        }
    }
    let mut folders = Vec::new();
    let mut rules = Vec::new();
    for (folder, f) in by {
        if let Some(t) = chosen.get(&folder) {
            folders.push(FolderMap {
                folder: folder.clone(),
                kind: Some(*t),
                sure: Sure::Sure,
                why: "You chose it".to_owned(),
                files: f.total,
                chosen: true,
            });
            if folder != TOP {
                rules.push(
                    serde_json::json!({ "match": format!("{folder}**"), "type": t.as_str() }),
                );
            }
            continue;
        }
        let pick = |m: &BTreeMap<NodeType, usize>| {
            m.iter().max_by_key(|(_, n)| **n).map(|(t, n)| (*t, *n))
        };
        let primary_total: usize = f.primary.values().sum();
        let (kind, sure, why) =
            if f.projects.len() * 2 >= f.subfolders.len().max(1) && !f.projects.is_empty() {
                (
                    Some(NodeType::Project),
                    sure_of(f.projects.len() as f64 / f.subfolders.len().max(1) as f64),
                    format!(
                        "{} project folders, each with its own baton or README",
                        f.projects.len()
                    ),
                )
            } else if let Some((t, n)) = pick(&f.primary) {
                let share = n as f64 / primary_total.max(1) as f64;
                let sure = sure_of(share);
                let why = if t == NodeType::Skill && f.skills > 0 {
                    format!("{} skills, each with a SKILL.md", f.skills)
                } else if n == primary_total {
                    format!("All {n} main files are {}", kind_word(t))
                } else {
                    format!("{n} of {primary_total} main files are {}", kind_word(t))
                };
                if sure == Sure::Unsure {
                    (None, sure, format!("Mixed: {why}"))
                } else {
                    (Some(t), sure, why)
                }
            } else if let Some((t, n)) = pick(&f.all) {
                (
                    Some(t),
                    sure_of(n as f64 / f.total.max(1) as f64),
                    format!("{n} of {} are {}", f.total, kind_word(t)),
                )
            } else {
                (
                    None,
                    Sure::Unsure,
                    "No file in it has a known kind".to_owned(),
                )
            };
        folders.push(FolderMap {
            folder,
            kind,
            sure,
            why,
            files: f.total,
            chosen: false,
        });
    }
    let own_dialect = (!rules.is_empty()).then(|| {
        serde_json::json!({
            "id": "own",
            "name": "Your own layout",
            "model_version": "1.0",
            "detect": { "all": ["**"] },
            "extends": dialect.id(),
            "layout": rules,
            "note": "Made at import (L6.9): your folder names, with the kinds you chose.",
        })
    });
    LayoutMap {
        dialect: dialect.id().to_owned(),
        folders,
        files: refs.len(),
        accounted,
        own_dialect,
    }
}

// ---------------------------------------------------------------------------------------------
// Placement and batches (SY-103)

/// The node type an item kind lands as, for the workspace's routing map.
fn node_of(kind: ItemKind) -> Option<NodeType> {
    Some(match kind {
        ItemKind::Skill => NodeType::Skill,
        ItemKind::Knowledge => NodeType::Knowledge,
        ItemKind::Framework => NodeType::Framework,
        ItemKind::Reference => NodeType::Reference,
        ItemKind::Tool => NodeType::Tool,
        ItemKind::Plugin => NodeType::Plugin,
        _ => return None,
    })
}

/// Folders a kind may land in when the workspace types its own path differently.
fn homes(kind: ItemKind) -> &'static [&'static str] {
    match kind {
        ItemKind::Skill => &["03-skills", "skills", ".claude/skills", ".agents/skills"],
        ItemKind::Knowledge => &["08-knowledge", "knowledge", "Resources", "3 Resources"],
        ItemKind::Framework => &["01-frameworks", "frameworks"],
        ItemKind::Reference => &["02-shared-references", "references"],
        ItemKind::Tool => &["09-tools", "tools"],
        ItemKind::Plugin => &["plugins"],
        ItemKind::Harness => &["harnesses"],
        _ => &[],
    }
}

fn probe(path: &str, kind: ItemKind) -> String {
    if kind == ItemKind::Skill && !path.ends_with(".md") {
        format!("{path}/SKILL.md")
    } else {
        path.to_owned()
    }
}

/// Where an item lands in the workspace: its own path when the workspace's dialect types it the
/// same (the person's names kept), else the first home the dialect types as its kind, else its own
/// path.
pub fn place_for(item: &Sorted, target: &dyn Dialect) -> String {
    let want = node_of(item.kind);
    let fits = |p: &str| match (want, target.classify(&probe(p, item.kind))) {
        (Some(w), Class::Typed { node_type, .. }) => {
            node_type == w || (w == NodeType::Knowledge && node_type == NodeType::Memory)
        }
        (None, Class::Typed { .. }) => true,
        _ => false,
    };
    if fits(&item.path) {
        return item.path.clone();
    }
    let leaf = item.path.rsplit('/').next().unwrap_or(&item.path);
    homes(item.kind)
        .iter()
        .map(|h| format!("{h}/{leaf}"))
        .find(|p| fits(p))
        .unwrap_or_else(|| item.path.clone())
}

/// One item in a batch, and where it lands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub item: String,
    pub name: String,
    pub kind: ItemKind,
    pub place: String,
    /// Something is already at the place: it is held back, and the gate would stop it anyway.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    /// 1, 2…: the order to promote them in.
    pub n: usize,
    pub title: String,
    pub items: Vec<Placed>,
}

/// The order and title of each kind's batches: the contract's frameworks and references first,
/// then what agents run, then notes.
fn group(kind: ItemKind) -> (usize, &'static str) {
    match kind {
        ItemKind::Framework | ItemKind::Reference => (0, "Frameworks and references"),
        ItemKind::Skill => (1, "Skills"),
        ItemKind::Tool | ItemKind::Harness | ItemKind::Plugin => (2, "Tools and harnesses"),
        ItemKind::Knowledge => (3, "Knowledge notes"),
        _ => (4, "Other items"),
    }
}

/// The batches live items are promoted in, each at most `cfg.batch_max` items, with where each
/// lands in `workspace`.
pub fn batches(sort: &Sort, workspace: &Path) -> Vec<Batch> {
    let (target, _) = Dialects::builtin().detect(workspace);
    let mut groups: BTreeMap<(usize, &str), Vec<Placed>> = BTreeMap::new();
    let mut taken = BTreeSet::new();
    for i in sort.items.iter().filter(|i| i.verdict == Verdict::Live) {
        let place = place_for(i, target.as_ref());
        let held = if std::fs::symlink_metadata(workspace.join(&place)).is_ok() {
            Some(format!("Something is already at {place}"))
        } else if !taken.insert(place.clone()) {
            Some(format!("Another item lands at {place}"))
        } else {
            None
        };
        groups.entry(group(i.kind)).or_default().push(Placed {
            item: i.path.clone(),
            name: i.name.clone(),
            kind: i.kind,
            place,
            held,
        });
    }
    let mut out = Vec::new();
    for ((_, title), items) in groups {
        let parts: Vec<&[Placed]> = items.chunks(sort.config.batch_max.max(1)).collect();
        let many = parts.len();
        for (k, part) in parts.into_iter().enumerate() {
            out.push(Batch {
                n: out.len() + 1,
                title: if many > 1 {
                    format!("{title}, part {} of {many}", k + 1)
                } else {
                    title.to_owned()
                },
                items: part.to_vec(),
            });
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Connecting, the record beside the snapshot, and fingerprints

/// The holding-area source for a snapshot: muted, with each dead item switched off (archived
/// here, never copied in). `id` is its id in `sources.lock`.
pub fn source(id: &str, snapshot: &Path, sort: Option<&Sort>, today: &str) -> Source {
    let items = sort.map(|s| {
        s.items
            .iter()
            .filter(|i| i.verdict == Verdict::Dead)
            .map(|i| (i.path.clone(), false))
            .collect::<BTreeMap<_, _>>()
    });
    Source {
        id: id.to_owned(),
        kind: SourceKind::HoldingArea,
        location: snapshot.to_string_lossy().into_owned(),
        git_ref: None,
        enabled: true,
        muted: true,
        rank: 9,
        rank_by_kind: None,
        categories: None,
        items: items.filter(|m| !m.is_empty()),
        listener: None,
        connected: Some(today.to_owned()),
        note: Some(
            "An imported workspace, held read-only (L6.9). Live items are promoted from it; dead \
             ones stay here, switched off."
                .to_owned(),
        ),
    }
}

/// The proposal that connects (or updates) the holding area in `sources.lock`. None when the lock
/// already says so.
pub fn connect(
    workspace: &Path,
    lock: &SourcesLock,
    src: Source,
) -> Result<Option<Proposal>, String> {
    let mut new = lock.clone();
    let title = if new.sources.iter().any(|s| s.id == src.id) {
        format!("Update the holding area {}", src.id)
    } else {
        format!("Connect {} as a holding area", src.id)
    };
    new.sources.retain(|s| s.id != src.id);
    new.sources.push(src);
    sy_write::sources::propose(
        workspace,
        &new,
        &title,
        "The imported workspace stays read-only in the holding area. Nothing is copied yet; live \
         items come in batches, each through the adopt gate.",
    )
}

/// The record beside the snapshot (`<snapshot>.holding.json`): every item's verdict and
/// evidence, the dead ones archived here with their provenance, and the original's fingerprints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub source: String,
    pub snapshot: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    pub sorted: String,
    pub sort: Sort,
    /// Dead items: archived in the holding area, never copied in.
    pub archived: Vec<Archived>,
    /// Every file of the original, by BLAKE3, when the import began.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fingerprints: BTreeMap<String, String>,
}

/// One dead item and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archived {
    pub path: String,
    pub kind: ItemKind,
    pub hash: String,
    /// The snapshot's commit, or `snapshot <day>`.
    pub pin: String,
    pub day: String,
    pub why: Vec<String>,
}

pub fn record_path(snapshot: &Path) -> PathBuf {
    let name = snapshot
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    snapshot.with_file_name(format!("{name}.holding.json"))
}

/// Every file of `root` (as the workspace adapter walks it), by BLAKE3.
pub fn fingerprints(root: &Path) -> BTreeMap<String, String> {
    sy_source::workspace::files(root)
        .into_iter()
        .filter_map(|f| {
            let b = std::fs::read(root.join(&f)).ok()?;
            Some((f, crate::hash(&b)))
        })
        .collect()
}

/// Files of the original whose fingerprint changed, or that went, since the record was made.
pub fn changed_originals(original: &Path, before: &BTreeMap<String, String>) -> Vec<String> {
    let now = fingerprints(original);
    before
        .iter()
        .filter(|(f, h)| now.get(*f) != Some(h))
        .map(|(f, _)| f.clone())
        .collect()
}

/// The record for a sort, made now.
pub fn record(
    id: &str,
    snapshot: &Path,
    original: Option<&Path>,
    sort: &Sort,
    now: &str,
) -> Record {
    let pin = sy_source::holding::pin(snapshot);
    let pin_word = pin
        .commit
        .clone()
        .or(pin.version.clone())
        .unwrap_or_else(|| "unpinned".to_owned());
    let day = now.get(..10).unwrap_or(now).to_owned();
    Record {
        source: id.to_owned(),
        snapshot: snapshot.to_string_lossy().into_owned(),
        commit: pin.commit,
        original: original.map(|o| o.to_string_lossy().into_owned()),
        sorted: now.to_owned(),
        archived: sort
            .items
            .iter()
            .filter(|i| i.verdict == Verdict::Dead)
            .map(|i| Archived {
                path: i.path.clone(),
                kind: i.kind,
                hash: i.hash.clone(),
                pin: pin_word.clone(),
                day: day.clone(),
                why: i.evidence.why.clone(),
            })
            .collect(),
        fingerprints: original.map(fingerprints).unwrap_or_default(),
        sort: sort.clone(),
    }
}

/// Writes the record beside the snapshot. It is outside the workspace and outside git, like the
/// snapshot's manifest.
pub fn write_record(snapshot: &Path, r: &Record) -> Result<PathBuf, String> {
    let p = record_path(snapshot);
    let text = serde_json::to_string_pretty(r).map_err(|e| e.to_string())?;
    std::fs::write(&p, text + "\n").map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

pub fn read_record(snapshot: &Path) -> Result<Record, String> {
    let p = record_path(snapshot);
    let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
}

// ---------------------------------------------------------------------------------------------
// Promotion through the adopt gate

/// One item to promote, with what the person said at its gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub item: String,
    pub place: String,
    /// The gate's hash, as previewed.
    pub hash: String,
    /// The tool ids the person said yes to.
    #[serde(default)]
    pub consent: Vec<String>,
}

/// Each item's gate, for the batch preview. An item whose gate can't be built says why.
pub fn preview(
    workspace: &Path,
    cx: &sy_source::Context,
    lock: &SourcesLock,
    holding: &str,
    items: &[Placed],
) -> Vec<(String, Result<Gate, String>)> {
    let layout = crate::dialect::layout(&crate::dialect::detect(workspace).dialect).ok();
    items
        .iter()
        .map(|p| {
            let ask = Ask {
                source: holding.to_owned(),
                item: p.item.clone(),
                link: false,
                place: Some(p.place.clone()),
                hidden_seen: false,
            };
            (
                p.item.clone(),
                adopt::preview(workspace, cx, lock, layout.as_ref(), &ask),
            )
        })
        .collect()
}

/// One short fingerprint of a batch as previewed: each item, where it lands and its gate's hash.
/// Repeating it at promotion means the batch written is the batch the person saw.
pub fn digest(picks: &[Pick]) -> String {
    let mut lines: Vec<String> = picks
        .iter()
        .map(|p| format!("{}\0{}\0{}", p.item, p.place, p.hash))
        .collect();
    lines.sort();
    let h = blake3::hash(lines.join("\n").as_bytes())
        .to_hex()
        .to_string();
    h[..12].to_owned()
}

/// What [`promote`] made.
#[derive(Debug, Clone)]
pub struct Promoted {
    pub proposal: Proposal,
    /// The pins added to `sources.lock`, one per item.
    pub entries: Vec<sy_model::sources::LockEntry>,
    pub gates: Vec<Gate>,
    /// Workspace paths of tools the person said yes to.
    pub consented: Vec<String>,
}

/// One proposal that promotes a batch: every item through the adopt gate (its hash still the one
/// previewed, nothing stopping it, every tool with a yes), its bytes copied exactly, and its pin
/// added to `sources.lock`. All or nothing: one item the gate stops refuses the batch, naming it.
pub fn promote(
    workspace: &Path,
    cx: &sy_source::Context,
    lock: &SourcesLock,
    holding: &str,
    title: &str,
    picks: &[Pick],
    today: &str,
) -> Result<Promoted, String> {
    if picks.is_empty() {
        return Err("Nothing to promote: pick at least one item.".to_owned());
    }
    let src = lock
        .source(holding)
        .ok_or_else(|| format!("no source {holding} in sources.lock"))?;
    if src.kind != SourceKind::HoldingArea {
        return Err(format!("{holding} isn't a holding area"));
    }
    let layout = crate::dialect::layout(&crate::dialect::detect(workspace).dialect).ok();
    let mut acc = lock.clone();
    let mut changes: Vec<Change> = Vec::new();
    let mut entries = Vec::new();
    let mut gates = Vec::new();
    let mut consented = Vec::new();
    let mut seen = BTreeSet::new();
    let mut refused = Vec::new();
    for p in picks {
        if !seen.insert(p.place.clone()) {
            refused.push(format!("{}: another item lands at {}", p.item, p.place));
            continue;
        }
        let ask = Ask {
            source: holding.to_owned(),
            item: p.item.clone(),
            link: false,
            place: Some(p.place.clone()),
            hidden_seen: false,
        };
        let answer = Answer {
            hash: p.hash.clone(),
            consent: p.consent.clone(),
        };
        match adopt::propose(workspace, cx, &acc, layout.as_ref(), &ask, &answer, today) {
            Ok(a) => {
                changes.extend(
                    a.proposal
                        .changes
                        .into_iter()
                        .filter(|c| c.path != sy_model::sources::FILE),
                );
                acc.entries
                    .retain(|e| !(e.item.source == holding && e.item.path == p.item));
                acc.entries.push(a.entry.clone());
                entries.push(a.entry);
                consented.extend(a.consented);
                gates.push(a.gate);
            }
            Err(e) => refused.push(format!("{}: {e}", p.item)),
        }
    }
    if !refused.is_empty() {
        return Err(format!(
            "The gate stopped {} of {} item{}. Hold {} back or answer the gate, then promote \
             again.\n{}",
            refused.len(),
            picks.len(),
            if picks.len() == 1 { "" } else { "s" },
            if refused.len() == 1 { "it" } else { "them" },
            refused.join("\n")
        ));
    }
    let pin = entries
        .first()
        .and_then(|e| e.commit.clone().or(e.version.clone()))
        .unwrap_or_default();
    let mut why = vec![format!(
        "Promotes {} item{} from the holding area {holding}, each through the adopt gate. Their \
         bytes are copied exactly, and each is pinned to {} and its own hash.",
        entries.len(),
        if entries.len() == 1 { "" } else { "s" },
        if pin.len() == 40 { &pin[..7] } else { &pin }
    )];
    for g in &gates {
        why.push(format!(
            "- {} → {}",
            g.item,
            g.place.as_deref().unwrap_or("")
        ));
    }
    let tools: Vec<String> = gates
        .iter()
        .flat_map(|g| {
            g.tools
                .iter()
                .map(|t| format!("{} {} ({})", t.kind.word(), t.name, t.file))
        })
        .collect();
    if !tools.is_empty() {
        why.push(format!("You said yes to: {}.", tools.join("; ")));
    }
    let lock_p = sy_write::sources::propose(workspace, &acc, title, "")?;
    changes.extend(lock_p.map(|p| p.changes).unwrap_or_default());
    Ok(Promoted {
        proposal: Proposal {
            title: title.to_owned(),
            why: why.join("\n"),
            changes,
        },
        entries,
        gates,
        consented,
    })
}

#[cfg(test)]
#[path = "holding_tests.rs"]
mod tests;
