# The Sources place

The Sources place is where a person sees every source and decides what agents load from it.
It is Stage L item L2.9 (D247), screens SY-20 to SY-26.
The screens are in `app/src/places/sources/`; the service's half is `crates/sy-service/src/sources.rs`.

## What it shows

| Screen | Address | What it shows |
|---|---|---|
| SY-20 Sources list | `#/sources` | Every source in your order: kind, licence, items on, state, updates waiting, drift. The first open overlap is the yellow block. |
| SY-21 Connect a source | `#/sources?connect=1` | What a pasted link or folder is and holds, before anything is connected. "Connect, muted" saves a proposal. |
| SY-22 A source | `#/sources?source=<id>` | The tree of items, grouped by category or plugin, each with its switch, licence and pin; lock, drift, the listener and mute. |
| SY-23 Order of preference | `#/sources?tab=order&kind=skill` | One ranked list per kind. Your workspace stays first. The right column says which names would come from another source. |
| SY-24 Overlaps | `#/sources?tab=overlaps` | One cluster: its copies ranked, the signals that matched, the recommendation and its four outcomes. |
| SY-25 Listener inbox | `#/sources?tab=listener` | What changed in watched sources, newest first, beside the open entry and its file. |
| SY-26 Adopt gate | over any of these | L2.4's gate, opened with `openAdoptGate`. |

The listener's notification links to `sy-app://sources?tab=listener`.

## Every change is a proposal

Nothing here writes the workspace.
Each change to `sources.lock` is saved as one proposal with its review context and a `preference` record judged by its owner (L1.5).
A toast names it, and its one action opens it for review.

| Method | Proposal |
|---|---|
| `sources_connect {location, kind?, ref?}` | Adds the source, muted. |
| `sources_switch {source, set, category? \| item?}` | One switch: on, off or follow. |
| `sources_order {ids, kind?, clear?}` | The order for one kind, or for every kind. |
| `sources_prefer {items, note?}` | A preference list. |
| `sources_mute {source, muted}`, `sources_listen {source, every}` | Mute, or the listener's schedule. |
| `sources_keep_first {id}` | An overlap's members as a preference list, and every member but the first switched off. The cluster is then `proposed`. |
| `sources_drift_keep`, `sources_drift_put_back {source, item}` | L2.5's answers to a hand edit, with a `drift` record. |
| `sources_park`, `sources_unpark {source, item}` | Remove: off, with no update checks; files stay. Unpark brings it back. |
| `sources_archive`, `sources_restore {source, item}` | A copy moves to the archive with an `ARCHIVE-LOG.md` row naming its origin, and back. A linked item changes only its entry. |
| `sources_delete {source, item}` | Its files go; its entry stays as a tombstone with the pin, so it can be fetched again. |
| `sources_forget {source, item, name}` | A tombstone leaves the lock, only when `name` is the item's name as typed. |
| `sources_disconnect {source, linked?}` | The source leaves the lock and nothing is deleted. Copies are marked `detached`. Linked items are copied in at their pins (`linked: "snapshot"`, the default) or marked archived (`"archive"`); one that can't be copied stays linked, and the answer's `kept` says why. `sources_disconnect_ask {source}` lists the copies and links for the card. |
| `sources_refetch {source, item}` | A deleted item fetched again at its pin, checked against its hash. Its source must be connected. |
| `sources_export {formats?}` | One proposal that lists active adopted items in `skills-lock.json` (skills CLI, version 2), `.claude-plugin/marketplace.json` (plugins, pinned by `sha`) and `apm.yml`, or only the `formats` named (`skills-lock`, `marketplace`, `apm`). It only adds: an item a file already lists is left as it is. `left_out` names each item left out and why (for example "origin unknown"). A disconnect writes the same exports in its own proposal. |
| `sources_scan {claude?}` | One proposal that records where an existing or imported workspace's items came from. An item whose own fields name a repository and a commit becomes a pinned copy, with that repository connected as a muted git source. Claude Code's plugin settings on this device are carried in too (`claude: false` leaves them out). `unknown` lists items with no origin, treated as the person's own; `no_commit` those that name a repository but no commit; `hints` names `skills-lock.json`, `apm.yml` and git submodules that could be connected. Running it again proposes nothing new. |
| `sources_look {location, ref?}` | Read only: what a repository or folder holds and what the checks found, before connecting it ([sy-sources.md](sy-sources.md)). Each part has a `rating` (`no-concern`, `worth-a-look`, `clear-risk`) and the `reasons` for it: `what`, the `file`, and its `lines`, `bytes` or published `report` ([how it rates](integration-ratings.md)). A part with a `flag` is left out unless the person adds it anyway: `why`, where it was `seen`, and whether they `can`, which a clear risk never does. |
| `sources_reach {location, ref?}` | Read only: what each part reaches for beside what it says it does. `parts` lists only those that reach for something or have a rating: the `part` id, its `rating` and `reasons`, the hash of its files (`content`), what it `says` and where it `said` so, and one of each `kind` with its `file` and `lines`. The kinds and what finds them are in `crates/sy-source/src/reach.rs`. Finding one isn't a problem: whether it fits what the tool says is the reader's to judge, and Warpcore asks its helper model. `conceal` (telling an agent to keep something from the person) needs no judging. |
| `integrations_list` | Read only: each integration with its parts and what each may do ([sources-lock.md](sources-lock.md#integrations)). |
| `integrations_add {location, ref?, commit?, parts?, consent?}` | Adds a repository as one proposal. `commit` is the one `sources_look` showed. A script or hook inside a part comes back in `asks`, and nothing is proposed until each has a yes. A flagged part needs `<part>/anyway` in `consent`. |
| `integrations_set {id, settings}` | Its switches, where it's on, its review, its permissions, and the names and phrases that pick it. |
| `integrations_order {stack}` | Which one leads when several fit a request. |
| `integrations_gallery {refresh?, text?}` | Integrations to suggest, from GitHub, npm, and Anthropic's plugin marketplace. It answers from the last refresh; `refresh` asks again, at most every 15 minutes. A source that fails keeps its last good list and says why, and when it's asked again. `text` searches, the MCP registry too, and also returns the ones that aren't suggested, with why in `out`. The closest name comes first, whatever its spaces or hyphens: "open ui" finds `openui`. `approved` is the version the person approved, when they did. |
| `integrations_scan` | Reads the next repository worth approving, at most 12 new ones a day, and keeps what it found on this device. Approved ones are read again once a day. |
| `integrations_approvals` | The versions that wait for the person ([approved-sources.md](approved-sources.md)). |
| `integrations_unlock` | Unlocks a clear risk the person added as a locked copy ([locked-parts.md](locked-parts.md)). |
| `integrations_approve {id, commit, skip?}` | Approves that version, or hides it until the next one. |
| `integrations_check {id?}` | A part whose licence changed is `paused`, and its `allowed` is `never` until the person answers. Looks for updates, at most every 15 minutes, and proposes nothing. Each integration's `update` says when it was checked, what changed, and which changes need an answer. A failed check keeps the last good one. |
| `integrations_update {id, commit?, choices?, consent?}` | Updates as one proposal. `choices` answers per part: `take`, `keep` (a local fork) or `off`. A changed licence or a part that's gone waits for an answer. |
| `integrations_remove {id}` | Its settings, links and copies go. A copy someone edited stays. |
| `sources_lock`, `sources_offered {source}`, `sources_drift` | Read only, answered the same way by the standalone `sy-sources` ([sy-sources.md](sy-sources.md)): `sources.lock` as it is (`sources`, `entries`); what one source offers through its connector; and each adopted item against its pin. |

An item's lifecycle state turns it off whatever its switches say, and the listener and drift audit skip it (parked keeps its copy's drift check). The lock is written as version 2 once any entry has a state.

Taking back an adoption is L2.6's `adopt_revert`; the source's page asks first.

## Reads

`sources_list`, `sources_source {source}`, `sources_items {kind}`, `sources_detect {location}`, `sources_inbox`, `sources_file {source, item}` and `sources_overlaps` write nothing.
`sources_detect` reads the network for a remote repository, into the cache.
`sources_file` reads an item where its source's last listing left it, with no network.

A muted source's items are listed with their switches and show as muted.
None of them is live (LS3).

## Kept in the app's data folder

- `sources_inbox_read {ids}` marks inbox entries read, in the listener's state.
- `sources_overlaps_run` finds overlaps over every source's last listing (skills, rules, agents and commands) and stores the run in `<data>/overlap/<workspace key>.json`.
  It calls L2.7's `carry` with the last run, so a cluster a person moved on stays where they left it.
- Combining through chat (L2.8) stores the cluster it returns, so a combined cluster stays proposed.
- `sources_refresh {source?}` lists sources through their connectors into the one index (L3.2).

## Not settled here

- **No recommendation in the inbox.** SY-25 draws one ("switch on", "skip", "combine"); it is the Synapse agent's (L1.3). The open entry offers Adopt… or Review the update.
- **No token cost.** SY-22 and SY-25 draw tokens per item; nothing computes them yet.
- **Licence before connecting.** SY-21 draws the repository's licence; the licence is read for each item at the adopt gate.
- **Evidence.** Overlap's evidence map (loads, verdicts) is still empty, so members rank by the order of preference alone.
- **The workspace is pinned first** in SY-23; unpinning it is not built.
- **Unicron parts:** Tree Row (G3) and Candidate Card (G12) are not in the app's Unicron build. The tree is a Table with switches, and each candidate is a Tile.

## Origin inside each copy

A copied item names where it came from inside itself, so the link survives leaving Synapse or Warpcore (`sy_model::sources::origin`). The field names match the Workspace project's skill field contract 3.0.

| Kind | Where | Fields |
|---|---|---|
| Skill | `SKILL.md`'s `metadata` map | `source-repository`, `source-path`, `source-commit`; the licence in the top-level `license` |
| Plugin | `.claude-plugin/plugin.json` | `repository`, `homepage`, `license` |
| Another kind, one Markdown file with front matter | its front matter | the same three, and `license` |
| Another kind, a folder | a `.source.json` sidecar | the same three, and `license` |

It's written when an item is adopted, updated, snapshotted on disconnect, fetched again, or seeded into a new workspace. A field the upstream author already wrote is never overwritten, and a local folder source writes nothing. The pin still matches: a copy is checked with and without these whole lines, so only a real edit shows as drift.

## Exports

`sources.lock` is Synapse's own record. So that other tools keep working with the same items, with Synapse or without it, `sources_export` (and every disconnect) writes them into the files those tools read:

| File | Tool | Lists |
|---|---|---|
| `skills-lock.json` | the skills CLI (`npx skills`) | each skill: `source`, `sourceType`, `ref`, `commit`, `skillPath`, and `computedHash` over its pinned upstream bytes with the CLI's own algorithm (empty for a linked skill or a changed copy, as the CLI writes when it can't vouch for the bytes) |
| `.claude-plugin/marketplace.json` | Claude Code | each plugin, as a `github`, `url` or `git-subdir` source with `ref` and `sha` |
| `apm.yml` | APM | each item except MCP servers, as `[host/]owner/repo[/path]#commit` |

- Only active items: parked, archived and deleted ones are left out, since each tool would load them again. Detached items stay in.
- Existing files only gain entries. The marketplace and `apm.yml` gain them as text, so their order, spacing and comments stay; `skills-lock.json` is written the way the skills CLI writes it (sorted keys).
- Origin comes from the copy's own fields, or from a git repository source and the item's path. An item with neither is left out as "origin unknown".
