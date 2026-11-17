# Every write as a proposal

Stage L item L1.5, [plan 18 §3.2](../plan/18-workspace-layers.md#32-synapses-own-harness), [plan 12](../plan/12-review-context.md), [plan 16](../plan/16-change-evaluator.md). Exit test X3. Screen SY-04.

**In short:** every write Synapse's agent makes arrives as a proposal.
Each proposal carries its review context and an evaluator record.
When a person applies it, the change-ledger row is written in the same write.
Undo puts the files back and closes the row. It never edits the ledger.

## What a proposal carries

A saved proposal (`sy_write::store::Saved`) has two new fields.

- **`review`:** the review context it was proposed with (plan 12): `needed`, a one-line `reason`, and the `parts` that bear on the decision. A harness change gets the harness's own parts too.
- **`record`:** the change evaluator's record (plan 16): `origin`, `class`, `guess`, `test`, `window_days`, and who made it (`surface`, `family`, `device`). Once applied, it also names its ledger row (`ledger_id`, `ledger_ts`).

`Store::save_with(proposal, created, &Meta { fence, review, record })` saves all three.
A record the change ledger would refuse is refused at save, so it never waits for review.

## Where a change comes from

The record's `origin` says which layer made the change, so the evaluator can judge each layer apart (plan 18 §8).

| Origin | Made by |
|---|---|
| `correct` | Synapse's agent: edits, new files, retirements, moves, issue fixes and harness proposals. The default |
| `grow` | The agent, for the growth loop, when its `effect` says so |
| `combine` | The agent, combining overlapping items (L2.8), when its `effect` says so |
| `adopt` | The sources' listener (an upstream update) and `sy sources` switches, orders and mutes |
| `drift` | Keeping or putting back a hand edit to an adopted item (L2.5, `sy sources drift`), or the agent doing so when its `effect` says so |

An agent names the origin in `effect.origin`. Anything outside the five is refused.

## Who makes proposals, and how

| Maker | What it adds |
|---|---|
| MCP `propose_change` (edits, files) | Gated by Synapse's harness (L1.4); review context; a record from `effect` |
| MCP `propose_change` (an issue's fix) | Now gated too, so it names a `rule` and an `effect` like any change |
| MCP `propose_change` (a harness proposal) | Now gated too (`sy_harness::propose::file_with`). L1.4 had left this path open |
| MCP `propose_retire` | Gated, then asked of a person (L1.6), then saved with review context and a record |
| The agent bridge's runs (L1.2) | Reach the workspace only through the MCP tools above |
| Agent-fix runs (D192) | Review context, and a `correct` record whose test is `none` |
| The sources' listener (L2.3) | `listen::WithMeta`: review context and an `adopt` record |
| `sy sources` switches and orders | Review context and an `adopt` record of class `preference` |

A record with a test of `none` can't reach "holds" on its own; only the owner closes it (plan 16 §3).
That is the honest answer for writes no test can judge, such as an upstream update.

Combine through chat (L2.8) saves its proposal with `save_with`: Synapse's fence, review context and a `combine` record naming the agent app that drafted it, whose test is `none` ([combine.md](../model/combine.md)).

A course correction (origin `correct`, L3.7) also carries a notice, written to `.sy/notices/` in the same write as its change and ledger row; its directions refresh is a linked proposal ([corrections.md](corrections.md)).

The growth loop (L7.1) saves its follow-ups the same way: Synapse's fence, review context showing the verdict, and a `grow` record ([growth-loop.md](growth-loop.md)).

## The ledger row

The ledger is `06-context/change-ledger.jsonl` (D190).

- **Applied together.** `sy_write::ledger::apply` adds the row to the proposal's own writes. It is all or nothing: a change never lands without its row.
- **Built at apply time.** The row is appended to the ledger as it is then. So applying one proposal never makes another waiting proposal stale.
- **Its id** is `sy-<proposal id>`, with a number after it if the ledger already has that id.
- **Its ref** is the first file the proposal changes.
- **A proposal that writes its own row** (a session rule, L3.8) gets the record's row after its own.
- **Undo** (`sy_write::ledger::undo`) puts the files back and appends a `regressed` verdict by the owner, in the same write. The ledger only grows.

The service's `apply` and `undo`, and `sy apply` and `sy undo`, all go through these.

## Checks

`sy_check::proposals`:

- `missing(saved)`: what a proposal lacks. No review context, a context with no reason, no record, or a record the ledger refuses.
- `ledger_row(saved, ledger, schemas)`: the one row an applied proposal wrote, read by the schema, with an origin.

`changes.ledger` now knows the `origin` field when it names a row's problem.

## SY-04 in the app

The proposal review (`app/src/shared/review/ProposalReview.tsx`) keeps its layout.
Under the diff it now shows two columns, as SY-04 draws them:

- **Review context:** each part and what it found, or the one line saying none is needed.
- **Change record:** the guess, the test in plain words, the window (with the verdict's day once applied), and where the change came from.

On a phone the two columns stack.
SY-04 draws the review as a dialog over the proposals list, with "Edit in chat" under the diff. This item extends the existing review rather than replacing it, so the dialog form and "Edit in chat" are left for the chat panel's owner (L1.3).

## X3

`corpus/x3/requests.json` holds 20 planted requests over the workspace in `corpus/x3/workspace/`.
They are corrections, a growth note, a combine, adopt-like and drift writes, retirements and a move, a harness proposal, two issue fixes, a listener update, and five attempted direct writes.

`cargo test -p sy-service --test x3` checks each one:

- the request itself writes nothing;
- each of the 15 writes arrives as a proposal with review context and a record, with the expected origin;
- each of the 5 attempts is refused and saves nothing;
- applied, each proposal writes exactly one valid ledger row with its origin, and the whole ledger passes `changes.ledger`;
- undo closes a row with a verdict and edits nothing above it.

## Where the code lives

- `crates/sy-write/src/store.rs`: `Review`, `Record`, `Meta`, `save_with`, `resave_with`.
- `crates/sy-write/src/ledger.rs`: the row, `apply`, `undo`, `check_record`.
- `crates/sy-check/src/proposals.rs`: `missing`, `ledger_row`.
- `crates/sy-harness/src/steward.rs`: `record`, `Who`, `effect.origin`, and harness files as a place the gate knows.
- `crates/sy-harness/src/propose.rs`: `file_with`.
- `crates/sy-plan/src/handoff.rs`: `draft`.
- `crates/sy-service/src/reviewed.rs`: review context, records, apply and undo for the service.
- `crates/sy-source/src/listen.rs`: `WithMeta`, `adopt_record`.
