//! The migration from today's settings into `sources.lock`.
//!
//! The engine keeps no record of skill sources of its own before Stage L. The closest real thing is
//! Claude Code's plugin settings, which the engine already reads (`sy harness replay`):
//!
//! - `~/.claude/settings.json`: `enabledPlugins` (`"<plugin>@<marketplace>": true|false`) and
//!   `extraKnownMarketplaces` (`<name>: {"source": {...}}`);
//! - `~/.claude/plugins/known_marketplaces.json` (`<name>: {"source": {...}, ...}`).
//!
//! The rules:
//! - Each marketplace becomes one `plugin-marketplace` source. Its location is the GitHub
//!   `owner/repo`, the git or web URL, or the local path. A marketplace named only by a plugin
//!   gets its name as its location, with a note saying so.
//! - Each `enabledPlugins` entry becomes an item switch on its marketplace, keyed by plugin name.
//! - **Muted unless used:** a source is unmuted only when at least one of its plugins is switched
//!   on in `enabledPlugins`. Everything else starts muted (LS3).
//! - The workspace itself is added as a `workspace` source at rank 1 when the lock has none.
//! - New sources rank after existing ones: used before unused, then by id.
//! - **What the person already set wins.** A source already in the lock (same kind and location)
//!   keeps its id, rank, mute and switches; only plugin switches it doesn't list yet are added.
//!   So running the migration twice changes nothing.
//! - **Nothing is dropped silently.** Anything that can't be placed is named in the report.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{Source, SourceKind, SourcesLock};

/// Claude Code's plugin settings, gathered from its two files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClaudePlugins {
    /// `enabledPlugins`, as written.
    pub enabled: BTreeMap<String, Value>,
    /// Each marketplace's `source` object, by name.
    pub marketplaces: BTreeMap<String, Value>,
    /// What gathering noticed, such as the two files disagreeing.
    pub notes: Vec<String>,
}

impl ClaudePlugins {
    /// Gathers from `settings.json` and `known_marketplaces.json`, either of which may be missing.
    /// Where both name a marketplace, `settings.json` wins, since the person wrote it.
    pub fn from_files(settings: Option<&Value>, known: Option<&Value>) -> ClaudePlugins {
        let mut out = ClaudePlugins::default();
        let source_of = |v: &Value| v.get("source").cloned();
        if let Some(k) = known.and_then(Value::as_object) {
            for (name, v) in k {
                match source_of(v) {
                    Some(s) => {
                        out.marketplaces.insert(name.clone(), s);
                    }
                    None => out
                        .notes
                        .push(format!("left out: known marketplace {name} has no source")),
                }
            }
        }
        if let Some(s) = settings {
            if let Some(extra) = s.get("extraKnownMarketplaces").and_then(Value::as_object) {
                for (name, v) in extra {
                    let Some(src) = source_of(v) else {
                        out.notes
                            .push(format!("left out: marketplace {name} has no source"));
                        continue;
                    };
                    if let Some(old) = out.marketplaces.get(name)
                        && *old != src
                    {
                        out.notes.push(format!(
                            "marketplace {name}: settings.json and known_marketplaces.json \
                             disagree; used settings.json ({src})"
                        ));
                    }
                    out.marketplaces.insert(name.clone(), src);
                }
            }
            if let Some(e) = s.get("enabledPlugins").and_then(Value::as_object) {
                out.enabled = e.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            }
        }
        out
    }
}

/// What a migration did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Ids of the sources it added.
    pub added: Vec<String>,
    /// Ids of existing sources that gained switches.
    pub updated: Vec<String>,
    /// Everything it couldn't place, or chose not to change, one line each.
    pub notes: Vec<String>,
}

/// A slug for a source id: lowercase letters, digits and single dashes, at most 64 characters.
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            s.push(c);
        } else if !s.is_empty() && !s.ends_with('-') {
            s.push('-');
        }
    }
    s.truncate(64);
    while s.ends_with('-') {
        s.pop();
    }
    if s.is_empty() {
        "marketplace".to_owned()
    } else {
        s
    }
}

fn unique(base: String, taken: &mut Vec<String>) -> String {
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        let suffix = format!("-{n}");
        let mut b = base.clone();
        b.truncate(64 - suffix.len());
        id = format!("{}{suffix}", b.trim_end_matches('-'));
        n += 1;
    }
    taken.push(id.clone());
    id
}

/// Where a Claude Code marketplace `source` object points, and its ref. Keys it doesn't use are
/// returned so the report can name them.
fn locate(src: &Value) -> (String, Option<String>, Vec<String>) {
    let s = |k: &str| src.get(k).and_then(Value::as_str).map(str::to_owned);
    let used: &[&str] = match s("source").as_deref() {
        Some("github") => &["source", "repo", "ref"],
        Some("git") | Some("url") => &["source", "url", "ref"],
        Some("directory") | Some("file") => &["source", "path"],
        _ => &[],
    };
    let loc = match s("source").as_deref() {
        Some("github") => s("repo"),
        Some("git") | Some("url") => s("url"),
        Some("directory") | Some("file") => s("path"),
        _ => None,
    };
    match loc.filter(|l| !l.is_empty()) {
        Some(l) => {
            let extra = src
                .as_object()
                .map(|o| {
                    o.keys()
                        .filter(|k| !used.contains(&k.as_str()))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let r = if used.contains(&"ref") {
                s("ref")
            } else {
                None
            };
            (l, r.filter(|r| !r.is_empty()), extra)
        }
        // An unfamiliar form: keep all of it, as compact JSON.
        None => (src.to_string(), None, Vec::new()),
    }
}

/// Merges Claude Code's plugin settings into `lock` (or a new lock), dated `today` (YYYY-MM-DD).
pub fn from_claude_plugins(
    lock: Option<&SourcesLock>,
    input: &ClaudePlugins,
    today: &str,
) -> (SourcesLock, Report) {
    let mut out = lock.cloned().unwrap_or_default();
    let mut report = Report {
        notes: input.notes.clone(),
        ..Report::default()
    };
    let mut taken: Vec<String> = out.sources.iter().map(|s| s.id.clone()).collect();
    let mut next_rank = out.sources.iter().map(|s| s.rank).max().unwrap_or(0) + 1;

    if !out.sources.iter().any(|s| s.kind == SourceKind::Workspace) {
        let id = unique("workspace".to_owned(), &mut taken);
        out.sources.push(Source {
            id: id.clone(),
            kind: SourceKind::Workspace,
            location: ".".to_owned(),
            git_ref: None,
            enabled: true,
            muted: false,
            rank: next_rank,
            rank_by_kind: None,
            categories: None,
            items: None,
            listener: None,
            connected: Some(today.to_owned()),
            note: Some("This workspace".to_owned()),
        });
        next_rank += 1;
        report.added.push(id);
    }

    // Plugin switches by marketplace name.
    let mut switches: BTreeMap<&str, BTreeMap<String, bool>> = BTreeMap::new();
    for (key, v) in &input.enabled {
        let Some((plugin, market)) = key.rsplit_once('@') else {
            report.notes.push(format!(
                "left out: plugin {key} names no marketplace (expected <plugin>@<marketplace>)"
            ));
            continue;
        };
        if plugin.is_empty() || market.is_empty() || plugin.starts_with(['/', '~']) {
            report
                .notes
                .push(format!("left out: plugin {key} has an unusable name"));
            continue;
        }
        let on = match v {
            Value::Bool(b) => *b,
            Value::Null => false,
            other => {
                report.notes.push(format!(
                    "plugin {key}: {other} isn't true or false; counted as on"
                ));
                true
            }
        };
        switches
            .entry(market)
            .or_default()
            .insert(plugin.to_owned(), on);
    }

    let mut names: Vec<&str> = input.marketplaces.keys().map(String::as_str).collect();
    for m in switches.keys() {
        if !input.marketplaces.contains_key(*m) {
            names.push(m);
        }
    }

    let mut fresh: Vec<Source> = Vec::new();
    for name in names {
        let (location, git_ref, extra, unknown) = match input.marketplaces.get(name) {
            Some(src) => {
                let (l, r, e) = locate(src);
                (l, r, e, false)
            }
            None => (name.to_owned(), None, Vec::new(), true),
        };
        if !extra.is_empty() {
            report.notes.push(format!(
                "marketplace {name}: not carried over: {}",
                extra.join(", ")
            ));
        }
        let items = switches.get(name).cloned().unwrap_or_default();
        let existing = out
            .sources
            .iter_mut()
            .find(|s| s.kind == SourceKind::PluginMarketplace && s.location == location);
        if let Some(s) = existing {
            let have = s.items.get_or_insert_with(BTreeMap::new);
            let mut changed = false;
            for (plugin, on) in items {
                match have.get(&plugin) {
                    None => {
                        have.insert(plugin, on);
                        changed = true;
                    }
                    Some(kept) if *kept != on => report.notes.push(format!(
                        "{}: kept {FILE}'s switch for {plugin} ({kept}); Claude Code has {on}",
                        s.id,
                        FILE = super::FILE
                    )),
                    Some(_) => {}
                }
            }
            if have.is_empty() {
                s.items = None;
            }
            if changed {
                report.updated.push(s.id.clone());
            }
            continue;
        }
        let used = items.values().any(|on| *on);
        // Two names for one place become one source, so a second run finds it again.
        if let Some(twin) = fresh.iter_mut().find(|s| s.location == location) {
            report.notes.push(format!(
                "marketplace {name} points where {} does; their switches share one source",
                twin.id
            ));
            let have = twin.items.get_or_insert_with(BTreeMap::new);
            for (plugin, on) in items {
                have.entry(plugin).or_insert(on);
            }
            twin.muted = twin.muted && !used;
            continue;
        }
        let note = if unknown {
            "From Claude Code's plugin settings; its location wasn't recorded, so this is its name"
        } else {
            "From Claude Code's plugin settings"
        };
        fresh.push(Source {
            id: slug(name),
            kind: SourceKind::PluginMarketplace,
            location,
            git_ref,
            enabled: true,
            muted: !used,
            rank: 0,
            rank_by_kind: None,
            categories: None,
            items: (!items.is_empty()).then_some(items),
            listener: None,
            connected: Some(today.to_owned()),
            note: Some(note.to_owned()),
        });
    }
    // Used before unused, then by id; ids made unique in that order too.
    fresh.sort_by(|a, b| (a.muted, &a.id).cmp(&(b.muted, &b.id)));
    for mut s in fresh {
        s.id = unique(s.id, &mut taken);
        s.rank = next_rank;
        next_rank += 1;
        report.added.push(s.id.clone());
        out.sources.push(s);
    }
    (out.sorted(), report)
}
