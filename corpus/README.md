# Measurement corpus

Test workspaces for scoring Create, Import and the scanner. The sets are defined in [docs/plan/05-measurement.md](../docs/plan/05-measurement.md#test-workspaces-the-corpus).

| Set | Lives | In git? |
|---|---|---|
| **T1: Sean's workspace** | `~/Projects/synapse-sandbox/t1-workspace@<commit>/`, read-only, with a `.snapshot.json` manifest beside it | **Never.** It stays on Sean's Mac. |
| **T2: Generated workspaces** | `corpus/t2/` (to be added) | Yes |
| **T3: Seeded breakage** | `corpus/t3/`, with an answer key per copy. Copies based on T1 stay in `corpus/local/`, which is git-ignored. | T2-based copies only |
| **T4: Other formats** | `corpus/t4/` (to be added) | Yes |

**Current T1 snapshot:** commit `4e2b6cf` of the workspace, taken 2026-10-15 00:42 UTC. 2,161 files, 1,303 of them markdown. It's an export of tracked files only (`git archive`), with no `.git` folder and no git hooks, and it's read-only.

**Routing oracle (T1-derived, local only):** `~/Projects/synapse-sandbox/routing-oracle-t1@4e2b6cf.jsonl`, built by `scripts/build-routing-oracle.py`. It holds Sean's trigger phrases, so it is never committed. The generic edge cases it uses live in `corpus/routing/edge-cases.jsonl` and are committed.
