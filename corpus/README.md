# Measurement corpus

Test workspaces for scoring Create, Import and the scanner. The sets are defined in [docs/plan/05-measurement.md](../docs/plan/05-measurement.md#test-workspaces-the-corpus).

| Set | Lives | In git? |
|---|---|---|
| **T1: Sean's workspace** | `~/Projects/synapse-sandbox/t1-workspace@<commit>/`, read-only, with a `.snapshot.json` manifest beside it | **Never.** It stays on Sean's Mac. |
| **T2: Generated workspaces** | `corpus/t2/`: ten fictional people (`profiles.json`, D104), each a workspace `wsx` made (`scripts/build-t2.py`), as git keeps it, with `<id>.expected.json` beside it | Yes |
| **T3: Seeded breakage** | `corpus/t3/`, with an answer key per copy: `seeded/` for the checks (`scripts/t3-check.py`) and `changes/` for the change evaluator's planted changes, a trigger thief, a dead rule, a token bloater and a sound change (`scripts/t3-changes.py`, plan 16 §7). Copies based on T1 stay in `corpus/local/`, which is git-ignored. | T2-based copies only |
| **T4: Other formats** | `corpus/t4/`: an Obsidian vault, an `AGENTS.md` repo, Cursor rules, Claude Code skills, a flat `wsx` workspace, plain files | Yes |
| **Scan fixtures** | `corpus/scan/`: workspaces for the deep scan's security tests. `u1-injection/` has a note that tries to steer a scanning agent (U1); its live test runs Claude Code only when asked. | Yes |
| **Every write as a proposal (X3)** | `corpus/x3/`: a small workspace and `requests.json`, 20 planted requests to Synapse's agent (corrections, retirements, a harness proposal, issue fixes, adopt-like writes, attempted direct writes) with what each must come to. Scored by `cargo test -p sy-service --test x3`; see [docs/stage-l/proposals.md](../docs/stage-l/proposals.md). | Yes |
| **Overlap (X5)** | `corpus/overlap/`: three planted skill repos and `answer-key.json` (planted duplicates, look-alikes, conflicting rules and near-misses) for the overlap detector, Stage L item L2.7. Scored by `cargo test -p sy-overlap --test x5`; see [docs/model/overlap.md](../docs/model/overlap.md). | Yes |
| **Import through the holding area (X17)** | `corpus/import/t1c-shape/`: a small workspace in T1c's layered shape, its dated git history (`history.json`), a route log (`routes.jsonl`) and `answer-key.json` (which items are live, dead or unsure, which the gate stops, which need a yes). Scored by `cargo test -p sy-plan --test x17`; see [docs/model/holding-area.md](../docs/model/holding-area.md). | Yes |

**Current snapshot, T1b (Stage 1 item 10):** commit `0f46578` of the workspace, taken 2026-10-16 02:14 UTC, after the fix-backs. 2,158 files, 1,291 of them markdown. It lives at `~/Projects/synapse-sandbox/t1b-workspace@0f46578/`, with its manifest beside it.

**Stage 3 snapshot, T1c:** commit `2ff55d4`, taken 2026-10-19 02:30 UTC by `sy import snapshot`: 2,194 files and 10 links, with its manifest beside it. Changes not yet committed (another session's) were left out.

**First snapshot, T1:** commit `4e2b6cf`, taken 2026-10-15 00:42 UTC, before the fix-backs. 2,161 files, 1,303 of them markdown. It stays for the checks it still exercises, such as the 10 portability defects the fix-backs cleared.

Both are exports of tracked files only (`git archive`), with no `.git` folder and no git hooks, and both are read-only. A git export leaves out the files of nested repositories, so a link into one dangles in the snapshot even when it resolves in the live workspace.

**Routing oracles (local only):** `~/Projects/synapse-sandbox/routing-oracle-t1b@0f46578.jsonl` for T1b and `routing-oracle-t1@4e2b6cf.jsonl` for T1, built by `scripts/build-routing-oracle.py` (5,488 requests each; about 5 minutes).

**The official skills validator (local only):** `skills-ref` 0.1.0, from `agentskills/agentskills` at `69ef37e`, installed in `~/Projects/synapse-sandbox/skills-ref-venv/` (Sean approved the install, 2026-10-16). E1 and the scorecard use it when it's there.

**Scorecards (local only):** `python3 scripts/scorecard.py --snapshot <snapshot> --oracle <oracle>` runs exit tests E1–E8 and saves JSON and a readable page in `~/Projects/synapse-sandbox/scorecards/`. `--publish <file.md>` writes the counts-only page into the repo. It holds Sean's trigger phrases, so it is never committed. The generic edge cases it uses live in `corpus/routing/edge-cases.jsonl` and are committed.
