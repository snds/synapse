# sources.lock

`sources.lock` is the workspace's list of where its skills, rules and tools come from.
It also pins every item the person adopted from those places.
This is Stage L item L0.6 ([plan 18 §4](../plan/18-workspace-layers.md#4-layer-1-sources), §8; D232, D234).

## Where it lives and what it looks like

The file sits at the workspace root, beside `AGENTS.md`.
It is JSON, like every other file the model defines.
JSON also needs no new parser, and the schemas already describe it.

The file has these parts:

- `version`: the format version. It is `1`, `2` when an entry has a lifecycle state, and `3` when there is an integration.
- `sources`: one record per connected source ([`source.schema.json`](../../schemas/v1/source.schema.json)), with its switches and its place in the order.
- `prefer`, when there is one: lists of items that do the same job, each in the person's order ([switches.md](switches.md)). A lock with none leaves the field out.
- `integrations`, when there is one: the repositories a person added ([below](#integrations)).
- `stack`, when there is an integration: the load order, top first. Items in one entry load together, and `workspace` is the workspace's own skills. With no list, integrations come first, by id, then `workspace`.
- `entries`: one record per adopted item ([`lock-entry.schema.json`](../../schemas/v1/lock-entry.schema.json)).

The whole file has its own schema, [`sources-lock.schema.json`](../../schemas/v1/sources-lock.schema.json).

The engine always writes it the same way.
Sources are sorted by id.
Preference lists keep their own order, and are sorted by their first item.
Entries are sorted by source, then by path.
Keys inside the switch maps are sorted too, and the indent is two spaces.
So a diff of the file shows only what really changed.

An entry may name a source that is no longer connected.
That is on purpose: disconnecting a source keeps what was adopted, and its origin.

## Integrations

An integration is a repository a person added, with its parts and settings (`sy_model::sources::integration`).
Its files are still pinned by `entries`, and the repositories they come from are still `sources`.
The integration's own record says:

- **Parts:** each skill, tool, package, connection and set of docs, on or off. A part that isn't a file is pinned here, by its commit and version.
- **Where it's on:** `projects` is `all`, `none` or a list of project ids, and `chats` covers chats outside projects. Ids only, never project titles, because this file can be public.
- **What it may do:** `always`, `ask-first` or `never` for each group (`reads`, `changes`, `runs`, `sends`). A part can have its own.
- **Background review:** `off`, `once-per-project` or `once-per-chat`.

- **When it's used:** the fields the router reads. The rules are in the reference workspace's skill order spec, and `sy_route::order` follows them.
  - `lead_when_fits` is "Prefer when it fits". Left out means on.
  - `names` are what the person may call it, each with the parts it loads. `name_is_everyday_word` marks a name like "Motion", which counts only after use, using, with or via.
  - `phrases` are the ones the person approved. Each has a `strength` (`strong` can lead, `weak` only suggests), an `origin` (`source`, `suggested`, `person`, `learned`), and its `parts`. A synonym has `stands_for`, the phrase it means, instead of parts.
  - `not_for` lists phrases that keep it out, and `covers` lists workspace skills it fully replaces when it leads.

A part with a known licence is copied in.
One without is linked: only its place and commit are saved, and each device downloads its own copy.

A part marked `kept` is a local fork: it stays at its pin, and no update is offered until the person takes one.

A part marked `held` is out of use on every device, because the person chose that after its source changed:

- `quarantined`: its copy stays, moved to `<archive>/quarantined/`, and nothing loads it. Restoring moves it back.
- `removed`: its copy is deleted. Its record stays, so a later version never comes back as a new part.

The mark is on the part's entry, or on the part itself when it has no entry. It never sits beside a lifecycle state.

An entry copied in by an integration also has `copy_hash`: the hash of the copy as it was written. `hash` covers the source's own bytes, and a copy gains origin fields.

An item in an integration's source is on only when it is a part that's on, or was adopted on its own.
So an update never brings in something nobody picked.

## Reading

The reader checks each record against its schema, then the file as a whole.
It also refuses two sources with the same id, the same item adopted twice, and an item in two preference lists.

## Item keys

An item is named by its key in its source: its path, or, for a plugin in a plugin marketplace, the plugin's name.
Its switch, its place in a preference list and its lock entry all use that key ([switches.md](switches.md)).
Each error names its record, such as `source 2 (obra-superpowers): /muted: "yes" is not of type "boolean"`.

## Writing

The lock changes only through a proposal that a person applies (`sy_write::sources`).
A proposal has a diff, and applying it uses compare-and-swap.
Undo puts the old bytes back exactly, or removes the file if the proposal created it.

If the new lock equals the one on disk, there is no proposal.
So reading a lock and writing it back never changes a byte, even in a file someone formatted by hand.

The writer reads its own output before it proposes it.
It never writes a lock that it would refuse to read.

## Pins

Every adopted item carries a content hash.
For one file, the hash is SHA-256 of its bytes, the same as `shasum -a 256`.
For a folder, every file counts, in path order: its path, a zero byte, its length, then its bytes.
A symlink inside an item is refused, because it could point anywhere.

`LockEntry::check` compares an adopted copy with its pin.
The answer is one of: it matches, it differs, it is missing, or the item is linked rather than copied.
A copy still matches when the only change is what Create adds to a markdown file.
That is its permanent ID line and, for a skill without them, a `tier` and the `metadata` block they sit in.
A difference is drift, not an error (D234).
Listening for upstream changes is L2.3 ([listener.md](listener.md)); the drift audit is L2.5 ([drift.md](drift.md), security review LS5).

Every entry has a commit or a version.
A local folder that isn't a git repository has neither, so its entry is pinned by its hash alone: `version` is `hash:` and the entry's own hash, such as `hash:sha256:9153…0741`.
The reader refuses a `hash:` version that names a different hash.

## The migration from today's settings

Before Stage L, the engine kept no list of sources of its own.
The nearest real record is Claude Code's plugin settings, which the engine already reads:

- `~/.claude/settings.json`: `enabledPlugins` and `extraKnownMarketplaces`.
- `~/.claude/plugins/known_marketplaces.json`.

The migration turns these into sources:

- Each marketplace becomes one `plugin-marketplace` source.
- Its location is the GitHub `owner/repo`, the git or web address, or the local folder.
- Each plugin's on or off becomes a switch on its marketplace, keyed by the plugin's name.
- The workspace itself is added first, at rank 1, if the lock has no workspace source yet.

**The mute rule:** a source starts muted unless at least one of its plugins is switched on.
A muted source reaches no agent (security review LS3).
A marketplace whose plugins are all off, or that has none, starts muted.

**The order:** new sources go after the existing ones.
Sources in use come first, then the rest, each group by id.

**What the person set wins.** A source already in the lock keeps its id, rank, mute and switches.
The migration only adds switches the lock doesn't have yet.
So running it twice changes nothing.

**Nothing is dropped silently.** Anything the migration can't place is named in its report.
Examples: a plugin with no marketplace in its name, or a setting the lock has no field for.
Where both Claude Code files name the same marketplace differently, `settings.json` wins and the report says so.

The migration is a proposal, like any other write.
It never writes over a lock that fails to read.
