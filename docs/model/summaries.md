# Summaries

Every workspace item, and every folder that holds one, gets two summaries.
An **L0** line says what it is in one sentence.
An **L1** overview says a little more, in a short paragraph.
An agent reads L0 first, then L1, and opens the file only if it needs to.
This is Stage L item L3.3 ([plan 18 §5.2](../plan/18-workspace-layers.md#52-directions-where-to-send-an-agent), D235, D250).
The code is `sy_direct::summaries`.

## Where they live

Each folder keeps its summaries in one file, `_summaries.json` (D250).
Its shape is `summary.schema.json`: `{folder, summaries[]}`.

- The entry `.` summarises the folder itself.
- Every other entry summarises one item, by its name in that folder.
- An item is summarised in the folder that holds it. A skill is a folder, so its summary sits beside it, in its parent's file, never inside it. A file inside the skill would change the skill's own hash.
- A folder that sits inside a skill is skipped, with a note, for the same reason.
- Only the workspace's own items are summarised. Other sources' items aren't the workspace's files to commit.

The files are committed, so every change to a summary shows up in a diff.
Every built-in layout and dialect types them as `data`, subtype `summaries`, so coverage counts them and `sy check` raises nothing about them ([dialects.md](dialects.md#rules-every-layout-shares)).

## The hash check

Each summary records `source_hash`: the hash of what it was written from.

- An item's hash is its content hash in the one index ([one-index.md](one-index.md)). It is the same hash `sources.lock` pins, and the one directions' steps carry (L3.4).
- A folder's hash is the hash of its sorted listing of item names and their hashes. It moves when an item is added, removed, renamed or changed.

Each entry is in one of four states:

| State | Means |
|---|---|
| fresh | Its hash matches its source's |
| stale | Its source changed since it was written |
| missing | The item has no summary yet |
| orphan | It summarises an item that is gone |

`sy summaries check <workspace>` fails (exit 1) when an entry is stale or orphan.
A missing summary is counted, not failed, so a workspace that never made summaries isn't red everywhere.
An entry that breaks the schema's rules (an L0 over 200 characters or on two lines, an L1 over 1,200) is reported as a problem and counts as missing.

## Regenerated only when the hash moves

`sy summaries propose <workspace> [--folder <folder>]...` saves one proposal through `sy-write`.

- A fresh entry is kept word for word, including words a person or an agent wrote.
- A stale or missing entry is drafted again.
- An orphan entry is dropped. The file of a folder with no item left is removed.
- A folder whose file wouldn't change gives no change. Run it twice and the second run says "Nothing to change."

Nothing is written until the person applies the proposal (`sy apply`), and `sy undo` puts the files back exactly.

## Two ways to write the words

**The draft** needs no model. It reads what the item already says:

- Markdown: L0 is the frontmatter's `description`, else the first sentence of the first paragraph, else the first heading. L1 adds the first paragraph and the section headings.
- A script: its leading comment or docstring.
- A folder: its `README.md`, if it has one, and what it holds, such as "3 skills and 1 tool".
- Anything else says its kind and name.

**An agent** writes better words when a person asks.
Synapse runs no model of its own; it starts the person's agent through the bridge ([agent-bridge.md](../stage-l/agent-bridge.md)).

1. `summaries_ask {id, folder, items?}` starts the account's agent, scoped to the folder. The prompt names each item and asks for JSON only. The ask is kept beside the run (`bridge/runs/<id>/summaries-ask.json`), with each item's hash at that moment.
2. The agent reads the items through Synapse's tools and answers.
3. `summaries_take {run}` turns the answer into a saved proposal.

The answer is data, never trusted:

- Only items that were asked about are taken.
- Each L0 and L1 is checked against the limits. One that breaks them is left out, with a note, and the item keeps its draft.
- The hashes are Synapse's, from the ask, never the agent's. If the item changed while the agent worked, its new summary reads as stale at once.

The tests use a fake agent program; no test calls a real model.

## The local API

| Method | What it does |
|---|---|
| `summaries_list` | Every folder's freshness, the notes, and whether the check fails |
| `summaries_folder {folder}` | One folder's file and freshness (SY-32), or null |
| `summaries_propose {folders?}` | A saved proposal for the stale and missing summaries, or null |
| `summaries_ask {id, folder, items?}` | Starts the account's agent on the folder's summaries |
| `summaries_take {run}` | The run's answer as a saved proposal, with what was used and left out |

The TypeScript types are `SummaryFile`, `SummaryEntry`, `SummaryFolder`, `SummaryRow` and `SummaryState`.

## For the screens and later items

- **Built (L3.10):** SY-32 and SY-31 read these; the five methods are on the app's allow-list ([workspace-place.md](../stage-l/workspace-place.md)).
- **SY-32, a folder's summaries file and its freshness:** `summaries_folder` gives everything the screen shows: the file's path, whether it exists, problems, and one row per entry with its state, L0, L1, written time, and the recorded and current hashes. "Refresh" is `summaries_propose {folders: [folder]}`; "Ask my agent" is `summaries_ask`, then `summaries_take` when the run is done. The app's allow-list (`app/src-tauri/src/lib.rs`) needs these five methods.
- **SY-31, item detail:** the item's row is in its parent folder's `summaries_folder`.
- **L3.4, directions:** read L0 and L1 from the item's parent folder's file; a step's hash is the item's index hash, the same value as `source_hash`.
- **The live parser:** `summaries::touched(&update.items)` names the folders a batch may have made stale. Nothing proposes on its own yet; a person refreshes from SY-32 or the CLI.
- **Health:** `Survey::fails` is the check. It isn't in Health's check list yet.
