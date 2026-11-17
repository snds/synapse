# The routing suite on directions

`sy routing test` now checks directions too, not just the router.
It runs in both frontmatter dialects: Sean's registry (with load chains) and wsx's (triggers only, no chains).
It also measures whether a cold agent spends fewer tokens following directions than reading today's route files.
This is Stage L item L3.5 ([plan 11](../plan/11-routing-suite.md), [plan 18 §5.2](../plan/18-workspace-layers.md#52-directions-where-to-send-an-agent)).
The code is `sy_direct::suite`. It owns exit tests X9 and X10, and runs X8 as one of its families.

## What it checks

Four families join the routing suite's report. A **gate** fails the run.

| Family | What it checks | Gate |
|---|---|---|
| **directions** (X9) | Every skill, tool and project gets a path. Each step is a workspace file (or, at L1, an item), named once, with the hash it has now. A skill's path follows its load chain in order and ends with its own `SKILL.md`, read in full. A chain that names a missing skill fails here. | gate |
| **directions-request** (X9) | Each skill's own trigger, asked as a request, gets a path that reads that skill's `SKILL.md` in full, in the order the router loads. | gate |
| **route-files** (X8) | The `_directions.json` files on disk pass the hash check: a moved, gone or changed file fails at the next parse. A route file that no longer matches what would be made now (a summary turned fresh, say) is a warning. | stale is a gate; out of date warns |
| **tokens** (X10) | What a cold agent reads to reach each skill's file, from directions and from today's route files. | see below |

## How the tokens are counted

Four bytes make a token, as everywhere else in the engine. For each skill, and for each own trigger asked as a request:

| Path | What the agent reads |
|---|---|
| **today** | `03-skills/skills.registry.json` and `02-shared-references/trigger-routes.json`, then every `SKILL.md` in the chain in full |
| **floor** | The chain's `SKILL.md` files alone, with no map. Nothing beats this without summaries |
| **call** | One `directions` answer (its steps and the summaries they read), then each file it names in full |
| **route file** | The folder's `_directions.json`, the `_summaries.json` of each folder an L1 step reads from, then each file in full |

The gate is on **call** against **today**, summed over every skill and over every request.
It fails only when some path reads a fresh summary.
Without any summary every step is a whole file. A map as small as a test fixture's can then cost less than the hashes a direction carries. That is a warning, because the saving is designed to come from summaries (D235).
A route file that costs more than today is a warning too.

## Results

Run by `cargo test -p sy-direct --test routing -- --nocapture` and `scripts/routing-directions.py` (both in CI), and on a read-only copy of Sean's workspace on 2026-11-16.
Tokens are summed over every skill.

| Workspace | Dialect | Summaries | Today | Floor | Call | Route file | Saved |
|---|---|---|---|---|---|---|---|
| T2, ten workspaces | wsx | none or fresh (the same: no chains) | 3,051–9,256 | 1,439–3,176 | 1,812–3,932 | 3,475–11,304 | 41–58% |
| Layered fixture | registry | none | 11,977 | 11,593 | 12,156 | 14,777 | −1.5% (warning) |
| Layered fixture | registry | fresh | 11,977 | 11,593 | 5,817 | 9,306 | 51% |
| Sean's workspace, 362 skills | registry | none | 34.8 M | 2.35 M | 2.42 M | 27.9 M | 93%; 2.6% over the floor |
| Sean's workspace (skills folder copied) | registry | fresh: 282 of 362 skills read one | 34.8 M | 2.35 M | 1.35 M | 59.9 M (warning) | 96%; 43% under the floor |

What this says:

- **One call is the cheap way.** On Sean's workspace a cold agent reads about 89,500 tokens of map before it opens a skill today. A directions answer adds about 170 tokens per skill on top of the files it names.
- **The saving past the map comes from summaries.** Without them a call costs a little more than the chain's files alone: 2.6% more on Sean's workspace, about 25% more on the small T2 skills (the hashes and reasons each step carries). With fresh summaries it costs 43% less than those files on Sean's workspace.
- **wsx loads no chains,** so summaries change nothing there. Every T2 skill is one whole file, and the saving is the map.
- **Route files read whole are dear in a big folder.** Sean's `03-skills/_directions.json` is about 77,000 tokens and its `_summaries.json` about 120,000. An agent reading both to reach one skill spends more than today. See "Not settled".

## Running it

| Command | What it does |
|---|---|
| `sy routing test <workspace>` | The whole suite, the directions families included; the token lines are under the router's |
| `sy routing test <workspace> --json` | The same, with a `directions` key: `tokens`, `route_files`, its families and findings |
| `sy routing test <workspace> --no-directions` | The router's families alone, without a parse of the workspace |
| `python3 scripts/routing-directions.py <sy>` | X9, X10 and X8 end to end on copies of the ten T2 workspaces and a layered one, before and after summaries and route files are written through proposals |

Accepted exceptions (`routing-exceptions.jsonl`) cover these families as they cover the others.
Nothing here writes to the workspace.

## Not settled

- **Route files in a big folder.** One route file per folder is the shape L3.4 chose (D250's pattern). In a folder of 300 skills it costs more to read than the registry. Splitting it (one per item, or a compact index line per item) is a decision for later; the suite warns until then.
- **A summary longer than its file.** A step is read at L1 whenever its summary is fresh, even when the file is shorter than the summary (in `corpus/x3`, the tiny skills cost more read at L1). Picking the cheaper of the two is a change to L3.4's directions.
- **The efficiency family's timing** can fail on a debug build of Sean's workspace (one slow answer over 50 ms). That is the router's budget, not directions'.
