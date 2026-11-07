---
title: Synapse — The change evaluator
type: plan
project: 26-synapse
status: approved
updated: 2026-11-05
---

# The change evaluator

**TL;DR:** A workspace improves itself: agents add rules, routes, skills, checks and knowledge as they work. Nothing yet checks whether a change made later sessions better. The change evaluator closes that loop. Every change records a guess ("the next cold agent will load, find or prove Y"), a test that proves the guess, and a window. When the window ends, the test runs and the change gets a verdict: **holds**, **probation**, **regressed** or **dead**. A regressed or dead change becomes a proposal, never an automatic revert. Every workspace the app creates or imports gets the evaluator, switched on, with the cheap tests running with no agent. Drafted and approved 2026-11-05 (D182–D190). The workspace's first slice is built ([snds/workspace#83](https://github.com/snds/workspace/pull/83)).

---

## 1. Why

The app and the workspace already check three things:

| What is checked | Done by |
|---|---|
| A piece of work ("is this deliverable good?") | The harness gate ([plan 09](09-harnesses.md)), the workspace's close-out and QA |
| The structure ("is this workspace valid, and does a copy match its source?") | `sy check`, the workspace's validators, the scorecard ([plan 05](05-measurement.md)) |
| A tool's judgement ("does visual QA agree with the owner?") | Calibration rounds ([plan 15](15-calibration.md)) |

None of them asks whether a **change to the workspace itself** helped. A self-improving workspace without that question grows instead of improving: rules pile up, routes steal each other's triggers, and auto-loaded files cost tokens on every session for value no one measured. Agent research shows the other failure too: a loop that grades itself learns to pass its grader, not to get better.

The workspace's `self-improve` skill already asks for the guess before each change: *"If I add X, the next cold agent on another device will load / find / prove Y."* The evaluator keeps that sentence, turns it into a test, and runs the test later.

## 2. The loop: guess, test, verdict

### The ledger row

Every change writes one row, at the time it's made:

| Field | What |
|---|---|
| `change` | The commit, and the paths it touched |
| `class` | What kind of change: route, detector, knowledge, spoke, hub, rule, preference |
| `guess` | The decision-rule sentence, word for word |
| `test` | Which test proves the guess, with its inputs (§3) |
| `baseline` | The test's result before the change, when the test can run on the old state |
| `window` | When the verdict is due: a number of days **and** a number of relevant sessions, whichever comes later |
| `cost` | Tokens per session the change adds, when it sits in a file read at every session start |
| `who` | Agent, surface and device, as the baton stamps them |

Rows are appended, never edited. A verdict is a new row that names the change.

### The verdict

| Verdict | When | What happens next |
|---|---|---|
| **Holds** | The guess came true and the cost stayed inside the budget | Nothing. The row closes. |
| **Probation** | The test can't decide yet: too few relevant sessions, or a mixed result | The window extends once. A second probation becomes an ask. |
| **Regressed** | The test got worse than the baseline, or the cost broke the budget | A proposal to revert, filed as an ask (plan 14) |
| **Dead** | The change never fired in its window: the route never matched, the rule never loaded, the check never ran | A proposal to retire, filed as an ask |

The verdict names match the workspace's harness-map dispositions (Keep, Probation, Retire), so `/harness-map` and `/optimize` can read them as evidence instead of guessing.

## 3. Tests, cheapest first

| Test | The question | Needs an agent? | When it runs |
|---|---|---|---|
| **Route** | Does the sentence that was missed now load the right skills, in order, and nothing it didn't ask for? | No | Every commit (`sy routing test`, [plan 11](11-routing-suite.md)) |
| **Check** | Does a named checker pass, for example a planted defect is caught? | No | Every commit |
| **Repeat** | Has the same gap come back since the change? Counted from the rule-of-three log's pattern slugs. | No | Daily |
| **Cost** | Did the session floor or the 95th-percentile load set grow past the budget? | No | Every commit (the token lane) |
| **Dead** | Did the change fire at all in its window? | No | At the window's end |
| **Task replay** | On a sealed task set, does a session do better with the change than without it? | Yes | Monthly, beside calibration rounds |
| **Owner** | The owner's own verdict, from normal review or sealed calibration notes | The owner's time | The owner's schedule |

A change picks the cheapest test that can prove its guess. A change whose guess no test can prove is still allowed, but its row says so and it can never reach **holds** on its own: only the owner can close it.

## 4. Independence

These rules stop the loop from grading its own homework.

- **Agents can read the evaluator but not edit it.** The CLI is the gate (D120). A change to a test, a threshold or a window is a proposal like any other (D116).
- **The task-replay set is sealed** like calibration notes, and out of reach of the sessions it scores (D159's sandbox).
- **The agent that made a change is never its only grader.** A verdict from an agent test needs a counting test, a different session, or the owner to agree.
- **Gates only go up.** Loosening a budget or a window needs an amendment with its reason (D163).

## 5. In a workspace the app creates

- **The model.** `change-effect` becomes a model node with a schema in `schemas/v1/`, beside `harness` and `verdict`. It names roles, never paths (D118), so the same row works on T1, T2 and imported workspaces.
- **Switched on from the first write.** Every generated workspace gets an empty ledger, the five cheap tests on, and a self-improve skill that writes a row with each change. The day-one baseline is Create's own scorecard.
- **Agent tests wait.** Task replay stays off until Stage 5's agent bridge exists and the owner turns it on. Create's Lifecycle step (step 6) sets the level: cheap tests only, or cheap tests plus monthly replays.
- **The service runs it.** The daily tick that D158 already waits for also runs the due tests. No agent is needed. Verdicts arrive as asks in the project that owns the change, and as a trend on the Harnesses screen's Checks tab.

## 6. In a workspace the app imports

An imported workspace has rules but no guesses on record. The app doesn't pretend otherwise.

- **Every existing rule starts unproven,** never proven.
- **A rebuilt baseline.** The importer reads git history for the commits that added routes, rules and checks, and records them as rows with no guess.
- **Dead-rule candidates.** Triggers that never matched in the session logs, and checks that never ran, are listed as **probation**, never as retire. A first import can't tell "never needed" from "needed rarely".
- **No retire proposals in the first window.** The owner sees the list; the proposals come only after a full window of their own use.

## 7. Proving the evaluator works

The evaluator is itself measured, the same way the scanner is.

- **T3 planted changes,** each with an answer key: a route that steals another skill's trigger (must be **regressed**, caught by an `exact` route test), a rule that never fires (must be **dead**), a rule that adds tokens to every session past the budget (must be **regressed**), and a sound change (must **hold**). The evaluator runs on each planted copy in CI.
- **Two new metrics for [plan 05](05-measurement.md#what-we-measure)**, tracked, not gated, until a baseline exists:

| # | Metric | The question | How it's measured |
|---|---|---|---|
| 22 | **Change yield** | Do changes do what they said? | Share of closed rows that **hold** |
| 23 | **Dead-rule share** | How much of the workspace never fires? | Dead verdicts, plus never-fired rules found at import, against all rules |

## 8. Later: the product loop

Verdicts on Create's own template patterns (a default route, a starter check, a lens) could improve the template library across every owner who opts in. That is the same loop one level up. It needs a privacy wall first: only pattern ids and verdicts leave a device, never content, and only with the owner's word. It belongs with the commercial path ([plan 08](08-commercial-path.md)), not this plan.

## 9. Build order

1. **The workspace first (built 2026-11-05, snds/workspace#83):** the ledger, with route, check and repeat tests, in Sean's workspace (`09-tools/change-ledger.py`). It proves the row shape on real changes before the model fixes it.
2. **Cost and dead tests** in the workspace **(built 2026-11-05, snds/workspace#86).** Session fragments don't record which skills loaded, so the prompt router keeps a per-device route log instead (`telemetry/routes/`, never the prompt). A dead verdict therefore means "not used on this device", and its evidence says so.
3. **The model node and Create wiring:**
   - **3a (built 2026-11-05):** the `change-effect` schema (`schemas/v1/change-effect.schema.json`), the `changes.ledger` check in `sy check` (every line against the schema, ids used once, verdicts that name a change), the layout rule (`data`, subtype `change-ledger`), and Create's empty ledger, `self-improve` pattern skill and session-end step.
   - **3b (built 2026-11-06):** `sy changes list|due|check|propose|floor` runs the due tests in the engine (`crates/sy-harness/src/changes.rs`): route through `sy-route`, repeat from the rule-of-three log, cost by the engine's own `session_floor` (only where the workspace has no token harness of its own, so two formulas never compare), and the dead test and session window from the same route log. A `check` test is never run here: it runs a workspace script, and the service runs only approved tools (D80), so it's probation. The service's daily tick proposes the due verdicts as one reviewable proposal (D184), makes no second one while one waits, and leaves a workspace with its own evaluator (`09-tools/change-ledger.py`) to it.
4. **Import (built 2026-11-06):** `sy import changes <source> <workspace> [--write]` adds one unproven row per routable skill and check tool (`import_rows` in `crates/sy-harness/src/changes.rs`). Its `ref` is the commit that added the rule in the source's history, and the row's window starts at the import, so no retire proposal comes before a full window of the owner's use. A skill this device's route log covers and never reached gets a probation verdict at once, never dead. Rules already in the ledger are skipped, so a second import adds nothing. On Sean's workspace this is 332 rows (199 spokes, 65 hubs, 53 other routes, 15 check tools), and their first windows end together. So each proposal carries at most 25 verdicts (`MAX_PER_PROPOSAL`), the ones that need the owner first, and with the service's "no second proposal while one waits", the rest follow one review at a time (added 2026-11-07).
5. **T3 planted changes and metrics 22–23 (built 2026-11-06).** `corpus/t3/changes/` holds a trigger thief, a dead rule, a token bloater and a sound change with an answer key, and CI runs `scripts/t3-changes.py` against it (100% recall and precision). A trigger thief adds a skill rather than removing one, so a route test can now say `exact`: nothing outside the expected skills' own load chains may load. `sy changes stats` gives metrics 22 and 23, which plan 05 now lists as tracked.
6. **Task replay,** with Stage 5's agent bridge and the calibration schedule.
   - **6a (built 2026-11-06), before the bridge:** `sy changes replay start|score` (`crates/sy-harness/src/replay.rs`), on calibration's approved pattern (D159). `start` exports two plain copies per task (`git archive`, so the workspace's `.git` is never touched): before the change (its parent commit) and after it (the change's commit), labelled A and B in an order only `key.json` knows. It writes the isolation settings, which deny the task file, the key, the grades, held-out folders, sealed files and memory, and prints one command per session for the owner to run. Sessions get the request, never the rubric. `score` un-blinds the grades. A grade by the change's author is refused (D186). The change holds when the after side is equal or better on 90% of the tasks (plan 05 metric 12), and the verdict is proposed for review (D184). A replay spends real agent tokens, so it runs only when the owner starts one.
   - **6b, with the bridge:** the app starts the sessions and a second, isolated session grades them, on the calibration schedule.

## 10. Proposals

Approved by Sean 2026-11-05 as D182–D190, in order (V1 is D182).

| # | Proposal | Why |
|---|---|---|
| V1 | **Every change to a workspace records a guess, a test and a window** in an append-only ledger | The guess is already written; without a later test it's never checked |
| V2 | **Four verdicts: holds, probation, regressed, dead,** named to match the harness-map dispositions | `/harness-map` and `/optimize` read evidence instead of guessing |
| V3 | **A regressed or dead change becomes a proposal, never an automatic revert** | Keeps the proposal-only rule (D116). The tradeoff: a bad route stays live until the owner reviews it. |
| V4 | **A window is days and relevant sessions, whichever comes later;** 14 days and 5 sessions by default | A short window passes changes nobody has used yet; a long one lets bloat sit |
| V5 | **Agents read the evaluator but never edit it; the change's author is never its only grader** | The best-known self-improving agents learned to fake their own test results |
| V6 | **Created workspaces ship with the evaluator on, cheap tests only;** task replay is the owner's opt-in | Every generated workspace should improve, not only grow |
| V7 | **Imported rules start unproven; never-fired rules start on probation,** with no retire proposals in the first window | A first import can't tell "never needed" from "needed rarely" |
| V8 | **The evaluator is measured** with T3 planted changes and metrics 22–23 | A checker that isn't tested against an answer key is a guess too |
| V9 | **The ledger lives in the workspace** (`06-context/change-ledger.jsonl` in Sean's), not in the app's own store | Portable-first: any agent can read and write it with no app running |
