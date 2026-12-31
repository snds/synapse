//! Skip to a starter persona, or a blank workspace (Stage L item L6.6; plan 18 §7.2–§7.3, §7.5;
//! D263; screens SY-80, SY-85, SY-86).
//!
//! Anyone can skip the interview and pick one of the nine starter personas, or ask for a blank
//! workspace. Both end in Create (`crate::create::build`), the one generator:
//!
//! - **[`apply`]** turns a choice ([`Start`]) into Create's spec ([`spec`] starts one from a name).
//!   It is the one function that maps a persona pick to Create's inputs, so the interview's tailored setup (L6.2) and the preview and
//!   write (L6.7) start from the same place.
//!   - **A persona:** its bundle's Synapse defaults (the base's and its own) go in the spec's
//!     `defaults`. Its bundle items that are on are returned as [`Placement`]s: where each one
//!     goes in the new workspace, copied or linked, with its pin. The preview and write (L6.7)
//!     read each at its pin and make it a [`Copy`] with [`adopted`]: the seam for L6.8's
//!     `adopted` (PR #164).
//!   - **Blank:** Create with the common base's Synapse defaults only. No catalog items, so no
//!     skills, no method and no connectors from any source (J2: "nothing opinionated").
//! - **[`cards`]** is what the persona cards show (SY-85), from the catalog this build carries.
//! - **[`skeleton`]** groups a plan's files into the baseline's parts (plan 18 §7.2), for the
//!   blank screen's tree (SY-86).

use serde::{Deserialize, Serialize};
use sy_model::sources::ItemKind;
use sy_source::catalog::bundle::{self, BundleItem};
use sy_source::catalog::{Catalog, Part};

use crate::create::Spec;

/// How a person chose to start, when they skipped the interview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum Start {
    /// One of the nine starter personas, by id or number.
    Persona { persona: String },
    /// The baseline only.
    Blank,
}

impl Start {
    /// `blank`, or a persona's id or number (`designer`, `3`).
    pub fn parse(s: &str) -> Start {
        if s == "blank" {
            Start::Blank
        } else {
            Start::Persona {
                persona: s.to_owned(),
            }
        }
    }
}

/// Who the workspace is for. The skip path asks only this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub name: String,
    /// Short, lowercase; made from the name when empty.
    #[serde(default)]
    pub handle: String,
}

/// Where one catalog item goes in the new workspace (the placement L6.8's X18 test uses).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Placement {
    pub name: String,
    /// The item's kind (`skill`, `plugin`, `folder`, `mcp-server`…).
    pub kind: String,
    /// The folder the copy goes in, or none for a linked item, read in place.
    pub place: Option<String>,
    /// `copy` or `link`.
    pub mode: String,
    pub source: String,
    pub path: String,
    pub commit: String,
    pub licence: String,
    /// From the common base rather than the persona's own manifest.
    pub base: bool,
}

/// A choice made into Create's spec, with the catalog items it would bring in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Started {
    pub spec: Spec,
    /// The persona's id, or none for blank.
    pub persona: Option<String>,
    /// The bundle items that are on, each with where it goes. Empty for blank.
    pub placements: Vec<Placement>,
}

/// A name as a folder: lowercase letters, digits and hyphens.
pub fn slug(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    s.split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Where one bundle item goes, before its files are read. Skills and plugins are copied into the skills area, so the router
/// loads them like any other skill; a folder (a filing template) into `00-bootstrap/templates/`;
/// a connector, or any other kind, is linked: read in place, never copied (plan 18 §4.3, D246).
///
/// The folder is named for the catalog item here. Once its files are read, a copied skill goes
/// under its own name instead ([`skill_name`], in [`adopted`]): a skill's folder must match its
/// `name`, and a catalog item's name can differ (`blader-humanizer` holds `humanizer`).
pub fn placement(i: &BundleItem) -> Placement {
    let name = slug(&i.name);
    let place = match i.kind {
        ItemKind::Skill | ItemKind::Plugin => Some(format!("03-skills/{name}")),
        ItemKind::Folder => Some(format!("00-bootstrap/templates/{name}")),
        _ => None,
    };
    Placement {
        name: i.name.clone(),
        kind: i.kind.as_str().to_owned(),
        mode: if place.is_some() { "copy" } else { "link" }.to_owned(),
        place,
        source: i.provenance.source.clone(),
        path: i.provenance.path.clone(),
        commit: i.provenance.commit.clone(),
        licence: i.provenance.licence.clone(),
        base: i.base,
    }
}

/// The spec for a choice. The person's name fills the contract; the rest comes from the choice.
pub fn spec(catalog: &Catalog, start: &Start, person: &Person) -> Result<Started, String> {
    let name = person.name.trim();
    if name.is_empty() {
        return Err("a name for the workspace's contract".to_owned());
    }
    let handle = match slug(&person.handle) {
        h if !h.is_empty() => h,
        _ => slug(name.split_whitespace().next().unwrap_or(name)),
    };
    let handle = if handle.is_empty() {
        "me".to_owned()
    } else {
        handle
    };
    let id = match start {
        Start::Blank => "blank".to_owned(),
        Start::Persona { persona } => catalog
            .persona(persona)
            .map_or_else(|| persona.clone(), |p| p.id.clone()),
    };
    let base = Spec {
        id: format!("{handle}-{id}"),
        name: name.to_owned(),
        handle,
        set: Default::default(),
        skills: Vec::new(),
        projects: Vec::new(),
        project_details: Default::default(),
        knowledge: Vec::new(),
        defaults: Vec::new(),
        adopted: Vec::new(),
    };
    apply(catalog, start, base)
}

/// A choice applied to a spec: the one place a persona pick (or blank) becomes Create's inputs.
/// The spec's own answers stay; the choice's Synapse defaults are added after any it already
/// names. `sy create --persona` and the app both come through here.
///
/// The placements are copied by the preview and write (L6.7, [`crate::preview`]): each is read at
/// its pinned commit and made into a [`Copy`] by [`adopted`], the seam for L6.8's `adopted`
/// (PR #164). Reading needs the network, so it isn't done here; this stays offline.
pub fn apply(catalog: &Catalog, start: &Start, mut spec: Spec) -> Result<Started, String> {
    let (persona, defaults, placements): (Option<String>, Vec<String>, Vec<Placement>) = match start
    {
        Start::Blank => {
            let base = catalog
                .base()
                .ok_or("the catalog has no common base".to_owned())?;
            let defaults = base.defaults.iter().map(|d| d.id.clone()).collect();
            (None, defaults, Vec::new())
        }
        Start::Persona { persona } => {
            if catalog.persona(persona).is_some_and(|p| p.number == 0) {
                return Err("the common base isn't a persona to pick".to_owned());
            }
            let b = bundle::bundle(catalog, persona)?;
            let defaults = b.defaults.iter().map(|d| d.id.clone()).collect();
            let placements = b.items.iter().filter(|i| i.on).map(placement).collect();
            (Some(b.id), defaults, placements)
        }
    };
    for d in defaults {
        if !spec.defaults.contains(&d) {
            spec.defaults.push(d);
        }
    }
    Ok(Started {
        spec,
        persona,
        placements,
    })
}

/// One catalog item as the write takes it: its place, its files at the pinned commit, and its
/// `sources.lock` entry (L6.7). The fields are those of L6.8's `create::Adopted` (PR #164), so
/// when it lands each one becomes an `Adopted` field for field (see [`adopted`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Copy {
    /// Where the copy goes; none for a linked item, read in place.
    pub place: Option<String>,
    /// The copy's files, by path under `place`. Empty for a linked item.
    pub files: Vec<CopyFile>,
    /// Its `sources.lock` entry: source, commit, hash and licence. A copy's `path` is `place`.
    pub entry: sy_model::sources::LockEntry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyFile {
    pub path: String,
    pub text: String,
}

/// The `name` in a copy's own `SKILL.md` (at the top of the copy), when it is a valid skill name:
/// lowercase letters, digits and single inner hyphens, 64 characters at most. A copied skill is
/// placed under it, since its bytes can't change to match a folder.
pub fn skill_name(files: &[sy_source::catalog::fetch::CopiedFile]) -> Option<String> {
    let skill = files.iter().find(|f| f.path == "SKILL.md")?;
    let sy_index::parse::Frontmatter::Ok(fm) = sy_index::parse::frontmatter_of(&skill.text) else {
        return None;
    };
    let name = fm.get("name")?.as_str()?.trim();
    (!name.is_empty() && name.len() <= 64 && slug(name) == name).then(|| name.to_owned())
}

/// **The seam for L6.8's `adopted` (PR #164).** One bundle item made into what the write takes:
/// copied at its [`placement`] with `files` (read at its pin by `sy_source::catalog::fetch`), or
/// linked when it is a link by kind or when its files couldn't be read (`files` is none). A skill
/// goes under its own frontmatter `name` ([`skill_name`]), else the catalog item's. Its lock
/// entry is `Provenance::lock_entry`, dated `adopted` (`YYYY-MM-DD`), with the copy's place.
///
/// Today [`crate::preview::place`] puts these into the plan Create built. When #164 lands, the
/// caller sets `spec.adopted` from them before `create::build` instead (each [`Copy`] is an
/// `Adopted` with the same fields), and `preview::place` goes.
pub fn adopted(
    item: &BundleItem,
    files: Option<Vec<sy_source::catalog::fetch::CopiedFile>>,
    adopted: &str,
) -> Copy {
    let at = placement(item);
    match (at.place, files) {
        (Some(place), Some(files)) => {
            let place = match (item.kind, skill_name(&files)) {
                (ItemKind::Skill | ItemKind::Plugin, Some(name)) => format!("03-skills/{name}"),
                _ => place,
            };
            // Each seeded copy names its origin inside itself, as an adopted one does.
            let mut stamped: std::collections::BTreeMap<String, Vec<u8>> = files
                .into_iter()
                .map(|f| (f.path, f.text.into_bytes()))
                .collect();
            let p = &item.provenance;
            sy_source::stamp_origin(
                &p.location,
                &p.path,
                None,
                item.kind,
                Some(&p.commit),
                &p.licence,
                &mut stamped,
            );
            Copy {
                entry: item
                    .provenance
                    .lock_entry(item.kind, &item.name, adopted, Some(&place)),
                place: Some(place),
                files: stamped
                    .into_iter()
                    .map(|(path, bytes)| CopyFile {
                        path,
                        text: String::from_utf8(bytes).expect("stamping keeps text as text"),
                    })
                    .collect(),
            }
        }
        _ => Copy {
            place: None,
            files: Vec::new(),
            entry: item
                .provenance
                .lock_entry(item.kind, &item.name, adopted, None),
        },
    }
}

/// A bundle item by its source and path, from any persona's bundle (the base's included). Only
/// these can be fetched or written: the app names an item, never where to read it.
pub fn find(catalog: &Catalog, source: &str, path: &str) -> Option<BundleItem> {
    bundle::bundles(catalog).into_iter().find_map(|b| {
        b.items
            .into_iter()
            .find(|i| i.provenance.source == source && i.provenance.path == path)
    })
}

/// One persona card (SY-85).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StartCard {
    pub id: String,
    pub number: u32,
    pub name: String,
    pub summary: String,
    pub method: String,
    pub filing: String,
    pub gate: String,
    /// The everyday persona: the lightest, and the interview's fallback.
    pub default: bool,
    /// Skills and methods that are on, base included.
    pub skills: u32,
    /// The persona's own skills that are on, in manifest order.
    pub skill_names: Vec<String>,
    /// The persona's own connectors that are on, in manifest order.
    pub connectors: Vec<String>,
    pub add_ons: u32,
    pub defaults: u32,
}

/// What every persona shares (the line under the cards).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StartBase {
    pub skills: Vec<String>,
    pub connectors: Vec<String>,
    /// The base's Synapse defaults: what a blank workspace gets on top of Create's baseline.
    pub defaults: Vec<String>,
}

/// The skip path's choices: the nine cards and the base they share.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StartOptions {
    pub personas: Vec<StartCard>,
    pub base: StartBase,
}

/// The cards, from the catalog's bundles.
pub fn cards(catalog: &Catalog) -> StartOptions {
    let personas = bundle::bundles(catalog)
        .into_iter()
        .map(|b| {
            let own = |part: &[Part]| -> Vec<String> {
                b.items
                    .iter()
                    .filter(|i| i.on && !i.base && part.contains(&i.part))
                    .map(|i| i.name.clone())
                    .collect()
            };
            StartCard {
                skill_names: own(&[Part::Skill, Part::Method]),
                connectors: own(&[Part::Connector]),
                id: b.id,
                number: b.number,
                name: b.name,
                summary: b.summary,
                method: b.method,
                filing: b.filing,
                gate: b.gate,
                default: b.default,
                skills: b.counts.skills as u32,
                add_ons: b.counts.add_ons as u32,
                defaults: b.counts.defaults as u32,
            }
        })
        .collect();
    let base = catalog.base();
    let on = |part: Part| -> Vec<String> {
        base.map(|p| {
            p.items
                .iter()
                .filter(|i| i.part == part && i.offer == sy_source::catalog::Offer::Bundle)
                .map(|i| i.name.clone())
                .collect()
        })
        .unwrap_or_default()
    };
    StartOptions {
        personas,
        base: StartBase {
            skills: on(Part::Skill),
            connectors: on(Part::Connector),
            defaults: base
                .map(|p| p.defaults.iter().map(|d| d.id.clone()).collect())
                .unwrap_or_default(),
        },
    }
}

/// One part of the baseline (plan 18 §7.2), with the plan's files that make it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SkeletonPart {
    /// `contract`, `context`, `routing`, `handoff`, `session`, `checks`, `ledger` or `other`.
    pub id: String,
    /// The file that stands for the part, or the folder most of its files share (ending in `/`).
    pub path: String,
    pub files: Vec<String>,
}

/// Which baseline part a planned file belongs to. First match wins.
fn part_of(path: &str) -> &'static str {
    let skill = |n: &str| path.starts_with(&format!("03-skills/{n}/"));
    if path == "AGENTS.md" {
        "contract"
    } else if path == "06-context/change-ledger.jsonl" {
        "ledger"
    } else if path == "06-context/session-log.md"
        || path.starts_with("07-projects/") && path.ends_with("/SESSION-STATE.md")
    {
        "handoff"
    } else if skill("session-start") || skill("session-end") {
        "session"
    } else if ["done-gate", "close-out", "plan-ahead", "self-improve"]
        .iter()
        .any(|n| skill(n))
    {
        "checks"
    } else if path == "workspace.json"
        || path == ".gitignore"
        || path.starts_with("03-skills/")
        || path.starts_with(".agents/")
        || path.starts_with(".cursor/")
        || path.starts_with(".github/")
        || path.starts_with(".windsurf/")
        || path == "CLAUDE.md"
        || path == "GEMINI.md"
        || path == "README.md"
        || path == "llms.txt"
        || path.ends_with("learning-routing.md")
        || path.starts_with(crate::filing::DIR)
        || path.starts_with("00-inbox/")
    {
        "routing"
    } else if [
        "06-context/",
        "04-preferences/",
        "01-frameworks/",
        "08-knowledge/",
    ]
    .iter()
    .any(|p| path.starts_with(p))
    {
        "context"
    } else {
        "other"
    }
}

/// The parts, in the baseline's order (plan 18 §7.2).
pub const PARTS: [&str; 8] = [
    "contract", "context", "routing", "handoff", "session", "checks", "ledger", "other",
];

/// The file that stands for a part with several, when the plan has it.
const LEADS: [(&str, &str); 4] = [
    ("routing", "03-skills/skills.registry.json"),
    ("handoff", "06-context/session-log.md"),
    ("session", "03-skills/session-start/SKILL.md"),
    ("checks", "03-skills/done-gate/SKILL.md"),
];

/// A plan's files grouped into the baseline's parts, in order, leaving out empty ones.
pub fn skeleton(plan: &crate::Plan) -> Vec<SkeletonPart> {
    PARTS
        .iter()
        .filter_map(|id| {
            let files: Vec<String> = plan
                .files
                .iter()
                .map(|f| f.path.clone())
                .filter(|p| part_of(p) == *id)
                .collect();
            let lead = LEADS
                .iter()
                .find(|(p, l)| p == id && files.iter().any(|f| f == l));
            let path = match (lead, files.as_slice()) {
                (_, []) => return None,
                (Some((_, l)), _) => (*l).to_owned(),
                (None, [one]) => one.clone(),
                (None, many) => common_folder(many),
            };
            Some(SkeletonPart {
                id: (*id).to_owned(),
                path,
                files,
            })
        })
        .collect()
}

/// The folder the most files share, at the top level (`06-context/`), or `·` and a count.
fn common_folder(files: &[String]) -> String {
    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
    for f in files {
        let top = f.split_once('/').map_or(f.as_str(), |(t, _)| t);
        *counts.entry(top).or_default() += 1;
    }
    let (top, _) = counts
        .iter()
        .max_by_key(|(t, n)| (**n, std::cmp::Reverse(**t)))
        .expect("files isn't empty");
    if files.iter().any(|f| f.starts_with(&format!("{top}/"))) {
        format!("{top}/")
    } else {
        (*top).to_owned()
    }
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
