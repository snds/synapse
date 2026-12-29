//! The adopt gate (Stage L item L2.4; plan 18 §4.3 "Adopt through chat", §4.5; D236, D246;
//! security review LS3, LS4; exit tests X6, X7). Screen SY-26.
//!
//! Adopting brings an item from a connected source into the workspace. It runs in two steps, and
//! nothing is written by either: the result is one proposal a person applies, with
//! compare-and-swap and exact undo.
//!
//! 1. **[`preview`]** fetches the item into a scratch folder and builds the [`Gate`]: every file it
//!    would write, the hidden-text scan ([`hidden`]), the skill scan and the tools it brings
//!    ([`tools`]), its licence, where it lands, and the commit and hash it would be pinned to.
//! 2. **[`propose`]** builds the gate again from the source as it is now and makes the proposal,
//!    only when:
//!    - the hash is still the one the person saw ([`Answer::hash`]): the bytes they consent to are
//!      the bytes written;
//!    - nothing stopped the gate ([`Gate::blocked`]): hidden text (LS4, X7), a file that isn't
//!      text in a copy, a place that is taken, a source with nothing to pin (a local folder that
//!      isn't a git repository is pinned by its hash alone, `version: "hash:<hash>"`);
//!    - every hook, MCP server and script has the person's yes ([`Answer::consent`]). Each is
//!      refused until it gets one (LS3).
//!
//! The proposal copies the item's bytes exactly (or, for a link, writes none, D246), carries any
//! `NOTICE` file its licence needs, and adds the item's pin to `sources.lock`: source commit,
//! content hash, licence and date. The pin is the provenance stamp; the copy's own bytes stay equal
//! to the source's, so the listener (L2.3) and the drift audit (L2.5) can compare them. Undo puts
//! every file back as it was (X6).
//!
//! **An item already adopted gets an update gate.** Its place and mode are the ones it was adopted
//! with, the files show as new, changed or removed, and only hooks and MCP servers that are new or
//! changed need a yes. The listener sends an update here instead of proposing it when the update
//! has hidden text or brings a hook or MCP server ([`crate::listen`]).

pub mod hidden;
pub mod tools;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sy_model::layout::{Class, Layout};
use sy_model::node::NodeType;
use sy_model::sources::{ItemKind, ItemRef, LockEntry, Mode, Source, SourceKind, SourcesLock};
use sy_write::{Change, Proposal};

use crate::catalog::licence;
use crate::listen::{Scratch, files_of, join};
use crate::tree::{self, Where};
use crate::{Context, Item};

pub use hidden::{Comment, Finding, Hidden};
pub use tools::{Note, NoteKind, Tool, ToolKind};

/// Where carried `NOTICE` files go: `<NOTICES>/<source>/<item>/NOTICE`.
pub const NOTICES: &str = ".sy/notices";

/// The most text the gate carries for one file's preview, and in all.
pub const PREVIEW_MAX: usize = 64 * 1024;
pub const PREVIEW_TOTAL: usize = 1024 * 1024;

/// What the person asks to adopt.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    /// The source's id in `sources.lock`.
    pub source: String,
    /// The item's key in the source.
    pub item: String,
    /// Read it in place instead of copying it (D246).
    #[serde(default)]
    pub link: bool,
    /// Where the copy goes, when not where the routing map says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// The person saw that it has text they can't see, and wants it anyway. It never lets
    /// through text made to hide instructions ([`hidden::never`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden_seen: bool,
}

/// What the person said at the gate.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// The hash the gate showed. The proposal is made only if the item still has it.
    pub hash: String,
    /// The [`Tool::id`]s the person said yes to.
    #[serde(default)]
    pub consent: Vec<String>,
}

/// What happens to one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum What {
    New,
    Changed,
    Same,
    Removed,
    /// A licence notice that travels with the copy.
    Notice,
}

/// One file the gate shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GateFile {
    /// Where it is written in the workspace; for a link, its path inside the item.
    pub path: String,
    /// Its path inside the item.
    pub rel: String,
    pub what: What,
    pub lines: usize,
    pub bytes: usize,
    /// Its text, for the preview; none when it isn't text or is too long to carry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// It isn't UTF-8 text.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub binary: bool,
    /// The tools in it, by id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
}

/// The item's licence, as read from its source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Licence {
    /// An SPDX expression, `NOASSERTION` (a licence file nobody can read as a known licence, or no
    /// tree to read), or `NONE`.
    pub spdx: String,
    /// The licence file, relative to the source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub class: licence::Class,
    /// A warning for AGPL, BSL, an unknown licence, or none (plan 18 §4.5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// Everything the person sees before saying yes (SY-26).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gate {
    pub source: String,
    pub item: String,
    pub kind: ItemKind,
    pub name: String,
    pub mode: Mode,
    /// The item is adopted already: this is an update.
    pub update: bool,
    /// Where the copy lands; none for a link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// What the routing map makes of it there, such as `skill`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lands_as: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The content hash it is pinned to, and the one [`Answer::hash`] repeats.
    pub hash: String,
    /// For an update: the hash it is pinned to now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned: Option<String>,
    pub files: Vec<GateFile>,
    /// Hidden text; any stops the gate.
    pub hidden: Vec<Finding>,
    /// HTML comments, shown word for word.
    pub comments: Vec<Comment>,
    /// The skill scan.
    pub scan: Vec<Note>,
    /// What needs the person's yes.
    pub tools: Vec<Tool>,
    pub licence: Licence,
    /// The source is muted (a linked item reaches no agent until it isn't).
    pub muted: bool,
    /// Why the gate is stopped. Empty: it can be adopted once every tool has a yes.
    pub blocked: Vec<String>,
}

impl Gate {
    /// The tools still waiting for a yes, given these.
    pub fn waiting<'a>(&'a self, consent: &[String]) -> Vec<&'a Tool> {
        self.tools
            .iter()
            .filter(|t| !consent.contains(&t.id))
            .collect()
    }
}

/// What [`propose`] made.
#[derive(Debug, Clone)]
pub struct Adopted {
    pub proposal: Proposal,
    /// The item's new pin.
    pub entry: LockEntry,
    pub gate: Gate,
    /// The workspace paths of the tools the person said yes to: an agent config among them changes
    /// through this gate, so a fence that protects it lets these through (L1.4).
    pub consented: Vec<String>,
}

/// The gate and the bytes behind it.
struct Built {
    gate: Gate,
    files: BTreeMap<String, Vec<u8>>,
    old: BTreeMap<String, Vec<u8>>,
    notices: Vec<(String, Vec<u8>)>,
    existing: Option<LockEntry>,
}

/// Builds the gate for `ask`: fetches the item into a scratch folder in the cache, reads its
/// licence and scans every file. `layout` is the workspace's routing map, used to place a copy.
pub fn preview(
    root: &Path,
    cx: &Context,
    lock: &SourcesLock,
    layout: Option<&Layout>,
    ask: &Ask,
) -> Result<Gate, String> {
    build(root, cx, lock, layout, ask).map(|b| b.gate)
}

/// The proposal that adopts the item, if the gate lets it through. `today` is `YYYY-MM-DD`.
pub fn propose(
    root: &Path,
    cx: &Context,
    lock: &SourcesLock,
    layout: Option<&Layout>,
    ask: &Ask,
    answer: &Answer,
    today: &str,
) -> Result<Adopted, String> {
    let mut a = propose_files(root, cx, lock, layout, ask, answer, today)?;
    let g = &a.gate;
    let mut new_lock = lock.clone();
    new_lock
        .entries
        .retain(|e| !(e.item.source == g.source && e.item.path == g.item));
    new_lock.entries.push(a.entry.clone());
    if g.mode == Mode::Link && !g.update {
        // A linked item is read in place, so its switch in the source goes on.
        if let Some(s) = new_lock.sources.iter_mut().find(|s| s.id == g.source) {
            s.items
                .get_or_insert_with(Default::default)
                .insert(g.item.clone(), true);
        }
    }
    let lock_p = sy_write::sources::propose(root, &new_lock, &a.proposal.title, "")?;
    let changes = lock_p.map(|p| p.changes).unwrap_or_default();
    a.proposal.changes.extend(changes);
    Ok(a)
}

/// [`propose`] without the change to `sources.lock`, for a caller that adopts many items and
/// writes the lock once.
pub(crate) fn propose_files(
    root: &Path,
    cx: &Context,
    lock: &SourcesLock,
    layout: Option<&Layout>,
    ask: &Ask,
    answer: &Answer,
    today: &str,
) -> Result<Adopted, String> {
    if !sy_model::notice::is_date(today) {
        return Err(format!("{today} isn't YYYY-MM-DD"));
    }
    let b = build(root, cx, lock, layout, ask)?;
    let g = &b.gate;
    if g.hash != answer.hash {
        return Err(format!(
            "{} changed since the gate showed it ({} then, {} now). Open the gate again.",
            g.item,
            short_hash(&answer.hash),
            short_hash(&g.hash)
        ));
    }
    if !g.blocked.is_empty() {
        return Err(format!("Stopped at the gate: {}", g.blocked.join(" ")));
    }
    let waiting = g.waiting(&answer.consent);
    if !waiting.is_empty() {
        return Err(format!(
            "Refused until you say yes to each: {}.",
            waiting
                .iter()
                .map(|t| format!("{} {}", t.kind.word(), t.name))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    let mut changes: Vec<Change> = Vec::new();
    if let Some(place) = &g.place {
        for (rel, after) in &b.files {
            let path = join(place, rel);
            let before = b.old.get(rel).cloned().unwrap_or_default();
            changes.push(Change::new(&path, before, after.clone()));
        }
        for (rel, before) in &b.old {
            if !b.files.contains_key(rel) {
                changes.push(Change::remove(&join(place, rel), before.clone()));
            }
        }
        for (path, bytes) in &b.notices {
            changes.push(Change::new(path, Vec::new(), bytes.clone()));
        }
    }

    let entry = LockEntry {
        item: ItemRef {
            source: g.source.clone(),
            path: g.item.clone(),
            kind: Some(g.kind),
            name: Some(g.name.clone()),
        },
        kind: g.kind,
        commit: g.commit.clone(),
        version: g.version.clone(),
        hash: g.hash.clone(),
        licence: g.licence.spdx.clone(),
        adopted: b
            .existing
            .as_ref()
            .map_or_else(|| today.to_owned(), |e| e.adopted.clone()),
        mode: g.mode,
        path: g.place.clone(),
        combined_from: b.existing.as_ref().and_then(|e| e.combined_from.clone()),
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    };
    let verb = if g.update { "Update" } else { "Adopt" };
    let title = format!("{verb} {} from {}", g.name, g.source);
    let mut why = Vec::new();
    let pin = format!(
        "{}{}",
        g.commit
            .as_deref()
            .map(|c| format!("commit {} and ", short(c)))
            .or_else(|| g.version.as_deref().map(|v| format!("version {v} and ")))
            .unwrap_or_default(),
        short_hash(&g.hash)
    );
    match &g.place {
        Some(p) => why.push(format!(
            "{verb}s {} into {p}, pinned to {pin}. Its bytes are copied exactly.",
            g.item
        )),
        None => why.push(format!(
            "Links {} in place, pinned to {pin}. Nothing is copied.",
            g.item
        )),
    }
    why.push(format!("Licence: {}.", g.licence.spdx));
    if let Some(w) = &g.licence.warning {
        why.push(w.clone());
    }
    if !b.notices.is_empty() {
        why.push(format!(
            "Its licence notice travels with it: {}.",
            b.notices
                .iter()
                .map(|n| n.0.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !g.tools.is_empty() {
        why.push(format!(
            "You said yes to: {}.",
            g.tools
                .iter()
                .map(|t| format!("{} {} ({})", t.kind.word(), t.name, t.file))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    if !g.comments.is_empty() {
        why.push(format!(
            "It holds {} HTML comment{}; the diff shows them.",
            g.comments.len(),
            if g.comments.len() == 1 { "" } else { "s" }
        ));
    }
    let consented = g
        .tools
        .iter()
        .map(|t| match &g.place {
            Some(p) => join(p, rel_of(&t.file, &b.files)),
            None => t.file.clone(),
        })
        .collect();
    Ok(Adopted {
        proposal: Proposal {
            title,
            why: why.join("\n"),
            changes,
        },
        entry,
        gate: b.gate,
        consented,
    })
}

/// A tool's file as its key in `files`: a single-file item's one file is the empty key.
fn rel_of<'a>(shown: &'a str, files: &BTreeMap<String, Vec<u8>>) -> &'a str {
    if files.contains_key(shown) { shown } else { "" }
}

fn short(c: &str) -> &str {
    &c[..c.len().min(7)]
}

/// `sha256 7c1e…94b2`.
pub fn short_hash(h: &str) -> String {
    let hex = h.strip_prefix("sha256:").unwrap_or(h);
    if hex.len() < 8 {
        return format!("sha256 {hex}");
    }
    format!("sha256 {}…{}", &hex[..4], &hex[hex.len() - 4..])
}

fn build(
    root: &Path,
    cx: &Context,
    lock: &SourcesLock,
    layout: Option<&Layout>,
    ask: &Ask,
) -> Result<Built, String> {
    let source = lock
        .source(&ask.source)
        .ok_or_else(|| format!("no source {} in sources.lock", ask.source))?;
    if source.kind == SourceKind::Workspace {
        return Err(format!(
            "{} is your own workspace; its items aren't adopted through the gate",
            source.id
        ));
    }
    // The holding area's items come in through this gate too, in the import's batches (L6.9).
    let listing = crate::list(source, cx).map_err(|e| e.to_string())?;
    let item = listing
        .items
        .iter()
        .find(|i| i.path == ask.item)
        .ok_or_else(|| format!("{} doesn't list {}", source.id, ask.item))?;
    let existing = lock
        .entries
        .iter()
        .find(|e| e.item.source == source.id && e.item.path == item.path)
        .cloned();
    let mode = match &existing {
        Some(e) => e.mode,
        None if ask.link => Mode::Link,
        None => Mode::Copy,
    };

    let scratch = Scratch::new(cx)?;
    let got = crate::fetch(source, item, cx, &scratch.0).map_err(|e| e.to_string())?;
    if existing.as_ref().is_some_and(|e| e.hash == got.hash) {
        return Err(format!(
            "{} is adopted already and matches its source; there is nothing new to bring in",
            item.path
        ));
    }
    let mut files = files_of(&got.path)?;
    let commit = got.commit.clone().or_else(|| listing.commit.clone());
    let mut version = got
        .version
        .clone()
        .or_else(|| item.version.clone())
        .or_else(|| listing.version.clone());
    // A local folder that isn't a git repository has no commit or version: it is pinned by its
    // hash alone (L2.5 settles L2.1 against L2.4; `sy_model::sources::hash_pin`).
    if commit.is_none()
        && version.is_none()
        && item.remote.is_none()
        && matches!(Where::of(&source.location, cx), Ok(Where::Folder(_)))
    {
        version = Some(sy_model::sources::hash_pin(&got.hash));
    }

    let mut blocked = Vec::new();
    let place = match (&existing, mode) {
        (_, Mode::Link) => None,
        (Some(e), Mode::Copy) => e.path.clone(),
        (None, Mode::Copy) => Some(match &ask.place {
            Some(p) => checked_place(p)?,
            None => default_place(root, layout, item)?,
        }),
    };
    let old = match &place {
        Some(p) if existing.is_some() => {
            let at = sy_write::proposal::inside(root, p).map_err(|e| e.to_string())?;
            files_of(&at)?
        }
        _ => BTreeMap::new(),
    };
    if existing.is_none()
        && let Some(p) = &place
        && sy_write::lifecycle::occupied(root, p)?
    {
        blocked.push(format!(
            "Something is already at {p}. Choose another place."
        ));
    }

    // The licence, and the notice files it asks to travel with a copy.
    let (lic, notice_files) = licence_of(source, item, cx);
    // A copy names where it came from inside itself, so the link survives leaving the app.
    if place.is_some() {
        crate::stamp_origin(
            &source.location,
            item.bytes_at(),
            item.remote.as_ref(),
            item.kind,
            commit.as_deref(),
            &lic.spdx,
            &mut files,
        );
    }
    let leaf_name = item
        .bytes_at()
        .rsplit('/')
        .next()
        .filter(|l| *l != ".")
        .map(str::to_owned)
        .unwrap_or_else(|| crate::slug(&item.name));
    let notices: Vec<(String, Vec<u8>)> = if place.is_some() && existing.is_none() {
        let mut key = crate::slug(&item.path);
        if key.is_empty() {
            key = crate::slug(&leaf_name);
        }
        notice_files
            .into_iter()
            .map(|(name, bytes)| (format!("{NOTICES}/{}/{key}/{name}", source.id), bytes))
            .collect()
    } else {
        Vec::new()
    };

    let mut shown = Vec::new();
    let mut hidden_found = Vec::new();
    let mut comments = Vec::new();
    let mut scan = Vec::new();
    let mut tool_list = Vec::new();
    let mut budget = PREVIEW_TOTAL;
    let mut add = |rel_shown: &str, path: String, bytes: &[u8], what: What, tools_too: bool| {
        let text = std::str::from_utf8(bytes).ok();
        let mut ids = Vec::new();
        if let Some(t) = text {
            hidden_found.extend(hidden::scan(rel_shown, t));
            comments.extend(hidden::comments(rel_shown, t));
            scan.extend(tools::scan(rel_shown, t));
        }
        if tools_too {
            for t in tools::tools_in(rel_shown, bytes) {
                ids.push(t.id.clone());
                tool_list.push(t);
            }
        }
        let carry = text.filter(|t| t.len() <= PREVIEW_MAX && t.len() <= budget);
        if let Some(t) = carry {
            budget -= t.len();
        }
        GateFile {
            path,
            rel: rel_shown.to_owned(),
            what,
            lines: text.map_or(0, |t| t.lines().count()),
            bytes: bytes.len(),
            text: carry.map(str::to_owned),
            binary: text.is_none(),
            tools: ids,
        }
    };
    for (rel, bytes) in &files {
        let rel_shown = if rel.is_empty() {
            leaf_name.as_str()
        } else {
            rel.as_str()
        };
        let path = match &place {
            Some(p) => join(p, rel),
            None => rel_shown.to_owned(),
        };
        let what = match (&existing, old.get(rel)) {
            (None, _) => What::New,
            (Some(_), None) => What::New,
            (Some(_), Some(o)) if o == bytes => What::Same,
            (Some(_), Some(_)) => What::Changed,
        };
        // An update asks again only for hooks and MCP servers that are new or changed.
        let tools_too = existing.is_none() || what != What::Same;
        let f = add(rel_shown, path, bytes, what, tools_too);
        if f.binary && mode == Mode::Copy {
            blocked.push(format!(
                "{} isn't text, and a copy holds only text files. Link the item instead.",
                f.rel
            ));
        }
        shown.push(f);
    }
    for (rel, before) in &old {
        if !files.contains_key(rel) {
            let path = join(place.as_deref().unwrap_or(""), rel);
            shown.push(GateFile {
                path,
                rel: rel.clone(),
                what: What::Removed,
                lines: std::str::from_utf8(before).map_or(0, |t| t.lines().count()),
                bytes: before.len(),
                text: None,
                binary: false,
                tools: Vec::new(),
            });
        }
    }
    for (path, bytes) in &notices {
        let leaf = path.rsplit('/').next().unwrap_or(path).to_owned();
        let f = add(&leaf, path.clone(), bytes, What::Notice, false);
        if std::fs::symlink_metadata(root.join(path)).is_ok() {
            blocked.push(format!("Something is already at {path}."));
        }
        shown.push(f);
    }
    if existing.is_some() {
        tool_list.retain(|t| t.kind != ToolKind::Script);
    }

    if !hidden_found.is_empty() && (!ask.hidden_seen || hidden::never(&hidden_found)) {
        let mut where_: Vec<String> = hidden_found
            .iter()
            .map(|f| format!("{} line {} ({})", f.file, f.line, f.name))
            .collect();
        where_.dedup();
        where_.truncate(5);
        blocked.push(format!(
            "Hidden text in {} place{}: {}.",
            hidden_found.len(),
            if hidden_found.len() == 1 { "" } else { "s" },
            where_.join("; ")
        ));
    }
    if commit.is_none() && version.is_none() {
        blocked.push(format!(
            "{} has no commit or version to pin it to.",
            source.id
        ));
    }

    let lands_as = place
        .as_deref()
        .and_then(|p| layout.and_then(|l| lands_as(l, p, item.kind)));
    let gate = Gate {
        source: source.id.clone(),
        item: item.path.clone(),
        kind: item.kind,
        name: item.name.clone(),
        mode,
        update: existing.is_some(),
        place,
        lands_as,
        commit,
        version,
        hash: got.hash.clone(),
        pinned: existing.as_ref().map(|e| e.hash.clone()),
        files: shown,
        hidden: hidden_found,
        comments,
        scan,
        tools: tool_list,
        licence: if source.kind == SourceKind::HoldingArea {
            own_work()
        } else {
            licence_view(lic)
        },
        muted: source.muted,
        blocked,
    };
    Ok(Built {
        gate,
        files,
        old,
        notices,
        existing,
    })
}

/// An imported workspace is the person's own work: no licence to read, and nothing to warn about.
fn own_work() -> Licence {
    Licence {
        spdx: "NOASSERTION".to_owned(),
        file: None,
        class: licence::class("NOASSERTION"),
        warning: None,
    }
}

fn licence_view(d: licence::Detected) -> Licence {
    let class = licence::class(&d.spdx);
    let upper = d.spdx.to_ascii_uppercase();
    let warning = if d.spdx == "NONE" {
        Some("It has no licence, so copying it may not be allowed.".to_owned())
    } else if d.spdx == "NOASSERTION" {
        Some("Its licence couldn't be read. Check it before you copy it.".to_owned())
    } else if upper.contains("AGPL") {
        Some(
            "AGPL: sharing changed copies, even over a network, means sharing their source."
                .to_owned(),
        )
    } else if upper.contains("BUSL") || upper.contains("BSL-") || upper == "BSL" {
        Some("Business Source Licence: production use may need a paid licence.".to_owned())
    } else {
        None
    };
    Licence {
        spdx: d.spdx,
        file: d.file,
        class,
        warning,
    }
}

/// A place the person typed: a plain path inside the workspace.
fn checked_place(p: &str) -> Result<String, String> {
    let n = tree::normalise(p.trim().trim_end_matches('/'))
        .filter(|n| n != "." && tree::safe_rel(n).is_some())
        .ok_or_else(|| format!("{p:?} isn't a plain path inside the workspace"))?;
    if n == ".git" || n.starts_with(".git/") || n == sy_model::sources::FILE {
        return Err(format!("{n} can't hold an adopted item"));
    }
    Ok(n)
}

/// The folders each kind is placed in, in order of preference, and the type the routing map
/// should give it there.
fn homes(kind: ItemKind, leaf: &str) -> Option<(&'static [&'static str], Option<NodeType>)> {
    Some(match kind {
        ItemKind::Skill => (
            &["03-skills", "skills", ".claude/skills", ".agents/skills"][..],
            Some(NodeType::Skill),
        ),
        ItemKind::Agent => (&[".claude/agents"][..], None),
        ItemKind::Command => (&[".claude/commands"][..], None),
        ItemKind::Rule if leaf.ends_with(".mdc") => (&[".cursor/rules"][..], None),
        ItemKind::Rule => (&["rules", ".claude/rules"][..], None),
        ItemKind::Plugin => (&["plugins"][..], None),
        _ => return None,
    })
}

fn probe(place: &str, kind: ItemKind) -> String {
    if kind == ItemKind::Skill {
        format!("{place}/SKILL.md")
    } else {
        place.to_owned()
    }
}

/// Where a copy goes when the person doesn't say: the first home for its kind that exists in the
/// workspace and that the routing map types as that kind, then the first the map types so, then
/// the first that exists, then the first.
pub fn default_place(root: &Path, layout: Option<&Layout>, item: &Item) -> Result<String, String> {
    let at = item.bytes_at();
    let leaf = at
        .rsplit('/')
        .next()
        .filter(|l| *l != "." && !l.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| crate::slug(&item.name));
    let (dirs, want) = homes(item.kind, &leaf).ok_or_else(|| {
        format!(
            "A {} comes inside a plugin. Adopt its plugin, or link it.",
            item.kind.as_str()
        )
    })?;
    let typed = |d: &str| match (layout, want) {
        (Some(l), Some(t)) => matches!(
            l.classify(&probe(&format!("{d}/{leaf}"), item.kind)),
            Class::Typed { node_type, .. } if node_type == t
        ),
        _ => true,
    };
    let exists = |d: &str| root.join(d).is_dir();
    let pick = dirs
        .iter()
        .find(|d| exists(d) && typed(d))
        .or_else(|| dirs.iter().find(|d| typed(d)))
        .or_else(|| dirs.iter().find(|d| exists(d)))
        .unwrap_or(&dirs[0]);
    Ok(format!("{pick}/{leaf}"))
}

/// What the routing map makes of the item at `place`: `skill`, or `skill (command)`.
pub fn lands_as(layout: &Layout, place: &str, kind: ItemKind) -> Option<String> {
    match layout.classify(&probe(place, kind)) {
        Class::Typed { node_type, subtype } => Some(match subtype {
            Some(s) => format!("{} ({s})", node_type.as_str()),
            None => node_type.as_str().to_owned(),
        }),
        _ => None,
    }
}

/// The tree an item sits in, and its path there: for the licence, which may be in a folder above.
fn tree_of(
    source: &Source,
    item: &Item,
    cx: &Context,
) -> Option<(PathBuf, String, Option<tree::Held>)> {
    let open = |loc: &str, at: Option<&str>| -> Option<(PathBuf, Option<tree::Held>)> {
        match Where::of(loc, cx).ok()? {
            Where::Folder(p) => Some((p, None)),
            Where::Git(url) => {
                let co = tree::checkout(&url, at, cx).ok()?;
                Some((co.root, Some(co.held)))
            }
        }
    };
    if let Some(r) = &item.remote {
        let (root, held) = open(&r.url, r.commit.as_deref().or(r.git_ref.as_deref()))?;
        return Some((root, r.path.clone().unwrap_or_else(|| ".".to_owned()), held));
    }
    match source.kind {
        SourceKind::GitRepo | SourceKind::PluginMarketplace => {
            let (root, held) = open(&source.location, source.git_ref.as_deref())?;
            Some((root, item.bytes_at().to_owned(), held))
        }
        _ => None,
    }
}

/// Whether a file name is a licence notice (`NOTICE`, `NOTICE.txt`, `NOTICE.md`).
fn is_notice(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "notice" || n == "notice.txt" || n == "notice.md"
}

/// The item's licence, and the notice files beside its licence that the copy doesn't hold already.
pub(crate) fn licence_of(
    source: &Source,
    item: &Item,
    cx: &Context,
) -> (licence::Detected, Vec<(String, Vec<u8>)>) {
    let Some((root, rel, _held)) = tree_of(source, item, cx) else {
        return (
            licence::Detected {
                spdx: "NOASSERTION".to_owned(),
                file: None,
            },
            Vec::new(),
        );
    };
    let d = licence::detect(&root, &rel);
    let mut notices = Vec::new();
    if let Some(file) = &d.file {
        let dir = file.rsplit_once('/').map_or("", |(d, _)| d);
        // A notice inside the item travels with it already.
        let inside = rel == "."
            || (root.join(&rel).is_dir() && (dir == rel || dir.starts_with(&format!("{rel}/"))));
        if !inside && let Ok(entries) = std::fs::read_dir(root.join(dir)) {
            let mut names: Vec<String> = entries
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| is_notice(n))
                .collect();
            names.sort();
            for n in names {
                if let Ok(b) = sy_model::text::read_capped(root.join(dir).join(&n)) {
                    notices.push((n, b));
                }
            }
        }
    }
    (d, notices)
}
