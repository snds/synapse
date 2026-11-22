---
lifecycle: define
# profile: personal repos only, and it may only tighten the context table's profile
---

<!-- Clean-room template for <repo>/PROJECT.md. Render it with `python3 09-tools/intent-run.py init --frame --repo <path>`; `--neutral` drops every ws-only line. Grammar: 02-shared-references/intent-spec.md (Project intent). Labels and tiers: framework #04. -->

## Project intent

### Problem & audience

People who work with AI agents across several apps keep their memory, rules, skills and tools in plain files, and those files drift: duplicates, stale directions, skills nobody finds, tools wired differently in each app. Synapse keeps that workspace in the right shape for agents. It shows the workspace and lets a person manage it, runs health checks on its own with no agent needed, offers the best path to skills, tools and context, and generates and supports harnesses and tools. It is a desktop app and tray service for Mac and Windows.

**Who has it:** three people, from the most common ([docs/personas.md](docs/personas.md)): P1, a moderately technical early AI user; P2, a practitioner who knows some agentic workflows (Sean today); P3, an expert. Synapse works alone, and works best with Warpcore, which runs and coordinates the agents ([D277](docs/plan/decisions.md#d277); Warpcore's D15).

### Knowns & unknowns

| claim | label | tier | evidence | decision rule |
|---|---|---|---|---|
| An agent reaches the right file in fewer tokens from Synapse's directions than from hand-written route files | known | T1 | Exit test X10 passed 2026-11-16 ([STAGE-L.md](docs/stage-l/STAGE-L.md#exit-tests)) | Keep directions as the default route. If a later routing run regresses, Health's routing suite fails and the change is a decision. |
| A workspace kept in shape by checks alone, with no agent running, stays usable for agents | inferred | T3 | Stage 3 scorecard on T1c, 6 of 12 pass ([SCORECARD.md](docs/stage-3/SCORECARD.md)); Stage L's checks | If the two-week trial (X19) ends with no accepted proposal, rework the growth loop before phase L8 ships. |
| People want a separate brain manager beside Warpcore, not one app that does both | assumed | T5 | Sean's answer recorded as D277; no user test yet | If P1 testing of Warpcore with Synapse shows confusion about which app does what, move more screens into Warpcore. |
| Coordination can move to Warpcore as a change of owner, with no rewrite | inferred | T4 | `sy-hub` is one Rust crate; the integration spec in Warpcore's research | If the crate split (L8.1) takes more than 10 days or breaks X13–X15, stop and re-plan with Sean. |
| Overlap detection needs a local embedding model at real workspace scale | unknown | T5 | The thresholds were tuned on Synapse's own test set (Stage L) | If precision on a real workspace falls below 90% with today's method, adopt a local model (plan 18). |

Labels: known, inferred, assumed, unknown, conflicted. Tiers: T1 evidenced, T2 industry-supported,
T3 single high-value signal, T4 expert judgment, T5 preference or untested assumption.

### Out of scope & later

- **Not Synapse's job (D277, Warpcore D14):** running or hosting agents; the session board; locks between sessions; pairing devices; phone approvals. These move to Warpcore after Stage L's device checks (phase L8).
- **Later:** the public name (D37, D43: after a trademark check); a hosted relay for other people, and paying for it; a phone app of Synapse's own.
