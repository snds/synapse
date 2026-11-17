//! Switches and the order of preference (Stage L item L2.2; plan 18 §4.3): turning a source, a
//! category or an item on or off, and setting which source or item is used first.
//!
//! - **Switches are tags, not copies.** Each edit here changes `sources.lock` only; no file moves.
//!   The rules that turn switches into on or off are in [`sy_index::sources`].
//! - **One key per item.** An item's switch, its preference entry and its lock entry all use its
//!   [`Item::path`]: its path in the source, or a marketplace plugin's name, as Claude Code's
//!   `enabledPlugins` and the L0.6 migration key it.
//! - **Every edit is a proposal.** Each function returns an [`Edit`]: the new lock, checked by the
//!   lock's own reader, with a title and a reason. Pass it to `sy_write::sources::propose`.
//! - **The order** is set three ways: the whole order of sources, a different order for one kind
//!   of item, and a preference list for items that do the same job (an overlap cluster).

use std::collections::BTreeSet;

use sy_index::sources::{Listed, SourceIndex};
use sy_model::sources::{ItemKind, ItemRef, Preference, SourcesLock};

use crate::{Item, Listing};

/// A change to `sources.lock`, ready to propose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub lock: SourcesLock,
    pub title: String,
    pub why: String,
}

/// What a switch is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'a> {
    /// The whole source.
    Source,
    /// One of the source's categories.
    Category(&'a str),
    /// One item, by its key.
    Item(&'a str),
}

/// A switch setting: on, off, or (for a category or item) back to following what holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    On,
    Off,
    Follow,
}

impl Set {
    pub fn parse(s: &str) -> Option<Set> {
        match s {
            "on" => Some(Set::On),
            "off" => Some(Set::Off),
            "follow" => Some(Set::Follow),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Set::On => "on",
            Set::Off => "off",
            Set::Follow => "back to the default",
        }
    }
}

/// The lock checked by its own reader, so no edit proposes a lock that wouldn't read.
pub(crate) fn checked(lock: SourcesLock, title: String, why: &str) -> Result<Edit, String> {
    let lock = lock.sorted();
    sy_model::sources::parse(&lock.to_text()).map_err(|e| e.to_string())?;
    Ok(Edit {
        lock,
        title,
        why: why.to_owned(),
    })
}

fn key_ok(key: &str) -> Result<(), String> {
    if key.is_empty() || key.starts_with(['/', '~']) {
        return Err(format!(
            "{key:?} isn't an item key: use its path in the source, or a marketplace plugin's name"
        ));
    }
    Ok(())
}

/// Sets one switch on one source.
pub fn switch(lock: &SourcesLock, source: &str, target: Target, set: Set) -> Result<Edit, String> {
    let mut out = lock.clone();
    let s = out
        .sources
        .iter_mut()
        .find(|s| s.id == source)
        .ok_or_else(|| format!("no source {source} in sources.lock"))?;
    let what = match target {
        Target::Source => {
            s.enabled = match set {
                Set::On => true,
                Set::Off => false,
                Set::Follow => return Err("a whole source is on or off".to_owned()),
            };
            format!("Switch {source} {}", set.word())
        }
        Target::Category(c) => {
            if c.is_empty() {
                return Err("a category needs a name".to_owned());
            }
            let m = s.categories.get_or_insert_with(Default::default);
            match set {
                Set::On => m.insert(c.to_owned(), true),
                Set::Off => m.insert(c.to_owned(), false),
                Set::Follow => m.remove(c),
            };
            if m.is_empty() {
                s.categories = None;
            }
            format!("Switch category {c} in {source} {}", set.word())
        }
        Target::Item(k) => {
            key_ok(k)?;
            let m = s.items.get_or_insert_with(Default::default);
            match set {
                Set::On => m.insert(k.to_owned(), true),
                Set::Off => m.insert(k.to_owned(), false),
                Set::Follow => m.remove(k),
            };
            if m.is_empty() {
                s.items = None;
            }
            format!("Switch {k} in {source} {}", set.word())
        }
    };
    let why = if s.muted && set == Set::On {
        "A switch is a tag: no file moves. This source is muted, so nothing in it reaches an agent \
         until it is unmuted."
    } else {
        "A switch is a tag: no file moves."
    };
    checked(out, what, why)
}

/// Every source id exactly once, or an error naming what is missing or extra.
fn whole_order<'a>(lock: &SourcesLock, ids: &[&'a str]) -> Result<Vec<&'a str>, String> {
    let have: BTreeSet<&str> = lock.sources.iter().map(|s| s.id.as_str()).collect();
    let mut seen = BTreeSet::new();
    for id in ids {
        if !have.contains(id) {
            return Err(format!("no source {id} in sources.lock"));
        }
        if !seen.insert(*id) {
            return Err(format!("{id} is named twice"));
        }
    }
    let missing: Vec<&str> = have.difference(&seen).copied().collect();
    if !missing.is_empty() {
        return Err(format!(
            "an order names every source; missing: {}",
            missing.join(", ")
        ));
    }
    Ok(ids.to_vec())
}

/// Sets the order of sources: `ids` names every source, first preferred. Ranks become 1, 2, 3…
/// A kind's own order is kept.
pub fn order(lock: &SourcesLock, ids: &[&str]) -> Result<Edit, String> {
    let ids = whole_order(lock, ids)?;
    let mut out = lock.clone();
    for s in &mut out.sources {
        let at = ids.iter().position(|i| *i == s.id).expect("named") + 1;
        s.rank = u32::try_from(at).map_err(|e| e.to_string())?;
    }
    checked(
        out,
        "Set the order of sources".to_owned(),
        &format!("Used first to last: {}.", ids.join(", ")),
    )
}

/// Sets the order of sources for one kind of item: `ids` names every source, first preferred.
/// A source whose place for the kind equals its general rank keeps no separate entry.
pub fn order_kind(lock: &SourcesLock, kind: ItemKind, ids: &[&str]) -> Result<Edit, String> {
    let ids = whole_order(lock, ids)?;
    let mut out = lock.clone();
    for s in &mut out.sources {
        let at = u32::try_from(ids.iter().position(|i| *i == s.id).expect("named") + 1)
            .map_err(|e| e.to_string())?;
        let m = s.rank_by_kind.get_or_insert_with(Default::default);
        if at == s.rank {
            m.remove(kind.as_str());
        } else {
            m.insert(kind.as_str().to_owned(), at);
        }
        if m.is_empty() {
            s.rank_by_kind = None;
        }
    }
    checked(
        out,
        format!("Set the order for {} items", kind.as_str()),
        &format!("Used first to last: {}.", ids.join(", ")),
    )
}

/// Removes one kind's own order, so its items follow the order of sources again.
pub fn clear_order_kind(lock: &SourcesLock, kind: ItemKind) -> Result<Edit, String> {
    let mut out = lock.clone();
    for s in &mut out.sources {
        if let Some(m) = &mut s.rank_by_kind {
            m.remove(kind.as_str());
            if m.is_empty() {
                s.rank_by_kind = None;
            }
        }
    }
    checked(
        out,
        format!("Clear the order for {} items", kind.as_str()),
        "These items follow the order of sources again.",
    )
}

fn same(a: &ItemRef, b: &ItemRef) -> bool {
    a.source == b.source && a.path == b.path
}

/// Sets a preference: these items do the same job, and are used in this order. Each item leaves
/// any other preference it was in; a list left with one item goes.
pub fn prefer(lock: &SourcesLock, items: &[ItemRef], note: Option<&str>) -> Result<Edit, String> {
    if items.len() < 2 {
        return Err("a preference orders two or more items".to_owned());
    }
    for (i, r) in items.iter().enumerate() {
        if lock.source(&r.source).is_none() {
            return Err(format!("no source {} in sources.lock", r.source));
        }
        key_ok(&r.path)?;
        if items[..i].iter().any(|o| same(o, r)) {
            return Err(format!("{}/{} is named twice", r.source, r.path));
        }
    }
    let mut out = lock.clone();
    for p in &mut out.prefer {
        p.items.retain(|r| !items.iter().any(|n| same(n, r)));
    }
    out.prefer.retain(|p| p.items.len() >= 2);
    out.prefer.push(Preference {
        items: items
            .iter()
            .map(|r| ItemRef {
                source: r.source.clone(),
                path: r.path.clone(),
                kind: r.kind,
                name: r.name.clone(),
            })
            .collect(),
        note: note.map(str::to_owned),
    });
    let names: Vec<String> = items
        .iter()
        .map(|r| format!("{}/{}", r.source, r.path))
        .collect();
    checked(
        out,
        format!("Prefer {} first", names[0]),
        &format!(
            "These do the same job. The first is used, the rest are fallbacks: {}.",
            names.join(", ")
        ),
    )
}

/// Removes the preference that holds this item, so its items follow the order of sources again.
pub fn unprefer(lock: &SourcesLock, item: &ItemRef) -> Result<Edit, String> {
    let mut out = lock.clone();
    let before = out.prefer.len();
    out.prefer
        .retain(|p| !p.items.iter().any(|r| same(r, item)));
    if out.prefer.len() == before {
        return Err(format!(
            "{}/{} is in no order of preference",
            item.source, item.path
        ));
    }
    checked(
        out,
        format!("Clear the preference for {}/{}", item.source, item.path),
        "These items follow the order of sources again.",
    )
}

/// What the index needs from a listed item.
pub fn listed(item: &Item) -> Listed {
    Listed {
        path: item.path.clone(),
        kind: item.kind,
        name: item.name.clone(),
        plugin: item.plugin.clone(),
        category: item.category.clone(),
    }
}

/// The index of sources over these listings: which items are on, from which source, in which
/// order (see [`sy_index::sources`]).
pub fn index<'a>(
    lock: &SourcesLock,
    listings: impl IntoIterator<Item = &'a Listing>,
) -> SourceIndex {
    SourceIndex::build(
        lock,
        listings
            .into_iter()
            .map(|l| (l.source.clone(), l.items.iter().map(listed).collect())),
    )
}
