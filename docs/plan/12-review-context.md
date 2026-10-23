---
title: Review context
type: plan
project: 26-synapse
status: first part built 2026-10-23 (hub depth); D136 proposed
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
| **Routing impact:** the requests whose load set changes, and the token delta, before and after | `sy routing test` on both trees | next |
| **Dependents:** fact views and slots (the impact review), harness reach (plan 09 §4.1) | `sy facts impact`, `sy-harness` | exists; to attach |
| **Recent edits:** other sessions' commits to the same files | git | next |

## 3. Where it applies

1. **Hub depth** (built): each movable section of `sy routing hubs` carries a `context` with
   `needed`, `reason`, evidence, loads, referrers and governing notes; the text output shows them
   under the flag.
2. **Every proposal** (next): `sy-write`'s `Proposal` gains a `context` filled by the engine from
   the changes, with the same judgment, shown above the diff in Health and the CLI.
3. **The compiler's plans and agent fixes** (next): an accepted supply plan's proposals and an agent
   fix (D114) carry it too.
4. **Harness proposals** (plan 09 §4.1): Reach and Self-interest are already engine-filled; review
   context adds the rest, and the agent can't set the engine's parts.

## 4. Decision

| # | Decision | Why | Alternatives |
|---|---|---|---|
| D136 | **Proposed; first part built:** every change put up for review carries engine-built lateral context when the change needs it, and a one-line "no context needed" with the reason when it doesn't. The judgment reads the change (moves, routing fields, dependents, decisions, others' edits); context is capped to what bears on the decision | Sean, 2026-10-23: supporting information where an improvement needs it, flexibly, not as a hard rule | Always attach everything nearby; never attach; let each proposer decide alone |
