//! Preview and write (Stage L item L6.7; plan 18 §7.2 steps 5–6; D243; screens SY-87, SY-88).
//!
//! After a pick, a tailored setup or blank, the person sees every file the new workspace will
//! hold, and where each came from, before anything is written. Then one step writes it.
//!
//! - **Fetch** ([`fetch`]): each catalog item to copy is read at its pinned commit through
//!   sy-source's git connector, into the cache. The app asks for one item at a time, so it can show
//!   progress and each failure. An item that can't be read is linked instead, with the reason.
//! - **Build** ([`build`]): Create's plan for the spec, plus the kept catalog items (each a
//!   [`Copy`], from [`start::adopted`]). The person can drop any catalog item first.
//! - **Preview** ([`preview`]): the plan's files grouped by where they land (contract and context,
//!   skills, connectors and checks), a skill folder as one row, each with its origin and licence,
//!   and the start of its text.
//! - **Write**: the plan through Create's writer (`crate::write`), one proposal through sy-write,
//!   all or nothing, into a new empty folder.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sy_source::catalog::Catalog;
use sy_source::catalog::bundle::BundleItem;

use crate::start::{self, Copy};
use crate::{Content, Plan, PlanFile, Source, registry};

/// A catalog item, as the app names it: its source and its path there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ItemKey {
    pub source: String,
    pub path: String,
}

impl ItemKey {
    pub fn of(i: &BundleItem) -> ItemKey {
        ItemKey {
            source: i.provenance.source.clone(),
            path: i.provenance.path.clone(),
        }
    }
}

/// How fetching one item went (the progress list on SY-87).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Fetched {
    pub key: ItemKey,
    pub name: String,
    /// `copied` (its files are in the cache), `linked` (a link by kind: nothing to fetch) or
    /// `failed` (it will be linked instead).
    pub state: String,
    pub files: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
}

/// A catalog item by its key; an error when the catalog has no such bundle item.
pub fn item(catalog: &Catalog, key: &ItemKey) -> Result<BundleItem, String> {
    start::find(catalog, &key.source, &key.path)
        .ok_or_else(|| format!("{}/{} isn't in the starter catalog", key.source, key.path))
}

/// The item's files at its pin, or none for an item that is linked by kind.
fn files_of(
    i: &BundleItem,
    cx: &sy_source::Context,
) -> Option<Result<Vec<sy_source::catalog::fetch::CopiedFile>, String>> {
    start::placement(i).place.as_ref()?;
    Some(sy_source::catalog::fetch::files(
        &i.provenance,
        i.kind,
        &i.name,
        cx,
    ))
}

/// Fetches one item into the cache and says how it went.
pub fn fetch(catalog: &Catalog, key: &ItemKey, cx: &sy_source::Context) -> Result<Fetched, String> {
    let i = item(catalog, key)?;
    let (state, files, why) = match files_of(&i, cx) {
        None => ("linked", 0, None),
        Some(Ok(f)) => ("copied", f.len() as u32, None),
        Some(Err(e)) => ("failed", 0, Some(e)),
    };
    Ok(Fetched {
        key: key.clone(),
        name: i.name,
        state: state.to_owned(),
        files,
        why,
    })
}

/// An item that was meant to be copied and is linked instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Fallback {
    pub key: ItemKey,
    pub name: String,
    pub why: String,
}

/// Each kept item with its [`Copy`], and the items that fell back to links.
pub type Kept = (Vec<(BundleItem, Copy)>, Vec<Fallback>);

/// What the write will place from the catalog: each kept item made into a [`Copy`] (copied, or
/// linked when it is a link by kind or couldn't be read), with the ones that fell back to links.
pub fn copies(
    catalog: &Catalog,
    keep: &[ItemKey],
    cx: &sy_source::Context,
    date: &str,
) -> Result<Kept, String> {
    let mut out = Vec::new();
    let mut fallbacks = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for key in keep {
        if !seen.insert(key.clone()) {
            continue;
        }
        let i = item(catalog, key)?;
        let files = match files_of(&i, cx) {
            None => None,
            Some(Ok(f)) => Some(f),
            Some(Err(why)) => {
                fallbacks.push(Fallback {
                    key: key.clone(),
                    name: i.name.clone(),
                    why,
                });
                None
            }
        };
        let c = start::adopted(&i, files, date);
        out.push((i, c));
    }
    Ok((out, fallbacks))
}

/// The catalog source a copied file records, as Create's plan names it.
fn reference(c: &Copy) -> String {
    format!(
        "catalog: {}/{}@{}",
        c.entry.item.source,
        c.entry.item.path,
        c.entry.commit.as_deref().unwrap_or("")
    )
}

/// **Until L6.8 (PR #164) lands:** the copies put into the plan Create built: each copy's files
/// at its place, and `sources.lock` with every item's entry (copied or linked). An item whose
/// place is already filled, by Create or by an earlier copy, is refused: a copied skill keeps
/// its own name, so two skills of one name clash rather than one being renamed. When #164 lands, `spec.adopted` takes the copies before
/// `create::build` and this goes (Create then also writes the seed record and joins the copied
/// skills to the registry).
///
/// Each markdown copy gets its permanent ID from `seed` (the spec's id), as every note Create
/// writes does; the model's rule puts it where the drift audit can undo it exactly.
pub fn place(mut plan: Plan, copies: &[Copy], seed: &str) -> Result<Plan, String> {
    if copies.is_empty() {
        return Ok(plan);
    }
    for c in copies {
        let Some(place) = c.place.as_deref() else {
            continue;
        };
        let at = place.trim_end_matches('/');
        if plan
            .files
            .iter()
            .any(|f| f.path == at || f.path.starts_with(&format!("{at}/")))
        {
            let what = if at.starts_with("03-skills/") {
                "a skill of that name"
            } else {
                "that place"
            };
            return Err(format!(
                "{}/{}: {at} is already in the workspace ({what} is there)",
                c.entry.item.source, c.entry.item.path
            ));
        }
        for f in &c.files {
            let path = if f.path.is_empty() {
                at.to_owned()
            } else {
                format!("{at}/{}", f.path)
            };
            let text = if path.ends_with(".md") {
                sy_model::id::with_id_for_copy(&f.text, &crate::create::node_id(seed, &path))
            } else {
                f.text.clone()
            };
            plan.files.push(PlanFile {
                path,
                content: Content::Text { text },
                source: Source {
                    kind: "import".to_owned(),
                    reference: reference(c),
                },
                purpose: Some("a catalog copy".to_owned()),
            });
        }
    }
    list_copied_skills(&mut plan, copies)?;
    let lock = sy_model::sources::SourcesLock {
        entries: copies.iter().map(|c| c.entry.clone()).collect(),
        ..Default::default()
    };
    plan.files.push(PlanFile {
        path: sy_model::sources::FILE.to_owned(),
        content: Content::Text {
            text: lock.sorted().to_text(),
        },
        source: Source {
            kind: "create".to_owned(),
            reference: "where the catalog items came from".to_owned(),
        },
        purpose: Some("where the catalog items came from".to_owned()),
    });
    let plan = crate::normalize(plan);
    let problems = crate::validate(&plan);
    if problems.is_empty() {
        Ok(plan)
    } else {
        Err(problems.join("; "))
    }
}

/// The copied skills joined to the lists Create wrote before they were placed: the registry, which
/// is where a request finds a skill, the skills index and the paste pack.
fn list_copied_skills(plan: &mut Plan, copies: &[Copy]) -> Result<(), String> {
    let copied: Vec<&str> = copies
        .iter()
        .filter_map(|c| c.place.as_deref()?.strip_prefix("03-skills/"))
        .map(|n| n.trim_end_matches('/'))
        .collect();
    let mut entries = Vec::new();
    for f in &plan.files {
        if let Content::Text { text } = &f.content
            && let Some(name) = f
                .path
                .strip_prefix("03-skills/")
                .and_then(|p| p.strip_suffix("/SKILL.md"))
                .filter(|n| !n.contains('/'))
            && let Some(e) = registry::entry(name, text)
        {
            entries.push((copied.contains(&name), e));
        }
    }
    let (is_copy, entries): (Vec<bool>, Vec<registry::Entry>) = entries.into_iter().unzip();
    let entries = registry::findable(&entries);
    let new = || {
        entries
            .iter()
            .zip(&is_copy)
            .filter(|(_, c)| **c)
            .map(|(e, _)| e)
    };
    if new().next().is_none() {
        return Ok(());
    }
    let mut edit = |path: &str, change: &dyn Fn(&mut String)| {
        let text = plan.files.iter_mut().find_map(|f| match &mut f.content {
            Content::Text { text } if f.path == path => Some(text),
            _ => None,
        });
        text.map(change).ok_or(format!("Create wrote no {path}"))
    };
    edit(registry::REGISTRY, &|t| {
        *t = registry::text(&registry::render(&entries));
    })?;
    edit("03-skills/_INDEX.md", &|t| {
        t.extend(new().map(registry::index_line));
    })?;
    edit(".agents/context-pack.md", &|t| {
        // After the last skill: what follows them is the projects, when there are any.
        let at = t.find("\n## Projects\n").unwrap_or(t.len());
        t.insert_str(at, &new().map(registry::pack_line).collect::<String>());
    })
}

/// Create's plan for the spec with the kept catalog items in it.
pub fn build(spec: &crate::create::Spec, copies: &[Copy], date: &str) -> Result<Plan, String> {
    place(crate::create::build(spec, date)?, copies, &spec.id)
}

/// One row of the preview: a file, or a skill folder as one row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PreviewRow {
    /// The file, or the folder (ending in `/`).
    pub path: String,
    /// `yours` (made from the answers or Create's templates), `default` (a Synapse default),
    /// `catalog` (a copy) or `link` (read in place, nothing written).
    pub origin: String,
    /// Where it came from, in words: a default's name, a source's location, what a file is for.
    pub from: String,
    /// A catalog item's licence.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub licence: Option<String>,
    /// The catalog item, which the person can drop before writing.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub key: Option<ItemKey>,
    /// The commit a catalog item is pinned at.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
    /// The files the row holds, for a folder.
    pub files: Vec<String>,
    pub bytes: u32,
    /// The file the preview shows: the row's own, or a folder's `SKILL.md`.
    pub lead: String,
    /// The start of the lead file's text.
    pub text: String,
    /// About how many tokens the lead file is.
    pub tokens: u32,
}

/// The rows of one group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PreviewGroup {
    /// `contract`, `skills` or `connectors`.
    pub id: String,
    /// How many files the group writes.
    pub files: u32,
    pub rows: Vec<PreviewRow>,
}

/// Every file the plan will write, grouped, with the linked items and the fallbacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Preview {
    pub groups: Vec<PreviewGroup>,
    /// Files the write makes, in all.
    pub files: u32,
    pub fallbacks: Vec<Fallback>,
}

/// The preview pane holds this many lines of a file at most.
const HEAD_LINES: usize = 80;

fn head(text: &str) -> String {
    let mut out: String = text.lines().take(HEAD_LINES).collect::<Vec<_>>().join("\n");
    if text.lines().nth(HEAD_LINES).is_some() {
        out.push_str("\n…");
    }
    out
}

/// The checks' skills: they sit with the connectors (SY-87: "Connectors and checks").
const CHECKS: [&str; 4] = ["done-gate", "close-out", "plan-ahead", "self-improve"];

/// Which group a file lands in, and the row it joins (a skill's folder, or itself).
fn group_of(path: &str) -> (&'static str, String) {
    if let Some(rest) = path.strip_prefix("03-skills/")
        && let Some((name, _)) = rest.split_once('/')
    {
        let row = format!("03-skills/{name}/");
        return (
            if CHECKS.contains(&name) {
                "connectors"
            } else {
                "skills"
            },
            row,
        );
    }
    if path.starts_with(crate::filing::DIR) {
        return ("contract", format!("{}/", crate::filing::DIR));
    }
    let g = if path.starts_with("03-skills/") || path.starts_with(crate::fit::DIR) {
        "skills"
    } else if path == sy_model::sources::FILE
        || path == "06-context/change-ledger.jsonl"
        || path == "workspace.json"
        || path == ".gitignore"
    {
        "connectors"
    } else {
        "contract"
    };
    (g, path.to_owned())
}

fn origin_of(f: &PlanFile) -> (&'static str, String) {
    match f.source.kind.as_str() {
        "template" => (
            "default",
            f.purpose
                .as_deref()
                .and_then(|p| p.strip_prefix("a starter default: "))
                .map_or_else(
                    || "Synapse default".to_owned(),
                    |n| format!("Synapse default: {n}"),
                ),
        ),
        "import" if f.source.reference.starts_with("catalog: ") => ("catalog", String::new()),
        _ => (
            "yours",
            f.purpose
                .as_deref()
                .map_or_else(|| "Made from your answers".to_owned(), upper),
        ),
    }
}

fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The source's location as a person reads it (`owner/repo`).
fn shown_location(l: &str) -> String {
    l.trim_start_matches("https://github.com/")
        .trim_end_matches(".git")
        .to_owned()
}

/// The preview of a plan built by [`build`] from `copies`.
pub fn preview(plan: &Plan, copies: &[(BundleItem, Copy)], fallbacks: Vec<Fallback>) -> Preview {
    let mut rows: BTreeMap<(&'static str, String), PreviewRow> = BTreeMap::new();
    for f in &plan.files {
        let (group, row) = group_of(&f.path);
        let text = match &f.content {
            Content::Text { text } => text.as_str(),
            Content::Copy { .. } => "",
        };
        let (origin, from) = origin_of(f);
        let r = rows
            .entry((group, row.clone()))
            .or_insert_with(|| PreviewRow {
                path: row.clone(),
                origin: origin.to_owned(),
                from: from.clone(),
                licence: None,
                key: None,
                commit: None,
                files: Vec::new(),
                bytes: 0,
                lead: String::new(),
                text: String::new(),
                tokens: 0,
            });
        r.files.push(f.path.clone());
        r.bytes += text.len() as u32;
        // A folder shows its SKILL.md, or its first file.
        let lead = r.lead.is_empty() || f.path.ends_with("/SKILL.md");
        if lead {
            r.lead = f.path.clone();
            r.text = head(text);
            r.tokens = (text.len() / 4) as u32;
            if !row.ends_with('/') || f.path.ends_with("/SKILL.md") {
                r.origin = origin.to_owned();
                r.from = from;
            }
        }
    }
    // Catalog rows name their source, commit and licence; linked items get rows of their own.
    for (i, c) in copies {
        let from = shown_location(&i.provenance.location);
        let key = Some(ItemKey::of(i));
        match &c.place {
            Some(place) => {
                let row = format!("{}/", place.trim_end_matches('/'));
                let (group, _) = group_of(&format!("{row}x"));
                if let Some(r) = rows.get_mut(&(group, row)) {
                    r.origin = "catalog".to_owned();
                    r.from = from;
                    r.licence = Some(i.provenance.licence.clone());
                    r.key = key;
                    r.commit = Some(i.provenance.commit.clone());
                }
            }
            None => {
                rows.insert(
                    ("connectors", format!("~{}", i.name)),
                    PreviewRow {
                        path: i.name.clone(),
                        origin: "link".to_owned(),
                        from,
                        licence: Some(i.provenance.licence.clone()),
                        key,
                        commit: Some(i.provenance.commit.clone()),
                        files: Vec::new(),
                        bytes: 0,
                        lead: String::new(),
                        text: String::new(),
                        tokens: 0,
                    },
                );
            }
        }
    }
    let groups = ["contract", "skills", "connectors"]
        .iter()
        .map(|g| {
            let mut rows: Vec<PreviewRow> = rows
                .iter()
                .filter(|((k, _), _)| k == g)
                .map(|(_, r)| r.clone())
                .collect();
            // The contract first, then the person's files, then the hidden ones (an app's pointer).
            rows.sort_by_key(|r| {
                // The notes on how skills fit the person lead their group: they're new to them.
                let note = r.path.starts_with(&format!("{}/", crate::fit::DIR));
                (r.path != "AGENTS.md", !note, r.path.starts_with('.'))
            });
            PreviewGroup {
                id: (*g).to_owned(),
                files: rows.iter().map(|r| r.files.len() as u32).sum(),
                rows,
            }
        })
        .filter(|g| !g.rows.is_empty())
        .collect();
    Preview {
        groups,
        files: plan.files.len() as u32,
        fallbacks,
    }
}

#[cfg(test)]
#[path = "preview_tests.rs"]
mod tests;
