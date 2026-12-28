//! A persona's bundle: what its workspace would hold, read offline from the manifests and the pins.
//! It is what the starter-persona cards show (SY-85) and what the preview and the write (L6.5,
//! L6.6) start from.
//!
//! - **Only pinned, licensed items are bundled** (security review LS20; X18). An item is bundled
//!   only when `catalog.lock` pins it with a commit and a hash, and the pinned licence is one its
//!   offer may carry. Anything else becomes a discovery link, with the reason.
//! - **Every bundled item carries its provenance**: source, location, commit, path, hash and
//!   licence. [`Provenance::lock_entry`] turns it into the workspace's own `sources.lock` entry,
//!   and the `seed.provenance` check (L6.8) reads it back.
//! - **Every default is stamped** `starter-default`, the one other origin `seed.provenance`
//!   allows (18a §5).

use serde::Serialize;
use sy_model::sources::{ItemKind, ItemRef, LockEntry, Mode};

use super::licence::{self, Class};
use super::{Catalog, DefaultRef, Offer, Part, Persona, PersonaItem};

/// Where a bundled item came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Provenance {
    /// Always `catalog`: the item comes from a public source in the catalog.
    pub origin: &'static str,
    pub source: String,
    pub location: String,
    pub commit: String,
    pub path: String,
    pub hash: String,
    pub licence: String,
}

impl Provenance {
    /// The workspace's `sources.lock` entry for this item once it is placed at `placed` (a copy)
    /// or read in place (`None`, a link). `adopted` is `YYYY-MM-DD`.
    pub fn lock_entry(
        &self,
        kind: ItemKind,
        name: &str,
        adopted: &str,
        placed: Option<&str>,
    ) -> LockEntry {
        LockEntry {
            item: ItemRef {
                source: self.source.clone(),
                path: self.path.clone(),
                kind: Some(kind),
                name: Some(name.to_owned()),
            },
            kind,
            commit: Some(self.commit.clone()),
            version: None,
            hash: self.hash.clone(),
            licence: self.licence.clone(),
            adopted: adopted.to_owned(),
            mode: if placed.is_some() {
                Mode::Copy
            } else {
                Mode::Link
            },
            path: placed.map(str::to_owned),
            combined_from: None,
            change: None,
            state: None,
            since: None,
            archived_to: None,
            detached: None,
            held: None,
            copy_hash: None,
        }
    }
}

/// One item a persona's workspace would hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BundleItem {
    pub name: String,
    pub kind: ItemKind,
    pub part: Part,
    /// True for a bundle item, false for an add-on (offered, off until chosen).
    pub on: bool,
    /// From the base rather than the persona's own manifest.
    pub base: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub provenance: Provenance,
}

/// A Synapse default in the bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BundleDefault {
    pub id: String,
    pub part: Part,
    /// Always `starter-default`.
    pub origin: &'static str,
    pub base: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A discovery link: never copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BundleLink {
    pub name: String,
    pub url: String,
    pub why: String,
}

/// The counts a persona card shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Counts {
    /// Skills and methods that are on, base included.
    pub skills: usize,
    /// Connectors that are on, base included.
    pub connectors: usize,
    /// Items offered but off.
    pub add_ons: usize,
    /// Synapse defaults.
    pub defaults: usize,
    pub links: usize,
}

/// What one persona's workspace would hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bundle {
    pub id: String,
    pub number: u32,
    pub name: String,
    pub summary: String,
    pub default: bool,
    pub method: String,
    pub filing: String,
    pub gate: String,
    pub counts: Counts,
    pub items: Vec<BundleItem>,
    pub defaults: Vec<BundleDefault>,
    pub links: Vec<BundleLink>,
}

/// A browsable address for an item, for a discovery link.
fn web_url(location: &str, git_ref: Option<&str>, path: &str) -> String {
    let base = if location.starts_with("https://") {
        location.trim_end_matches(".git").to_owned()
    } else {
        format!("https://github.com/{location}")
    };
    if path == "." {
        base
    } else {
        format!("{base}/tree/{}/{path}", git_ref.unwrap_or("HEAD"))
    }
}

/// The bundle of one persona (by id or number), base included.
pub fn bundle(catalog: &Catalog, key: &str) -> Result<Bundle, String> {
    let p = catalog
        .persona(key)
        .ok_or_else(|| format!("no starter kit {key}"))?;
    let base = catalog.base().filter(|b| b.number != p.number);
    let mut out = Bundle {
        id: p.id.clone(),
        number: p.number,
        name: p.name.clone(),
        summary: p.summary.clone(),
        default: p.default,
        method: p.method.clone(),
        filing: p.filing.clone(),
        gate: p.gate.clone(),
        counts: Counts::default(),
        items: Vec::new(),
        defaults: Vec::new(),
        links: Vec::new(),
    };
    let parts: Vec<(&Persona, bool)> = base
        .map(|b| (b, true))
        .into_iter()
        .chain(std::iter::once((p, false)))
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    for (m, from_base) in &parts {
        for i in &m.items {
            if !seen.insert((i.source.clone(), i.path.clone())) {
                continue;
            }
            place(catalog, i, *from_base, &mut out);
        }
        for d in &m.defaults {
            if out.defaults.iter().any(|x| x.id == d.id) {
                continue;
            }
            out.defaults.push(default_of(d, *from_base));
        }
        for l in &m.links {
            out.links.push(BundleLink {
                name: l.name.clone(),
                url: l.url.clone(),
                why: l.why.clone(),
            });
        }
    }
    out.counts = Counts {
        skills: out
            .items
            .iter()
            .filter(|i| i.on && matches!(i.part, Part::Skill | Part::Method))
            .count(),
        connectors: out
            .items
            .iter()
            .filter(|i| i.on && i.part == Part::Connector)
            .count(),
        add_ons: out.items.iter().filter(|i| !i.on).count(),
        defaults: out.defaults.len(),
        links: out.links.len(),
    };
    Ok(out)
}

/// Every persona's bundle but the base's, in order.
pub fn bundles(catalog: &Catalog) -> Vec<Bundle> {
    catalog
        .starters()
        .filter_map(|p| bundle(catalog, &p.id).ok())
        .collect()
}

fn default_of(d: &DefaultRef, base: bool) -> BundleDefault {
    BundleDefault {
        id: d.id.clone(),
        part: d.part,
        origin: sy_model::seed::ORIGIN_DEFAULT,
        base,
        note: d.note.clone(),
    }
}

/// Bundles one item, or turns it into a link with the reason.
fn place(catalog: &Catalog, i: &PersonaItem, base: bool, out: &mut Bundle) {
    let source = catalog.source(&i.source);
    let url = source.map_or_else(String::new, |s| {
        web_url(&s.location, s.git_ref.as_deref(), &i.path)
    });
    let link = |why: String| BundleLink {
        name: i.name.clone(),
        url: url.clone(),
        why,
    };
    if i.offer == Offer::Link {
        let why = i
            .note
            .clone()
            .unwrap_or_else(|| format!("Shown as a link only; its licence is {}.", i.licence));
        out.links.push(link(why));
        return;
    }
    let Some(source) = source else {
        out.links
            .push(link("Its source isn't in the catalog.".to_owned()));
        return;
    };
    let Some(pin) = catalog.pin(&i.source, &i.path) else {
        out.links.push(link(
            "Not pinned yet, so not bundled; run `sy catalog pin`.".to_owned(),
        ));
        return;
    };
    let Some(commit) = pin.commit.clone() else {
        out.links.push(link("Pinned without a commit.".to_owned()));
        return;
    };
    let class = licence::class(&pin.licence);
    let allowed = match i.offer {
        Offer::Bundle => class == Class::Bundle,
        Offer::AddOn => class != Class::Never,
        Offer::Link => false,
    };
    if !allowed || !licence::same(&pin.licence, &i.licence) {
        out.links.push(link(format!(
            "Its licence is {}, which this bundle can't carry.",
            pin.licence
        )));
        return;
    }
    out.items.push(BundleItem {
        name: i.name.clone(),
        kind: i.kind,
        part: i.part,
        on: i.offer == Offer::Bundle,
        base,
        note: i.note.clone(),
        provenance: Provenance {
            origin: sy_model::seed::ORIGIN_CATALOG,
            source: i.source.clone(),
            location: source.location.clone(),
            commit,
            path: i.path.clone(),
            hash: pin.hash.clone(),
            licence: pin.licence.clone(),
        },
    });
}
