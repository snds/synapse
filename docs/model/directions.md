# Directions

Directions tell an agent what to read, in what order, and how deep.
Ask for a skill, tool, project or any workspace file, and the answer is a short ordered path.
Every step carries its file's hash, so a moved or changed file fails a check instead of sending an agent to the wrong place.
This is Stage L item L3.4 ([plan 18 §5.2](../plan/18-workspace-layers.md#52-directions-where-to-send-an-agent), D235).
The code is `sy_direct::directions`.

## What a direction holds

One direction is one item's path, in the shape of `direction.schema.json`: `{item, steps[], generated}`.
Each step has:

| Field | Means |
|---|---|
| `path` | What to read, relative to the workspace root |
| `hash` | Its `sha256:` content hash when the direction was made (the one index's hash, the one `sources.lock` pins) |
| `depth` | `l0`, `l1` or `full` |
| `tokens` | About what the step costs at that depth (four bytes a token) |
| `why` | Why it is on the path |

A step at `l0` or `l1` names an item, and the agent reads its summary: from the route file or the answer, which carry it, or from the item's folder's `_summaries.json` ([summaries.md](summaries.md)).
Its hash is the item's hash, the same value as the summary's `source_hash`.
A step read in `full` always names a file.

## Which path an item gets

- **A skill** follows the router's load chain, foundations first, then the skill.
  A skill that only loads before it is read at **L1** when its summary is fresh and cheaper than its file.
  Without a fresh summary it is read in full, so a stale summary never stands in for its file.
  A file no larger than its summary as read (the L0 and L1 text under the item's path) is read in full too: the summary would cost more and say less.
  The skill itself is always read in full (its `SKILL.md`).
- **A request** loads skills the same way: each skill the request matched in full, the ones that only load before them at L1 when that is cheaper.
- **A project** (a folder holding a file the layout types as a project) reads its baton first, then its README.
- **Any other item, or any indexed file,** is its own one step.

A skill can be named by its name, its folder, or its `SKILL.md`.
Only indexed, non-excluded workspace files are ever named, so a direction can't point outside the workspace or into `.git`.

## Two ways to read them

1. **As files.** Every skill, tool and project gets its own small route file, `_directions/<item path>.json` at the workspace root: the skill `03-skills/color` has `_directions/03-skills/color.json`. Its shape is `directions.schema.json`, `{direction, summaries}`: the item's direction, and the L0/L1 text its summary steps read, so the agent reads no summaries file. It is never inside an item (nested skills included), so it never changes an item's hash. Any surface reads it with no Synapse running.
   Reaching one item costs one small file, however many items share its folder. The first shape, one `_directions.json` per folder, cost more than today's registry in a folder of 300 skills; `sy directions check` still checks one, and the next proposal removes it.
2. **As one call.** The MCP `directions` tool answers for one item or one request. Its answer is one JSON value in the schema's shape, then the summaries its L1 steps read, as bounded data (LS1).

## The check (X8)

`directions.stale` is one of `sy check`'s checks (severity high, so `sy check` fails).
It reads every route file in the file list of one parse, and hashes each step's path on disk.

- A step whose file **moved or went** is `gone`.
- A step whose file is there with another hash is `changed`.
- A route file that doesn't read is reported too: none of its directions can be trusted.

Nothing has to be made again first: after a file moves, the next check names every direction through it.
`sy directions check <workspace>` runs the same check on its own (exit 1 when it fails).

## Made again only through a proposal

`sy directions propose <workspace> [--folder <folder>]...` saves one proposal through `sy-write`.

- Every routed item's direction is made again from the files as they are now.
- A direction whose steps and summaries didn't change is kept as it is, `generated` time included. Run it twice and the second run says "Nothing to change."
- An item no longer routed loses its route file. A first-shape `_directions.json` is removed.
- `--folder <folder>` limits it to the items in those folders.

Nothing is written until the person applies it (`sy apply`), and `sy undo` puts the files back exactly (a `_directions` folder it made is left empty, as git doesn't keep it).

## The commands and the local API

| Command | What it does |
|---|---|
| `sy directions show <workspace> <item>` | One item's path, with the summaries its L1 steps read and the total tokens |
| `sy directions show <workspace> --request "<words>"` | The path for a request |
| `sy directions check <workspace>` | The X8 check on its own |
| `sy directions propose <workspace>` | A proposal for the route files |

| Method | What it does |
|---|---|
| `directions_item {item}` or `{request}` | `ItemDirections`: the direction, the summaries its L0 and L1 steps read, and steps named but not there |
| `directions_check` | `DirectionsCheck` and `fails` |
| `directions_propose {folders?}` | A saved proposal, or null |

The TypeScript types are `Direction`, `DirectionStep`, `DirectionDepth`, `ItemDirections`, `RouteFile`, `DirectionsCheck`, `StaleDirection`, `StaleStep`, `StepFault` and `Unread`.

## For the screens and later items

- **Built (L3.10):** SY-31 shows `directions_item` with each step's hash state from `directions_check`; the three methods are on the allow-list ([workspace-place.md](../stage-l/workspace-place.md)).
- **SY-31, item detail:** `directions_item {item: <path>}` gives the ordered steps with depth, tokens, why and hash, and the L0/L1 text each summary step reads. The item's own L0 and L1 are in its folder's `summaries_folder` (L3.3). The app's allow-list (`app/src-tauri/src/lib.rs`) needs the three `directions_*` methods; that is L3.10's.
- **The chat's packer (L1.3):** `pack::SummaryDirections` is now the default. A step read at L1 packs its summary, inside the same data bounds, instead of the file.
- **L3.5, X10:** compare `Direction::tokens()` (or a route file's size) with what a cold agent reads from today's route files (`skills.registry.json`'s load chains and `trigger-routes.json`, then each `SKILL.md` in full). The saving comes from summaries: a workspace with no `_summaries.json` reads every step in full. See [routing-directions.md](routing-directions.md) for the measures.
- **L3.7, course corrections:** a correction that moves a file should include `routes::propose` for the folders it touches, so the route files move with it.
- **The live parser:** nothing proposes on its own yet. A person runs `sy directions propose`, or the service's `directions_propose`.

## Not covered yet

- **Harnesses** aren't workspace items in the index, so they get no route-file direction. `sy-harness` already gives each harness its brief.
- **Other sources' items** (adopted skills, plugins) aren't the workspace's files to commit, so they get no route file, and `directions(item)` answers only for the workspace's own items and files.
