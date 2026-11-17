# Course corrections

Stage L item L3.7, [plan 18 §3.3](../plan/18-workspace-layers.md#33-the-workspace-contract-at-session-start) and [§5.3](../plan/18-workspace-layers.md#53-organising-rules-and-course-corrections), D245. Screens SY-51 and SY-11. Security review LS7.

**In short:** a course correction is a proposal Synapse's agent makes to keep the workspace in line with its rules.
It names the rule it serves, it never touches a project's files, and it is announced.
When a person applies it, a notice is written beside the change, in the same write.
The next agent in the notice's scope sees it once at session start: what changed, why, and what to do differently.
Then its directions are proposed again, so agents can still find what moved.

## What makes a proposal a correction

Every proposal Synapse's agent makes with origin `correct` (the default) is a correction.
That covers edits, new files, issue fixes, retirements, moves and harness proposals made through the MCP tools.
Each one carries three things:

- **The rule it serves.** Synapse's harness (L1.4) already refuses a change that names no real workspace rule. The notice repeats the rule, so the agent reading it knows why.
- **Synapse's fence.** A correction is refused when it is saved, and again when it is applied, if it changes a project's files (LS7).
- **A notice.** Checked against the `notice` schema's limits when the proposal is saved.

Other origins (`grow`, `combine`, `adopt`, `drift`) are not corrections and carry no notice.

## The notice

`propose_change` and `propose_retire` take an optional `notice` argument:

```json
{"changed": "Moved 2 notes from 26-synapse to 08-knowledge",
 "why": "Lessons that outlast a project belong in 08-knowledge.",
 "do": "Save lessons there, and ask directions(\"figma\") to find them.",
 "scope": "project:26-synapse"}
```

- Each line is flattened to one line and cut at 200 characters.
- What the agent leaves out is written for it: `changed` from the title, `why` from the first sentence of the reason, `do` as "Follow `<rule>` when you write here."
- `scope` is `workspace` (the default), `project:<name>` or `surface:<name>`. Only sessions in that scope are told.
- A notice that would push session start past its 300 tokens (X2) is refused before anything is saved. The error names the notices or rules to clear.

## When it is applied

`sy_write::ledger::apply`, which the app, the service and `sy apply` all use, writes three things in one all-or-nothing write:

1. the correction's own changes;
2. its change-ledger row (L1.5);
3. its notice, at `.sy/notices/<day>-<slug>.json`.

A correction that also changes `sources.lock` gets the lock's stamp too (L2.6), in the same write.

The notice is finished at that moment:

- its id is the day and a slug of the title, with a number after it if that name is taken;
- `created` is the apply's time;
- `change` names the ledger row;
- `paths` lists the files the correction left in place (up to 12).

The applied proposal keeps the notice among its changes.
So **undo** and **revert** (`ledger::revert`, L2.6) take the notice out with the rest, the lock's stamp included, and the ledger row gets its closing verdict as usual.

`sy prime` shows the notice once to the next session in its scope, then marks it seen in the hub ([session-rules.md](../model/session-rules.md#notices-who-has-seen-one)).

## Directions after a correction

A correction that moves, adds or edits files leaves some directions pointing at old paths or old bytes.
The `directions.stale` check (X8) would catch them at the next parse.
Instead, right after a correction is applied, Synapse proposes them again:

- `sy_direct::corrections::save_follow_up` reads the workspace fresh and proposes the route files of the folders the correction touched.
- Those are every folder above a touched path, and every folder whose route file has a direction that steps on one.
- The follow-up is a separate proposal, linked by its `follows` field to the correction. It carries the correction's fence and no ledger row of its own.
- None is saved when nothing would change.

The app's `apply` answer names it as `follow_up`; `sy apply` prints how to apply it.

## The log (SY-51) and the record (SY-11)

The service's read-only `corrections` method returns `CorrectionsView`: every correction, newest first.

- Every notice in `.sy/notices/`, from any device, counts as applied.
- A correction this device applied and then undid shows as `undone`.
- Each row has its notice exactly as the agent sees it (`card`, from `sy_surface::contract::notice_block`) and its token cost.
- `read_by` comes from this machine's seen marks in the hub.
- `directions` says whether the follow-up was applied (`updated`), waits for review (`waiting`), or wasn't needed (`current`).

In the app, Checks › Corrections (`/health?tab=corrections`) draws SY-51: chips for all, not read yet and each project told; the log table; and the chosen correction's record beside it.
The record carries SY-11's fields (rule, why, who is told, directions), the notice as a code block, who has read it, and Undo.
"Ask about this" opens the chat; scoping it to the correction is left for the chat's owner (L1.3).
SY-11 as a page of its own (the full session-start card the agent received, with the hub line and pending count) isn't built: the service doesn't keep each session's whole card, only the seen marks.

## Where the code lives

- `crates/sy-write/src/correction.rs`: `compose`, `check`, `written`, `keep`, `touched`.
- `crates/sy-write/src/store.rs`: `Saved.notice`, `Saved.follows`, `Meta.notice`.
- `crates/sy-write/src/ledger.rs`: the notice written in `apply`.
- `crates/sy-direct/src/corrections.rs`: `folders`, `follow_up`, `save_follow_up`.
- `crates/sy-service/src/corrections.rs`: the MCP notice argument, the budget check, the log.
- `crates/sy-service/src/mcp/`: `notice` on `propose_change` and `propose_retire`.
- `app/src/places/checks/corrections/`: SY-51.

## Tests

- `cargo test -p sy-write correction`: the notice is written with its change and undone with it; a project file is refused (LS7); only `correct` changes carry notices; no proposal writes a notice itself.
- `cargo test -p sy-direct --test corrections`: an edit and a move are each followed by exactly their folders' route files, after which no direction is stale.
- `cargo test -p sy-service corrections`: the budget refusal, the follow-up, the log, read marks and undo.
- `cargo test -p sy-service l3_7`: through MCP, end to end, with the LS7 refusal.
- `npm test` in `app/`: the log's words, chips and address.
