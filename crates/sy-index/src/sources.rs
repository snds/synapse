//! The index of sources (Stage L item L2.2; plan 18 §4.3): every item every connected source
//! holds, with its switch and its place in the order of preference. It answers "which items are
//! on, from which source, in which order". Overlap (L2.7) ranks its clusters with it, and one index
//! over every source (L3.2) is built on it.
//!
//! **Switches are tags, not copies.** They live in `sources.lock` and move no files. An item is
//! on or off by these rules, first match wins:
//!
//! 0. Its lock entry has a lifecycle state (parked, archived or deleted): off. A step back from
//!    active beats every switch, so Remove can't be undone by turning a category on.
//!    An integration holds its source and the item isn't one of its parts that's on: off
//!    ([`sy_model::sources::integration`]). An update can't bring in something nobody picked.
//! 1. Its source is switched off: off. A source holds its items, so its switch gates them all.
//! 2. It ships in a plugin that is off: off. A plugin holds its parts the same way.
//! 3. It has its own switch: that.
//! 4. It ships in a plugin that is on: on.
//! 5. Its category has a switch: that. A category is a tag, so an item's own switch beats it.
//! 6. It is a plugin in a plugin marketplace: off. Claude Code uses a marketplace's plugins only
//!    once each is turned on, and the migration (L0.6) carries over exactly those switches.
//! 7. Otherwise it follows its source: on.
//!
//! **Muted is not off.** A muted source's items are listed with their switches, so a person can
//! see and set them, but none is live: nothing from a muted source reaches an agent (security
//! review LS3). [`Entry::live`] is on and not muted.
//!
//! **The order.** Items are ordered by their source's place for their kind
//! ([`Source::rank_for`]), then by source id and path. A preference list in the lock
//! ([`sy_model::sources::Preference`]) then moves its items together, in its order, to where the
//! first of them stood. Because there is one order for everything, any group of items (an overlap
//! cluster, say) is ranked by filtering it ([`SourceIndex::rank`]), and the answer never depends on
//! which other items are in the group.
//!
//! The index is built in memory from connector listings; it never reads the network or the disk.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use sy_model::sources::{ItemKind, ItemRef, Source, SourceKind, SourcesLock, State, integration};

/// One item as a connector listed it: what the switch and order rules need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The item's key in its source: its path, or a marketplace plugin's name.
    pub path: String,
    pub kind: ItemKind,
    pub name: String,
    /// The plugin it ships in, by name.
    pub plugin: Option<String>,
    /// The source's own category for it.
    pub category: Option<String>,
}

/// Which switch decided an item's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum By {
    /// The whole source's switch (rules 1 and 7).
    Source,
    /// The plugin it ships in (rules 2 and 4).
    Plugin,
    /// Its own switch (rule 3).
    Item,
    /// Its category's switch (rule 5).
    Category,
    /// A marketplace plugin nobody turned on (rule 6).
    NotTurnedOn,
    /// The integration that holds its source doesn't have it on (rule 0).
    Integration,
    /// Its lock entry is parked (rule 0).
    Parked,
    /// Its lock entry is archived (rule 0).
    Archived,
    /// Its lock entry is a tombstone (rule 0).
    Deleted,
    /// The person quarantined it (rule 0).
    Quarantined,
    /// The person removed it from its integration (rule 0).
    Removed,
}

impl By {
    /// What a held item turns into.
    fn of_held(held: integration::Held) -> By {
        match held {
            integration::Held::Quarantined => By::Quarantined,
            integration::Held::Removed => By::Removed,
        }
    }

    /// What a lifecycle state turns an item into.
    fn of_state(state: State) -> By {
        match state {
            State::Parked => By::Parked,
            State::Archived => By::Archived,
            State::Deleted => By::Deleted,
        }
    }
}

/// One item in the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// The source's id in `sources.lock`.
    pub source: String,
    pub source_kind: SourceKind,
    /// The item's key in its source.
    pub path: String,
    pub kind: ItemKind,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Its switch, after following its plugin, category and source.
    pub on: bool,
    /// Which switch decided it.
    pub by: By,
    /// Its source is muted: it is listed, but reaches no agent.
    pub muted: bool,
    /// On and not muted: it reaches an agent.
    pub live: bool,
    /// Its source's place in the order for this kind of item; 1 is first.
    pub rank: u32,
    /// Its place in a preference list, 1 first, when one names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred: Option<u32>,
    /// Its place in the whole index's order, 1 first.
    pub order: u32,
}

impl Entry {
    /// The item as a reference, the way `sources.lock` names it.
    pub fn item_ref(&self) -> ItemRef {
        ItemRef {
            source: self.source.clone(),
            path: self.path.clone(),
            kind: Some(self.kind),
            name: Some(self.name.clone()),
        }
    }
}

/// How many items one source holds, has on, and has live (the SY-20 row and SY-22 header).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub items: usize,
    pub on: usize,
    pub live: usize,
}

/// Every listed item of every connected source, switched and in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SourceIndex {
    /// In order: the first is preferred.
    entries: Vec<Entry>,
    /// What didn't line up: a listing for a source the lock doesn't have, a switch or a
    /// preference that names no listed item. Nothing is dropped silently.
    pub notes: Vec<String>,
}

/// The switch rules, for one item of one source.
fn decide(
    source: &Source,
    item: &Listed,
    plugin_key: Option<&str>,
    plugin_on: Option<bool>,
) -> (bool, By) {
    if !source.enabled {
        return (false, By::Source);
    }
    if plugin_on == Some(false) {
        return (false, By::Plugin);
    }
    if let Some(on) = source.items.as_ref().and_then(|m| m.get(&item.path)) {
        return (*on, By::Item);
    }
    if plugin_on == Some(true) && plugin_key != Some(item.path.as_str()) {
        return (true, By::Plugin);
    }
    if let Some(on) = item
        .category
        .as_ref()
        .and_then(|c| source.categories.as_ref()?.get(c))
    {
        return (*on, By::Category);
    }
    if source.kind == SourceKind::PluginMarketplace && item.kind == ItemKind::Plugin {
        return (false, By::NotTurnedOn);
    }
    (true, By::Source)
}

impl SourceIndex {
    /// Builds the index from each source's listing: `(source id, items)`. A listing for a source
    /// the lock doesn't have is left out with a note; a source with no listing has no items here.
    pub fn build(
        lock: &SourcesLock,
        listings: impl IntoIterator<Item = (String, Vec<Listed>)>,
    ) -> SourceIndex {
        let mut notes = Vec::new();
        let mut entries = Vec::new();
        let mut listed: BTreeSet<(String, String)> = BTreeSet::new();
        for (id, items) in listings {
            let Some(source) = lock.source(&id) else {
                notes.push(format!(
                    "left out: a listing for {id}, which sources.lock doesn't have"
                ));
                continue;
            };
            // A plugin's parts name it; its own key is its path in the listing (a marketplace's
            // plugin path is its name, a repository's is its folder).
            let mut plugin_keys: HashMap<&str, &Listed> = HashMap::new();
            for i in items.iter().filter(|i| i.kind == ItemKind::Plugin) {
                plugin_keys.entry(i.name.as_str()).or_insert(i);
            }
            let plugin_state = |name: &str| -> Option<(String, bool)> {
                let p = plugin_keys.get(name)?;
                Some((p.path.clone(), decide(source, p, None, None).0))
            };
            for item in &items {
                listed.insert((id.clone(), item.path.clone()));
                let ship = item
                    .plugin
                    .as_deref()
                    .filter(|p| item.kind != ItemKind::Plugin || *p != item.name)
                    .and_then(plugin_state);
                let stepped_back = lock
                    .entries
                    .iter()
                    .find(|e| e.item.source == id && e.item.path == item.path)
                    .and_then(|e| {
                        let held = e.held.map(By::of_held);
                        held.or(e.state.map(By::of_state))
                    });
                let (on, by) = match stepped_back {
                    Some(by) => (false, by),
                    None if integration::item_on(lock, &id, &item.path) == Some(false) => {
                        (false, By::Integration)
                    }
                    None => decide(
                        source,
                        item,
                        ship.as_ref().map(|(k, _)| k.as_str()),
                        ship.as_ref().map(|(_, on)| *on),
                    ),
                };
                entries.push(Entry {
                    source: source.id.clone(),
                    source_kind: source.kind,
                    path: item.path.clone(),
                    kind: item.kind,
                    name: item.name.clone(),
                    plugin: item.plugin.clone(),
                    category: item.category.clone(),
                    on,
                    by,
                    muted: source.muted,
                    live: on && !source.muted,
                    rank: source.rank_for(item.kind),
                    preferred: None,
                    order: 0,
                });
            }
            let listed_here: BTreeSet<&str> = items.iter().map(|i| i.path.as_str()).collect();
            for key in source.items.iter().flat_map(|m| m.keys()) {
                if !listed_here.contains(key.as_str()) {
                    notes.push(format!("{id}: the switch for {key} matches no listed item"));
                }
            }
            let cats: BTreeSet<&str> = items.iter().filter_map(|i| i.category.as_deref()).collect();
            for c in source.categories.iter().flat_map(|m| m.keys()) {
                if !cats.contains(c.as_str()) {
                    notes.push(format!("{id}: the switch for category {c} matches no item"));
                }
            }
        }

        // The order by source, then each preference list moved, as a block, to where its first
        // listed member stood.
        entries.sort_by(|a, b| {
            (a.rank, &a.source, a.kind, &a.path).cmp(&(b.rank, &b.source, b.kind, &b.path))
        });
        let mut list_of: BTreeMap<(String, String), (usize, u32)> = BTreeMap::new();
        for (n, p) in lock.prefer.iter().enumerate() {
            let mut place = 0;
            for r in &p.items {
                let k = (r.source.clone(), r.path.clone());
                if listed.contains(&k) {
                    place += 1;
                    list_of.insert(k, (n, place));
                } else if lock.source(&r.source).is_some() {
                    notes.push(format!(
                        "a preference names {}/{}, which no listing has",
                        r.source, r.path
                    ));
                }
            }
        }
        let key = |e: &Entry| (e.source.clone(), e.path.clone());
        let mut members: BTreeMap<usize, Vec<Entry>> = BTreeMap::new();
        let mut rest = Vec::with_capacity(entries.len());
        let mut first_of: Vec<(usize, usize)> = Vec::new();
        for mut e in entries {
            match list_of.get(&key(&e)) {
                Some(&(n, place)) => {
                    e.preferred = Some(place);
                    let m = members.entry(n).or_default();
                    if m.is_empty() {
                        first_of.push((rest.len(), n));
                        rest.push(None);
                    }
                    m.push(e);
                }
                None => rest.push(Some(e)),
            }
        }
        let mut blocks: HashMap<usize, usize> = first_of.into_iter().collect();
        let mut out = Vec::new();
        for (slot, e) in rest.into_iter().enumerate() {
            match e {
                Some(e) => out.push(e),
                None => {
                    let n = blocks.remove(&slot).expect("a block starts here");
                    let mut m = members.remove(&n).unwrap_or_default();
                    m.sort_by_key(|e| e.preferred);
                    out.extend(m);
                }
            }
        }
        for (i, e) in out.iter_mut().enumerate() {
            e.order = u32::try_from(i + 1).unwrap_or(u32::MAX);
        }
        SourceIndex {
            entries: out,
            notes,
        }
    }

    /// Every item, in order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// One item by its source and key.
    pub fn get(&self, source: &str, path: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| e.source == source && e.path == path)
    }

    /// Every item of one kind, on or off, in order (SY-23's list for one kind).
    pub fn in_order(&self, kind: ItemKind) -> Vec<&Entry> {
        self.entries.iter().filter(|e| e.kind == kind).collect()
    }

    /// The items that reach an agent, in order; of one kind, or of every kind.
    pub fn live(&self, kind: Option<ItemKind>) -> Vec<&Entry> {
        self.entries
            .iter()
            .filter(|e| e.live && kind.is_none_or(|k| e.kind == k))
            .collect()
    }

    /// A group of items, such as an overlap cluster, in order: the first is the one to use. Items
    /// the index doesn't have are left out.
    pub fn rank(&self, items: &[ItemRef]) -> Vec<&Entry> {
        let want: BTreeSet<(&str, &str)> = items
            .iter()
            .map(|r| (r.source.as_str(), r.path.as_str()))
            .collect();
        self.entries
            .iter()
            .filter(|e| want.contains(&(e.source.as_str(), e.path.as_str())))
            .collect()
    }

    /// The first live item of a group: the one an agent gets. None when none is live.
    pub fn first_live(&self, items: &[ItemRef]) -> Option<&Entry> {
        self.rank(items).into_iter().find(|e| e.live)
    }

    /// How many items one source holds, has on and has live.
    pub fn counts(&self, source: &str) -> Counts {
        let mut c = Counts::default();
        for e in self.entries.iter().filter(|e| e.source == source) {
            c.items += 1;
            c.on += usize::from(e.on);
            c.live += usize::from(e.live);
        }
        c
    }
}

#[cfg(test)]
mod tests;
