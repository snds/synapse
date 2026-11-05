# Create's templates (Stage 3 item 9, D105)

The files every workspace `sy create` makes start from: generic patterns only, never anyone's personal or employer content. `{{key}}` is filled from the profile (`crates/sy-plan/src/create`). The name ledger and the employer-substance check run on this folder in CI (U9).

| File | What it is |
|---|---|
| `AGENTS.md` | The workspace's contract: what it is, what to read first, how skills are found, how to write |
| `adapter.md` | The pointer every agent app's own file holds (`CLAUDE.md`, `GEMINI.md`, Cursor, Copilot, Windsurf) |
| `skill-authoring.md` | The rule for every skill: the defaults the first scan taught |
| `conventions.md` | How notes, memory, decisions and batons are written |
| `baton.md` | A project's `SESSION-STATE.md`, with its Live handoff |
| `skills/*.md` | The pattern skills every workspace gets: session start, close-out, plan-ahead, session end, self-improve |
