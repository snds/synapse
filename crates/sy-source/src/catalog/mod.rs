//! The starter-persona catalog (Stage L item L6.4; plan 18 §7.5, plan 18a; D252, D253, D261;
//! security review LS20).
//!
//! The catalog is data in `catalog/starter/`:
//!
//! | File | Holds | Written by |
//! |---|---|---|
//! | `sources.json` | Every public source the personas draw from: `owner/repo` and the branch to read | People |
//! | `personas/<n>-<id>.json` | One manifest per persona (`0-base.json` is the common base): its items, each with an SPDX licence, how it is offered, and the Synapse defaults that fill its gaps | People |
//! | `catalog.lock` | The pins: a `sources.lock` whose entries hold each item's commit, content hash and the licence read from its files | [`index::pin`] (`sy catalog pin`) |
//!
//! - **Offline rules** ([`Catalog::check`]): every source is public (never a local folder, never
//!   Sean's own library, D252); a bundled item carries a licence that allows commercial use and
//!   changes; a share-alike licence is an add-on only; at most one whole method is on; at most
//!   three connectors are on beyond the base; the lock agrees with the manifests.
//! - **Index time** ([`index::index`]): each source is checked out read-only through the
//!   connectors' git layer, and every item's licence is read from its own files and compared with
//!   the manifest. A mismatch, a licence a bundle can't carry, a missing item or a changed hash is
//!   reported per item. One failing source never stops the rest.
//! - **Bundles** ([`bundle::bundle`]): a persona's items, each with its provenance (source,
//!   commit, path, hash, licence). An item that isn't pinned, or whose pinned licence a bundle
//!   can't carry, is never bundled: it becomes a discovery link instead.

pub mod bundle;
pub mod fetch;
pub mod index;
pub mod licence;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sy_model::sources::{ItemKind, SourcesLock};

/// The catalog's folder, from the repository root.
pub const DIR: &str = "catalog/starter";
/// The sources file, in [`DIR`].
pub const SOURCES: &str = "sources.json";
/// The manifests' folder, in [`DIR`].
pub const PERSONAS: &str = "personas";
/// The pins, in [`DIR`].
pub const LOCK: &str = "catalog.lock";

/// GitHub owners whose repositories are never a catalog source: Sean's own library (D252).
pub const PRIVATE_OWNERS: &[&str] = &["snds"];

/// How many connectors a persona may turn on beyond the base (18a §1.5: 1–3).
pub const MAX_CONNECTORS: usize = 3;

/// The catalog's files as this build carries them ([`Catalog::builtin`]). A test checks they are
/// every file in the folder, so a new persona can't be left out.
const BUILTIN_SOURCES: &str = include_str!("../../../../catalog/starter/sources.json");
const BUILTIN_LOCK: &str = include_str!("../../../../catalog/starter/catalog.lock");
pub const BUILTIN_PERSONAS: &[(&str, &str)] = &[
    (
        "0-base.json",
        include_str!("../../../../catalog/starter/personas/0-base.json"),
    ),
    (
        "1-everyday.json",
        include_str!("../../../../catalog/starter/personas/1-everyday.json"),
    ),
    (
        "2-developer.json",
        include_str!("../../../../catalog/starter/personas/2-developer.json"),
    ),
    (
        "3-designer.json",
        include_str!("../../../../catalog/starter/personas/3-designer.json"),
    ),
    (
        "4-writer.json",
        include_str!("../../../../catalog/starter/personas/4-writer.json"),
    ),
    (
        "5-researcher.json",
        include_str!("../../../../catalog/starter/personas/5-researcher.json"),
    ),
    (
        "6-product-manager.json",
        include_str!("../../../../catalog/starter/personas/6-product-manager.json"),
    ),
    (
        "7-data.json",
        include_str!("../../../../catalog/starter/personas/7-data.json"),
    ),
    (
        "8-founder.json",
        include_str!("../../../../catalog/starter/personas/8-founder.json"),
    ),
    (
        "9-small-business.json",
        include_str!("../../../../catalog/starter/personas/9-small-business.json"),
    ),
];

/// `sources.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcesFile {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub sources: Vec<CatalogSource>,
}

/// One public source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogSource {
    pub id: String,
    /// `owner/repo` on GitHub, or an `https://` git address.
    pub location: String,
    /// The branch `sy catalog pin` reads; the default branch when none.
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub git_ref: Option<String>,
    /// The source takes over how work is done (18a §1.6).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole_method: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Which part of a workspace an item fills (the columns of 18a §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    Contract,
    Method,
    Skill,
    Filing,
    Connector,
    Check,
}

/// How a persona offers an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Offer {
    /// Turned on in the persona's workspace.
    Bundle,
    /// Offered, off until the person chooses it.
    AddOn,
    /// Shown in discovery only; never copied.
    Link,
}

/// One item a persona draws from a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonaItem {
    pub source: String,
    pub path: String,
    pub kind: ItemKind,
    pub name: String,
    pub part: Part,
    pub offer: Offer,
    /// The SPDX expression the item carries, or `NONE`.
    pub licence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A Synapse default that fills a gap (18a §4), written fresh in `templates/defaults/<id>` (L6.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefaultRef {
    pub id: String,
    pub part: Part,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A discovery link with no source to bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub name: String,
    pub url: String,
    pub why: String,
}

/// One persona's manifest. Number 0 is the common base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Persona {
    pub version: u32,
    pub id: String,
    pub number: u32,
    pub name: String,
    pub summary: String,
    pub default: bool,
    pub method: String,
    pub filing: String,
    pub gate: String,
    pub items: Vec<PersonaItem>,
    pub defaults: Vec<DefaultRef>,
    pub links: Vec<Link>,
}

/// The whole catalog, as read from its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    /// The folder it was read from.
    pub dir: PathBuf,
    pub sources: Vec<CatalogSource>,
    /// Sorted by number; the base (number 0) first.
    pub personas: Vec<Persona>,
    /// The pins. Empty when nothing is pinned yet.
    pub lock: SourcesLock,
}

/// Reads and schema-checks one JSON file.
fn read_json<T: serde::de::DeserializeOwned>(
    path: &Path,
    schema: &str,
    schemas: &sy_model::schema::Schemas,
) -> Result<T, Vec<String>> {
    let name = path.display();
    let text =
        sy_model::text::read_to_string_capped(path).map_err(|e| vec![format!("{name}: {e}")])?;
    parse_json(&name.to_string(), &text, schema, schemas)
}

/// Schema-checks and reads one JSON text; errors name it `name`.
fn parse_json<T: serde::de::DeserializeOwned>(
    name: &str,
    text: &str,
    schema: &str,
    schemas: &sy_model::schema::Schemas,
) -> Result<T, Vec<String>> {
    let v: Value =
        serde_json::from_str(text).map_err(|e| vec![format!("{name}: not JSON: {e}")])?;
    schemas.validate(schema, &v).map_err(|errs| {
        errs.into_iter()
            .map(|e| format!("{name}: {e}"))
            .collect::<Vec<_>>()
    })?;
    serde_json::from_value(v).map_err(|e| vec![format!("{name}: {e}")])
}

impl Catalog {
    /// Reads the catalog from its folder (normally `<repo>/catalog/starter`). Every file is checked
    /// against its schema; an error names the file. The rules are [`Catalog::check`]'s.
    pub fn load(dir: &Path) -> Result<Catalog, Vec<String>> {
        let schemas = sy_model::schema::Schemas::load().map_err(|e| vec![e])?;
        let mut problems = Vec::new();
        let sources: Option<SourcesFile> =
            match read_json(&dir.join(SOURCES), "starter-sources", &schemas) {
                Ok(s) => Some(s),
                Err(p) => {
                    problems.extend(p);
                    None
                }
            };
        let mut personas = Vec::new();
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join(PERSONAS))
            .map_err(|e| vec![format!("{}: {e}", dir.join(PERSONAS).display())])?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        for f in files {
            match read_json::<Persona>(&f, "starter-persona", &schemas) {
                Ok(p) => {
                    let want = format!("{}-{}.json", p.number, p.id);
                    if f.file_name().is_some_and(|n| n.to_string_lossy() != want) {
                        problems.push(format!("{}: name it {want}", f.display()));
                    }
                    personas.push(p);
                }
                Err(p) => problems.extend(p),
            }
        }
        let lock_path = dir.join(LOCK);
        let lock = if lock_path.is_file() {
            match sy_model::text::read_to_string_capped(&lock_path)
                .map_err(|e| e.to_string())
                .and_then(|t| sy_model::sources::parse(&t).map_err(|e| e.to_string()))
            {
                Ok(l) => l,
                Err(e) => {
                    problems.push(format!("{}: {e}", lock_path.display()));
                    SourcesLock::default()
                }
            }
        } else {
            SourcesLock::default()
        };
        if !problems.is_empty() {
            return Err(problems);
        }
        personas.sort_by_key(|p| p.number);
        Ok(Catalog {
            dir: dir.to_path_buf(),
            sources: sources.map(|s| s.sources).unwrap_or_default(),
            personas,
            lock,
        })
    }

    /// The catalog as this build carries it: the files of `catalog/starter/`, read in when the
    /// program was built, so the persona pick works offline and without the repository (plan 18
    /// §7.2: "the app's build indexes those sources ahead of time"). Its `dir` is [`DIR`].
    pub fn builtin() -> Result<Catalog, Vec<String>> {
        let schemas = sy_model::schema::Schemas::load().map_err(|e| vec![e])?;
        let mut problems = Vec::new();
        let sources: Option<SourcesFile> =
            match parse_json(SOURCES, BUILTIN_SOURCES, "starter-sources", &schemas) {
                Ok(s) => Some(s),
                Err(p) => {
                    problems.extend(p);
                    None
                }
            };
        let mut personas = Vec::new();
        for (file, text) in BUILTIN_PERSONAS {
            match parse_json::<Persona>(file, text, "starter-persona", &schemas) {
                Ok(p) => personas.push(p),
                Err(p) => problems.extend(p),
            }
        }
        let lock = sy_model::sources::parse(BUILTIN_LOCK).unwrap_or_else(|e| {
            problems.push(format!("{LOCK}: {e}"));
            SourcesLock::default()
        });
        if !problems.is_empty() {
            return Err(problems);
        }
        personas.sort_by_key(|p| p.number);
        Ok(Catalog {
            dir: PathBuf::from(DIR),
            sources: sources.map(|s| s.sources).unwrap_or_default(),
            personas,
            lock,
        })
    }

    pub fn source(&self, id: &str) -> Option<&CatalogSource> {
        self.sources.iter().find(|s| s.id == id)
    }

    /// The common base (number 0).
    pub fn base(&self) -> Option<&Persona> {
        self.personas.iter().find(|p| p.number == 0)
    }

    /// A persona by id or number.
    pub fn persona(&self, key: &str) -> Option<&Persona> {
        self.personas
            .iter()
            .find(|p| p.id == key || p.number.to_string() == key)
    }

    /// The personas a person can pick: every one but the base.
    pub fn starters(&self) -> impl Iterator<Item = &Persona> {
        self.personas.iter().filter(|p| p.number != 0)
    }

    /// Every item that is copied (not a link), each once, with the personas that use it.
    pub fn copied_items(&self) -> BTreeMap<(String, String), (&PersonaItem, Vec<String>)> {
        let mut out: BTreeMap<(String, String), (&PersonaItem, Vec<String>)> = BTreeMap::new();
        for p in &self.personas {
            for i in p.items.iter().filter(|i| i.offer != Offer::Link) {
                out.entry((i.source.clone(), i.path.clone()))
                    .or_insert((i, Vec::new()))
                    .1
                    .push(p.id.clone());
            }
        }
        out
    }

    /// The pin for one item, if it has one.
    pub fn pin(&self, source: &str, path: &str) -> Option<&sy_model::sources::LockEntry> {
        self.lock
            .entries
            .iter()
            .find(|e| e.item.source == source && e.item.path == path)
    }

    /// Every rule the catalog must meet without the network. Empty when it meets them all.
    pub fn check(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut ids = BTreeSet::new();
        for s in &self.sources {
            if !ids.insert(s.id.as_str()) {
                out.push(format!("source {}: another source has this id", s.id));
            }
            if let Err(e) = public_location(&s.location) {
                out.push(format!("source {}: {e}", s.id));
            }
        }
        if self.base().is_none() {
            out.push("no common base: add personas/0-base.json".to_owned());
        }
        let mut seen_ids = BTreeSet::new();
        let mut seen_numbers = BTreeSet::new();
        for p in &self.personas {
            if !seen_ids.insert(p.id.as_str()) {
                out.push(format!("persona {}: another persona has this id", p.id));
            }
            if !seen_numbers.insert(p.number) {
                out.push(format!(
                    "persona {}: another persona has number {}",
                    p.id, p.number
                ));
            }
        }
        let defaults: Vec<&str> = self
            .starters()
            .filter(|p| p.default)
            .map(|p| p.id.as_str())
            .collect();
        if defaults.len() != 1 {
            out.push(format!(
                "exactly one persona is the default (18a §3); found {}",
                if defaults.is_empty() {
                    "none".to_owned()
                } else {
                    defaults.join(", ")
                }
            ));
        }
        if self.base().is_some_and(|b| b.default) {
            out.push("the base can't be the default persona".to_owned());
        }
        // One licence per item, whichever manifests name it.
        let mut licences: BTreeMap<(&str, &str), &str> = BTreeMap::new();
        for p in &self.personas {
            out.extend(self.check_persona(p));
            for i in &p.items {
                match licences.get(&(i.source.as_str(), i.path.as_str())) {
                    Some(l) if !licence::same(l, &i.licence) => out.push(format!(
                        "{}: {}/{} says {}, another manifest says {l}",
                        p.id, i.source, i.path, i.licence
                    )),
                    _ => {
                        licences.insert((&i.source, &i.path), &i.licence);
                    }
                }
            }
        }
        out.extend(self.check_lock());
        out
    }

    fn check_persona(&self, p: &Persona) -> Vec<String> {
        let mut out = Vec::new();
        let at = |i: &PersonaItem| format!("{}: {}/{}", p.id, i.source, i.path);
        for i in &p.items {
            if self.source(&i.source).is_none() {
                out.push(format!("{}: no source {} in {SOURCES}", at(i), i.source));
            }
            if crate::tree::safe_rel(&i.path).is_none() {
                out.push(format!("{}: not a plain path inside the source", at(i)));
            }
            let class = licence::class(&i.licence);
            match i.offer {
                Offer::Bundle if class != licence::Class::Bundle => out.push(format!(
                    "{}: {} can't be on in a bundle; only MIT, Apache-2.0, BSD or CC0 can (18a §1.1)",
                    at(i),
                    i.licence
                )),
                Offer::AddOn if class == licence::Class::Never => out.push(format!(
                    "{}: {} can't be copied at all; make it a link (18a §1.3)",
                    at(i),
                    i.licence
                )),
                _ => {}
            }
        }
        let mut seen = BTreeSet::new();
        for d in &p.defaults {
            if !seen.insert(d.id.as_str()) {
                out.push(format!("{}: default {} is named twice", p.id, d.id));
            }
        }
        if p.number != 0 {
            // The base counts too: a whole method there would be on in every persona.
            let base = self.base().map(|b| b.items.as_slice()).unwrap_or_default();
            let methods: BTreeSet<&str> = base
                .iter()
                .chain(&p.items)
                .filter(|i| i.offer == Offer::Bundle)
                .filter(|i| self.source(&i.source).is_some_and(|s| s.whole_method))
                .map(|i| i.source.as_str())
                .collect();
            if methods.len() > 1 {
                out.push(format!(
                    "{}: {} whole methods are on ({}); a workspace carries one (18a §1.6)",
                    p.id,
                    methods.len(),
                    methods.into_iter().collect::<Vec<_>>().join(", ")
                ));
            }
            let connectors = p
                .items
                .iter()
                .filter(|i| i.offer == Offer::Bundle && i.part == Part::Connector)
                .count();
            if connectors > MAX_CONNECTORS {
                out.push(format!(
                    "{}: {connectors} connectors are on; a bundle keeps at most {MAX_CONNECTORS} (18a §1.5)",
                    p.id
                ));
            }
        }
        out
    }

    /// The pins agree with the manifests: each pinned source is in `sources.json` at the same
    /// place, and each pinned item is one a manifest copies, under the licence it declares.
    fn check_lock(&self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.lock.sources {
            match self.source(&s.id) {
                None => out.push(format!("{LOCK}: source {} isn't in {SOURCES}", s.id)),
                Some(c) if c.location != s.location => out.push(format!(
                    "{LOCK}: source {} is pinned at {}, but {SOURCES} says {}; pin again",
                    s.id, s.location, c.location
                )),
                _ => {}
            }
        }
        let copied = self.copied_items();
        for e in &self.lock.entries {
            let at = format!("{LOCK}: {}/{}", e.item.source, e.item.path);
            match copied.get(&(e.item.source.clone(), e.item.path.clone())) {
                None => out.push(format!("{at}: no manifest copies this item; pin again")),
                Some((i, _)) if !licence::same(&i.licence, &e.licence) => out.push(format!(
                    "{at}: pinned as {}, but the manifest says {}; pin again",
                    e.licence, i.licence
                )),
                _ => {}
            }
            if e.commit.is_none() {
                out.push(format!("{at}: pinned without a commit"));
            }
        }
        out
    }
}

/// A catalog location must be public: `owner/repo` on GitHub or an `https://` address, and never
/// one of [`PRIVATE_OWNERS`] (D252).
pub fn public_location(location: &str) -> Result<(), String> {
    let l = location.trim();
    let owner = if let Some(rest) = l.strip_prefix("https://") {
        let mut parts = rest.split('/');
        let host = parts.next().unwrap_or("");
        if host.is_empty() {
            return Err(format!("{l}: no host"));
        }
        // On GitHub, the owner is the first part of the path.
        if host.eq_ignore_ascii_case("github.com") {
            parts.next().unwrap_or("").to_owned()
        } else {
            String::new()
        }
    } else if crate::tree::is_owner_repo(l) {
        l.split('/').next().unwrap_or("").to_owned()
    } else {
        return Err(format!(
            "{l}: a catalog source is a public repository (owner/repo or https://), never a local \
             folder (D252)"
        ));
    };
    if PRIVATE_OWNERS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(&owner))
    {
        return Err(format!(
            "{l}: Sean's own library never seeds another workspace (D252)"
        ));
    }
    Ok(())
}
