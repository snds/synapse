# Switches and the order of preference

A person can turn a whole source, one of its categories, or one item on or off.
They can also say which source, or which item, is used first.
This is Stage L item L2.2 ([plan 18 §4.3](../plan/18-workspace-layers.md#43-what-the-user-can-do)).
The rules are in `sy_index::sources`; the edits are in `sy_source::switches`.

## Switches are tags, not copies

A switch is a line in `sources.lock` ([sources-lock.md](sources-lock.md)).
Turning something on or off moves no files.
Every change is a proposal a person applies, with exact undo.

## One key per item

An item has one key, and every record uses it: its switch, its place in a preference list, and its lock entry.

- **The key is the item's path in its source**, relative to the source's root.
- **The one exception is a plugin in a plugin marketplace.** Its key is the plugin's name.

Claude Code keys plugins by name (`"<plugin>@<marketplace>": true` in `enabledPlugins`).
The L0.6 migration copies those switches across by name, and the marketplace connector (L2.1) lists each plugin under its name.
So the three agree, and a migrated switch always finds its plugin.
A plugin's parts (its skills, commands, agents) keep their paths, such as `plugins/formatter/skills/style`.
A plugin in an ordinary git repository is a folder, so its key is its folder's path.

This settles the question L2.1 left open.
The schemas now say "key" where they said "path" (`source.items`, `itemRef.path`).

## Is an item on?

The first rule that matches decides:

1. **Its source is off:** off. A source holds its items, so its switch covers all of them.
2. **Its plugin is off:** off. A plugin holds its parts the same way.
3. **It has its own switch:** that.
4. **Its plugin is on:** on.
5. **Its category has a switch:** that. A category is a label, so the item's own switch beats it.
6. **It is a marketplace plugin with no switch:** off. Claude Code uses a marketplace's plugins only once each is turned on.
7. **Otherwise:** on, following its source.

Rule 6 matters after the migration.
Turning on one plugin unmutes its marketplace.
Without rule 6, every other plugin in that marketplace would come on too.

`follow` removes a category's or item's own switch, so it goes back to the rules above.

## Muted is not off

A muted source's items are still listed, each with its switch.
A person can see them and set them.
But none of them is **live**: nothing from a muted source reaches an agent (security review LS3).
An item is live when it is on and its source isn't muted.
Muting and unmuting belong to the listener (L2.3, [listener.md](listener.md)).

## The order of preference

When several items do the same job, the first one in the order is used and the rest are fallbacks.
The order is set three ways:

- **The order of sources.** Each source has a `rank`; 1 is first. Setting the order names every source once.
- **One kind's own order.** `rank_by_kind` gives a source a different place for one kind of item, such as "skills: my vault, then repo B, then repo A". A kind with no entry follows the order of sources.
- **A preference list.** For items that do the same job, such as one overlap cluster. It lives in the lock's `prefer` field. Each item is in at most one list.

The index puts every item in one order:

1. By its source's place for its kind, then by source id, then by key.
2. Then each preference list moves its items together, in the list's order, to where the first of them stood.

Because there is a single order, any group of items is ranked by picking its members out of it.
So a cluster ranks the same way whatever else is in it.

## What the index answers

`SourceIndex::build(lock, listings)` holds every listed item of every source. For each item it has:

- its source and key, kind, name, plugin and category;
- `on`, and `by`, which switch decided it (`source`, `plugin`, `item`, `category`, `not-turned-on`, `integration`);
- `muted` and `live`;
- `rank`, its source's place for its kind, `preferred`, its place in a preference list, and `order`, its place in the whole index.

It answers:

- **which items are on, from which source, in which order:** `in_order(kind)` and `live(kind)`;
- **how to rank a group, and which one an agent gets:** `rank(items)` and `first_live(items)`;
- **one source's totals:** `counts(source)`, the number of items, how many are on, and how many are live.

Anything that doesn't line up goes in `notes`.
Examples: a switch that names no listed item, or a preference that names an item no listing has.

## The command line

- `sy sources switch <workspace> <source> on|off|follow [--category <name> | --item <key>]`
- `sy sources order <workspace> <source>... [--kind <kind> [--clear]]`
- `sy sources prefer <workspace> <source>:<key> <source>:<key>... [--note <text>]`, or `--clear` with one item
- `sy sources index <workspace> [--kind <kind>] [--live] [--json]`

The first three save a proposal.
`index` lists every item in order, as `on`, `off` or `muted` (on, but its source reaches no agent).

## What later items build on

- **SY-22, a source's page** (built in L2.9): the tree is the listing; each row's switch is the index's `on`, and a row in a muted source shows as muted. `by` tells the tree whether a row follows its group or has its own switch. `counts` gives the header. A switch toggle is `switches::switch`, and its proposal goes through review.
- **SY-23, the order of preference** (built in L2.9): one list per kind, from `in_order(kind)` grouped by source. Dragging a source calls `switches::order_kind`; "same for every kind" is `switches::order`.
- **L2.7, overlap:** ranks each cluster with `rank(items)`. Members with the same `rank` and no `preferred` are ordered only by source id and key, so L2.7 may reorder those by evidence. "Keep the first" is `first_live`. A person's reorder of a cluster is `switches::prefer`.
- **L3.2, one index over every source:** stores these entries next to the workspace index and keeps them current ([one-index.md](one-index.md)).
