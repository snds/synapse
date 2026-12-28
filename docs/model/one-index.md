# One index over every source

The engine keeps one index of every item it knows: the workspace's own and every connected source's.
Each item knows its source, its switch state and its rank.
This is Stage L item L3.2 ([plan 18 §5.1](../plan/18-workspace-layers.md#51-the-live-parser)).
The code is `sy_index::items`.

## What one row holds

One row per item, keyed by its source and its key in that source ([switches.md](switches.md#one-key-per-item)):

- its source, the source's kind, and the key (for a workspace item, its path in the workspace);
- its kind, name, description, version and content hash (`sha256:`, as `sources.lock` pins it);
- its plugin and category, where the source has them;
- its **state**: `on`, `muted` or `off`, and **by**, the rule that decided it (`source`, `plugin`, `item`, `category`, `not-turned-on` or `integration`);
- `live`, true only when the state is `on`;
- its **rank** (its source's place for its kind), its place in a preference list, and its **order** in the whole index.

The switch and order rules are the ones in [switches.md](switches.md).
This index stores their answer; it doesn't have rules of its own.

## Muted is visible, never live

A muted source's items are in the index with the state `muted`.
A person can see them, set their switches and rank them.
None of them is live, so nothing from a muted source reaches an agent (security review LS3).
`ItemQuery::live()` asks for exactly the items that do.

## Where it lives

In the same SQLite file as the workspace's files index, in the app's data folder, never in the workspace.
It survives a restart.
Its tables have their own version, so a change to their shape rebuilds only them.
When the workspace's dialect changes, the files are read again, and every other source's items stay.

## How it stays current

| What changed | What updates the index |
|---|---|
| A file in the workspace | The live parser, after each watcher batch: `Index::sync_items`. Only the items the batch touched are hashed again. |
| `sources.lock` | The same batch: the switches are read again. A lock that doesn't read keeps the last good switches, with a note. |
| A source read in place (a local folder, a local skills.sh lock or `apm.yml`) | Its own watcher in the tray service: each change re-lists that source (`sy_service::source_watch`). |
| A source read through a checkout or the network | A new listing: the listener on its schedule (L2.3), or `sy sources items`. |
| A source that fails to list | Nothing is lost: its last listing stays, with the error. |
| A source disconnected | Its items leave the index. |

The workspace is a source like any other.
The lock's `workspace` source at `.` holds its items.
A lock with no workspace source still gets them, under the id `workspace`, first in order, with a note.

The workspace connector (`sy_source::workspace`) and the index use the same rules to turn files into items.
So `sy sources list` and the index never disagree about what the workspace holds.

A file that `.gitignore` hides isn't seen by the watcher.
If such a file sits inside a skill's folder, the skill's hash catches up on the next batch that touches the skill.

## When the dialect changes

The live parser reports a `DialectShift` when files appear or go and the workspace now fits another dialect (L3.1).
It now acts on it:

- It reopens the index under the new dialect: the files cache is rebuilt and every file read again.
- It does this at most once every 10 minutes (`FOLLOW_GAP`), so a workspace on the edge between two shapes can't make it rebuild over and over.
- A shift inside the gap is reported, not followed, and is checked again on the next batch that adds or removes files.
- An index opened with a plain layout map has chosen its shape, so it is never re-checked. Today the tray service opens its index that way.
- `Parser::holding_dialect()` turns following off.

## What it answers

| Ask | Call |
|---|---|
| Items in order, narrowed by kind, source, state, live, or words | `Index::items(&ItemQuery)` |
| One item | `Index::item(source, key)` |
| The workspace item a file belongs to (the file, or its skill folder) | `Index::item_for_file(path)` |
| A group in order, and the one an agent gets | `Index::rank_items(refs)`, `Index::first_live_item(refs)` |
| Each source's totals, last listing, error and notes | `Index::item_sources()` |
| How many items of each kind, on, muted and off | `Index::item_kinds(source)` |
| What didn't line up | `Index::item_notes()` |

The writes are `set_lock`, `put_listing`, `listing_failed` and `sync_items`.
Each returns what changed, item by item: `added`, `removed`, `changed`.
A change in order alone isn't counted, since one new item moves every item after it.

`sy_source::indexed::refresh` lists sources through their connectors into the index, and `local_folders` names the ones to watch.

## The command line

`sy sources items <workspace> [--kind <kind>] [--source <id>] [--state on|muted|off] [--live] [--db <file> [--stored]] [--json]`

It lists every item by kind, then each source's totals.
Without `--db` it works in memory, so it never touches the tray service's index file.

## For the screens and later items

- **Built (L3.10):** the service's `workspace_structure` and `workspace_items` give SY-30 these, with each row's summary state ([workspace-place.md](../stage-l/workspace-place.md)).
- **SY-30, structure by kind:** `item_kinds(source)` gives the groups and their counts; `items(ItemQuery { kind, source, .. })` gives each group's rows, each with its `state` for the switch. `item_sources()` gives the filter by source. The TypeScript types are `IndexItem`, `IndexSource`, `KindCount` and `ItemState`.
- **L3.3, summaries:** a parser `Update` carries `items`, the items a batch changed; regenerate those.
- **L3.4, directions:** a step names an item; `item_for_file` and `item` find it, and its `hash` is the step's hash.
- **L3.6, organising checks:** read the items with `items`, and the files with `Index::files`.
- **L4.1, the catalog:** harness items are rows of their kinds. A workspace's `harnesses/<id>.json` and a source's `harnesses/*.json` are items of kind `harness`, named by their file, with their title and version ([harness-catalog.md](harness-catalog.md)).
- **L5.5, claims on context items:** an item's key is `source` plus `path`. Built: `Index::claim_item` finds a workspace item by key, file or name ([claims.md](claims.md)).
