# Stage H security review (H2 and H3: the gate and its surfaces)

_Written 2026-10-23, when H2 was built, since H2 is where agents meet the gate (STAGE-H item 1). Each threat from the stage plan, what H2 built against it, how it's tested, and what's still open._

**In short:** the gate refuses a harness no review approved, catches every planted defect in its twelve built-in checks, caps retries, and never lets a proposal waive a failing run. Two things are not yet tamper-proof against an agent with a shell on the same machine: the run records and the approvals file are plain JSON in the app's state folder, and `sy harness decide` trusts a terminal. Both close in H3, when the service signs what it writes and the app takes person decisions in review.

| # | Threat | Countermeasure built in H2 | Tested by | Status |
|---|---|---|---|---|
| HT1 | **Gate editing:** the producing agent changes a criterion, check or threshold | The gate only runs a reviewed harness: the library's own, or a workspace copy whose hash an applied proposal recorded. Any other hash, or a harness that changes during a run, gives `blocked: needs-person` with both hashes named. Every verdict line carries its check's hash, and a check's hash covers the checks' source, so a changed check shows in every verdict. | HE7 (`tests/gate.rs`): a relaxed threshold, an unreviewed workspace copy, a mid-run change | **Built.** Residual: see HT9 for the approvals file |
| HT2 | **Green theater:** a gate that can't fail | Every built-in check ships one good example and at least one planted defect per rule; `sy harness checks` runs them and exits 1 on a miss or a false fire | HE6: 12 checks, 23 planted defects, 0 misses, 0 false fires | **Built** |
| HT3 | **Judge drift or sycophancy** | Judges aren't run yet (H4). A judged criterion is `not-run`, shown and never counted; a `must` waiting on a counting judge blocks for a person | HE11 (H4) | Waits for H4 |
| HT4 | **Retry farming and special-casing** | The retry cap from the harness's policy: the attempt after the cap is `blocked: retry-cap`, and the run takes no more attempts. An unchanged retry reuses the last verdict. The escape hatch is `blocked: needs-person` with the agent's reason. | HE9 | **Built** |
| HT5 | **Proposal flooding, or persuasion through proposals** | Every §4.1 field is required, or the proposal is returned before anyone sees it. The engine fills reach and self-interest; self-interest replays the proposer's own run against the changed harness. A change that relaxes a gate its proposer just failed is flagged (⚑) and asks for evidence from other runs. Retiring a `must` or `must-not` needs a reason. Past the per-day cap a proposal is held. A person applies each one. | HE8 | **Built** |
| HT6 | **Supply poisoning** | Unchanged from H1: supply resolves through the index; persona walls come with Stage 4 | Item 7, Stage 4 | Open (Stage 4) |
| HT7 | **Injection through supplied files** | The checks read the run's evidence as data: JSON parsed, Markdown matched by patterns. Nothing in evidence is executed or fetched; there is no network in the gate | Code review; HE6 | **Built** |
| HT8 | **A surface that can't block reports a pass** | Each app's row says whether it can block (`sy harness surfaces`, the Harnesses screen); only Claude Code's stop hook blocks, and every other row names CI as the floor. All surfaces end in the same gate | HE10 (`tests/surface.rs`) | **Built (H3)** |
| HT9 | **A forged verdict or approval:** an agent writes a run record, a decision or the approvals file | Verdicts are written by the CLI and the service only, outside the workspace (`<state>/<workspace>.runs/`), and checked against the verdict schema. `sy harness decide` refuses without a terminal and asks for the criterion id to confirm. | `decide` refuses a pipe (checked by hand, 2026-10-23) | **Partial.** An agent with a shell can still write those JSON files, or fake a terminal. H3 moved person decisions into the app's review (the Harnesses screen). Signing waits on the device key (D72), whose providers wait on code signing (D142) |

## What stays as it was

- The proposal flow (D114): a harness proposal is an ordinary saved proposal with its diff, applied and undone with `sy apply` and `sy undo`, or in Health.
- The writer's rules: compare and swap, all or nothing, inside the workspace only.
- Nothing in the gate touches the network or runs workspace scripts. A check id with no built-in check goes to a person; binding workspace tools through the tool runner is later work.
