# Session rules over their life

A session rule is an extra line Synapse adds to session start, after a fix, when agents need more guidance.
Every session pays for it, so each rule has three limits and has to keep earning its place.
This is Stage L item L3.8 ([plan 18 §3.3](../plan/18-workspace-layers.md#33-the-workspace-contract-at-session-start), threat T1, D240).
How the rules reach `AGENTS.md`, and the 300-token budget, are in [session-start.md](session-start.md).

## The three limits

- **A token budget.** The rule's line must fit its own `budget_tokens`, and all of session start must fit 300 tokens.
- **A scope.** The whole workspace, one project, or one surface.
- **An end date.** At most a year out. On that date the rule stops showing.

## Where the records live

- Rules and notices are records in the workspace, in git: `.sy/session-rules/<id>.json` and `.sy/notices/<id>.json`.
- Git carries them to every device, so every device makes the same contract section from the same records.
- `sy contract` and `sy rules` read them from there. `sy contract --records <dir>` still reads another folder.
- Each record is checked against its schema before anything uses it.

## Each rule is judged

- Adding a rule writes two records in one proposal: the rule, and a row in the change ledger (`06-context/change-ledger.jsonl`, [plan 16](../plan/16-change-evaluator.md)).
- The row says what the rule should change (the guess) and how to tell (the test).
  - With `--pattern`, the test is `repeat`: the rule holds while that mistake doesn't come back.
  - Without one, the test is `none`: only the owner can say it holds.
- The row's `origin` is `correct` and its `class` is `rule`. Its window ends on the rule's end date, so the verdict is due when the rule ends.

## Review: retire or renew

`sy rules review` decides each rule in force, from the change evaluator's verdict on its row.

| When | Verdict | What happens |
|---|---|---|
| Any time | regressed or dead | The rule retires now. |
| On or after the end date | holds | The rule runs one more term, as long as its first, under a new ledger row. |
| On or after the end date | probation, or no verdict | The rule retires. |
| Before the end date | holds, probation or none | Nothing. |

- A verdict the ledger already records (by the evaluator's check or by the owner) counts first.
- When the end date has come and the row is still open, the evaluator runs the row's test then. Its verdict goes into the ledger in the same proposal.
- A workspace with its own evaluator (`09-tools/change-ledger.py`) is never evaluated here. Only what its ledger records counts.
- A renewed rule proves itself again each term. It never lives on one old verdict.
- Every change is one proposal: the rule records, the ledger rows and the contract section. `sy apply` and `sy undo` take it.

## The check

`sy check` reports rules that need a review:

- `session-rules.ended`: past its end date, but its record still says active.
- `session-rules.verdict`: still in force, but its row was judged regressed or dead.
- `session-rules.unjudged`: no ledger row, so nothing can say it holds.
- `session-rules.records`: a record that fails its schema.

## Commands

```sh
sy rules list <workspace>
sy rules add <workspace> <id> --text "<rule>" --budget 20 --scope project:warpcore \
  --ends 2027-02-14 --guess "If agents read this, <what changes>." --pattern <slug>
sy rules review <workspace>
```

`--today` sets the date for all three. `--device` names this machine in the ledger rows.

## Notices: who has seen one

- A notice's record lives in the workspace, like a rule's. It is written with the correction it announces.
- Marking a notice seen happens at every session start, so it isn't a workspace write. It would be one proposal per session.
- So "seen" is Synapse's own state on each machine: a table in the hub's live state (`hub.sqlite`, [hub.md](hub.md)).
- The notice block reads the seen marks and fills the record's `seen_by` from them.
- Until the hub syncs between devices, a notice clears only on the machine that showed it.
- The table is `notices_seen` (`sy_hub::seen`). `sy prime` records the ids `session_start` shows (L5.2, [app-setup.md](app-setup.md)). Syncing the marks comes with the event stream and transport (L5.8, L5.9).

## The code

`sy_surface::rules` decides (pure, no writes); `sy_harness::changes::judge` gives the verdict; `sy_check::rules` is the check; `sy rules` puts them together.
