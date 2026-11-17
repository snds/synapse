# The contract section and the notice block

Synapse adds two things to the start of every agent session.
Both are generated from typed records, never from pasted text.
This is Stage L item L0.5 ([plan 18 §3.3](../plan/18-workspace-layers.md#33-the-workspace-contract-at-session-start), D240, D245, security review LS6).

## The two parts

- **The contract section** is a marked block at the end of the workspace's `AGENTS.md`.
  It lists the session rules in force.
  Every surface that reads `AGENTS.md` gets it, even with Synapse closed.
- **The notice block** is a short part of the session-start card.
  It lists the course corrections that no agent in this session's scope has seen yet.

## Where they come from

- A **session rule** is a `session-rule` record ([schema](../../schemas/v1/session-rule.schema.json)).
  It carries a token budget, a scope and an end date.
  It shows while its state is `active` and its end date hasn't come.
  On the end date it stops showing.
- A **notice** is a `notice` record ([schema](../../schemas/v1/notice.schema.json)).
  It says what changed, why, what to do now, and which rule it serves.
  It shows to sessions in its scope until one of them has seen it.
- The records are JSON files in the workspace: `.sy/session-rules/` and `.sy/notices/`.
  `sy contract` reads them from there, or from the folder named by `--records`.
  Each file is checked against its schema first.
- How a rule is added, judged, renewed and retired is in [session-rules.md](session-rules.md) (L3.8).

## What the section looks like

```markdown
<!-- sy:begin contract sha256:… (generated from session rules; a hand edit here is replaced) -->
## Session rules from Synapse

- In Figma, place library components; never draw shapes by hand.
- In project warpcore: Keep the Live handoff to the newest five entries.
<!-- sy:end contract -->
```

- Workspace rules come first, then project rules, then surface rules.
- A rule for one project or one surface says so at the start of its line.
  The file is shared, so an agent elsewhere can skip it.
- The same records always give the same bytes.

## The budget (exit test X2)

- Session start costs every session, so it has a hard limit: 300 tokens.
- That limit covers the section plus this session's notice block, markers included.
- Each rule's line must also fit its own `budget_tokens`.
- Tokens are estimated as bytes divided by 4, rounded up.
  That is the workspace harness's own estimate.
- When something doesn't fit, nothing is cut.
  The command stops with an error that names the records to retire or clear.
  Notices come first, oldest first. Then rules, the soonest-ending first.

## Safety (LS6)

- Only the engine writes the section, and only from records that pass their schema.
- Each record's text becomes one plain line.
  Line breaks become spaces.
  Hidden and direction-changing characters are dropped.
  `<`, `>` and `&` are escaped.
  So a record can't close the block, open a comment or add a heading.
- The begin marker holds a hash of the block's body.
  If someone edits inside the block by hand, the hash no longer matches.
  `sy contract show` reports it, and the next plan replaces the edit.
- A file with two sections, or a section without its end marker, is refused.
  The writer won't guess which bytes belong to the block.

## Writing it

- Every write is a proposal you review and apply, like any other workspace change.
- The proposal places the block after your text the first time, then replaces it where it is.
- Every byte outside the block stays: your text, the byte-order mark and the line endings.
- When no rule is in force, the proposal takes the block out.
- `sy undo` puts the file back exactly as it was.

## Commands

```sh
sy contract show <workspace> --project warpcore --surface cursor
sy contract plan <workspace>
sy apply <workspace> <proposal>
sy undo <workspace> <proposal>
```

- `show` prints what a session gets, its token count and the state of the section in the file.
- `plan` saves the proposal. `--today` sets the date; `--file` names another contract file.

## Settled since

- The records live in the workspace, in `.sy/` (L3.8, [session-rules.md](session-rules.md)).
- A notice's "seen" marks are Synapse's state on each machine, not a workspace write. They go in the hub's live state; the session-start hook records the ids `session_start` shows (L5.2). See [session-rules.md](session-rules.md#notices-who-has-seen-one).

- Notices are written by course corrections when they are applied (L3.7, [corrections.md](../stage-l/corrections.md)).
- The session-start card's wiring is `sy prime`, run by each app's session-start hook (L5.2, [app-setup.md](app-setup.md)).

The code is `sy_model::notice` (the record types) and `sy_surface::contract` (the generator).
