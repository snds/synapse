---
title: Review context
type: plan
project: 26-synapse
status: built 2026-10-23 for hub depth, every proposal, the compiler's plans and harness proposals; D136 confirmed by Sean 2026-10-23
updated: 2026-10-23
---

# Review context

**TL;DR:** Every change the engine or an agent puts up for review brings the lateral context that
change needs to be judged: what else points at or loads the thing, what it duplicates or resembles
(with the passage), the decision that governs it, what routing or token cost changes, and recent
edits by others. The engine also decides **when a change needs none**, and says so in one line, so a
typo fix isn't buried in context and a move of meaning isn't approved blind.

**Status:** Sean, 2026-10-23: "when a change needs review, as part of any recommendations relevant
lateral context to support the change may be required. While I won't say it's a hard requirement, it
would be good to have the system be flexible enough to understand where an improvement might need
supporting information and when it doesn't." Built first in hub depth (`sy routing hubs`, plan 11 §7).
The same rule is in the workspace's preferences, so agents follow it on every surface.

---

## 1. The judgment: when context is needed

A change needs context when judging it means knowing something the diff doesn't show. The engine
reads that from the change itself:

| Signal | Needs context | Why |
|---|---|---|
| Text moves, merges or is removed | yes | What else points at it, and whether the destination already says it |
| A routing field changes (triggers, hub, area, chain) | yes | Which requests load something different, and the token cost |
| Something others depend on changes (a fact's home, a harness criterion, a hub section) | yes | Who depends on it (the facts impact review, a harness's reach) |
| It contradicts or touches a recorded decision | yes | The decision, linked |
| A file someone else edited recently | yes | The recent edits, so the review doesn't undo them |
| An exact copy of what the target already holds is removed | no | Nothing else changes |
| Formatting, a typo, a regenerated file, a mechanical fix the checks prove | no | The checks are the context |

"No" is stated, not silent: one line saying why none is needed. Context is capped and ordered by
what bears on the decision; nearby but irrelevant material stays out.

## 2. What context is made of

| Part | Source in the engine | Built |
|---|---|---|
| **Evidence:** the shared passages (common five-word runs) or the terms that carry a shared subject; for something no spoke owns, the nearest one | `sy-route::hubs` | 2026-10-23 |
| **Loads:** how many skills' chains bring a hub in, so a section loads with each of them | the router's chains | 2026-10-23 |
| **Referrers:** files that point at the section's anchor or heading | a workspace scan (the index later) | 2026-10-23 |
| **Governing notes:** decision and memory notes that name the hub or the target | a workspace scan (the index later) | 2026-10-23 |
| **Routing impact:** an added trigger another skill already owns or that fires on an everyday sentence; a removed trigger that stops one of the owner's routing cases or leaves the skill with none; a hub, area or chain field that changes once the registry is rebuilt | `sy-route::review` | 2026-10-23 |
| **What points at removed text:** files linking to a removed heading's anchor or a removed file | `sy-route::review` | 2026-10-23 |
| **Decisions that name it:** decision notes naming a changed skill | `sy-route::review` | 2026-10-23 |
| **Recent commits:** the last three commits in 14 days to each changed file | git | 2026-10-23 |
| **Dependents:** fact views and slots (the impact review), harness reach (plan 09 §4.1) | `sy facts impact`, `sy-harness` | exist; shown in their own flows |
| **Routing impact by replay:** every request whose load set changes, before and after a rebuild, with the token delta | `sy routing test` on both trees | later |

## 3. Where it applies

1. **Hub depth** (built): each movable section of `sy routing hubs` carries a `context` with
   `needed`, `reason`, evidence, loads, referrers and governing notes; the text output shows them
   under the flag.
2. **Every proposal** (built): `sy_route::review::context(root, edits)` reads a proposal's changes
   and returns `needed`, `reason` and the parts. The service's `proposal` answer carries it, so
   every fix in Health shows it: check fixes, drafted fixes and agent fixes (D114) alike. The app
   shows a "What to weigh" section above the change when it's needed, and the one-line reason
   when it isn't. `sy propose` and `sy facts … impact` print it beside the diff and in `--json`.
3. **The compiler's plans** (built 2026-10-23): `sy harness accept` prints each proposal's
   context beside it, and `--json` carries it; in the app they're ordinary proposals, so Health
   shows it as for any other.

**No context needed** reads: regenerated files, formatting only, new files nothing points at yet,
or small edits (three changed lines or fewer) that touch no routing field and remove no heading.
4. **Harness proposals** (plan 09 §4.1; built 2026-10-23): any proposal that writes a
   `harnesses/<id>.json` always needs context, and gets three parts from `sy-harness::review` on
   top of the router's: **what changes** (criteria added, retired or changed, with each check and
   threshold before and after, and the version); **where it relaxes the gate** (a `must` or
   `must-not` retired or made a `should`, a measured check handed to a judge, a person or nobody,
   more retries; thresholds are listed, not judged, since whether a higher number is looser depends
   on the check); and **runs it would change** (the last 20 runs of that harness whose evidence is
   still there, replayed against the change without saving, and the ones whose verdict differs).
   `sy harness propose`, the service's `proposal` answer and so the app's "What to weigh" all show
   it. The agent can't set any of it.

## 4. Decision

| # | Decision | Why | Alternatives |
|---|---|---|---|
| D136 | **Confirmed by Sean 2026-10-23; built:** every change put up for review carries engine-built lateral context when the change needs it, and a one-line "no context needed" with the reason when it doesn't. The judgment reads the change (moves, routing fields, dependents, decisions, others' edits); context is capped to what bears on the decision | Sean, 2026-10-23: supporting information where an improvement needs it, flexibly, not as a hard rule | Always attach everything nearby; never attach; let each proposer decide alone |
