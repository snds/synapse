---
name: session-end
description: >-
  Close out a work session so nothing is lost and the next session (on any device, any
  AI) can resume cleanly. Use when the person says "end of session", "wrap up", "done for
  today", "save my work", "let's stop here", or asks to record/checkpoint the session.
  You drive the tools — the person never runs a command.
triggers:
  - end of session
  - end session
  - wrap up
  - done for today
  - save my work
  - checkpoint the session
  - let's stop here
---

# Session close-out — harvest, save everywhere, then record

Run this when a work session ends. The goal: **nothing generalizable is lost, every open
project can be resumed, and the session is recorded with attribution.** Do the judgment
steps yourself, then let `wsx` do the mechanical write. Never ask the person to type a command.

## 1. Harvest generalizable insight → `08-knowledge/`
Did this session produce something durable — a pattern that worked, a hard-won constraint,
a piece of research worth not repeating? If so, write ONE entry per insight in
`08-knowledge/`, following `06-context/conventions.md` (open with `## For future agent`; mark
each claim timeless / dated / pointer; use typed `relations:` edges). If nothing durable
came up, skip — don't manufacture filler.

## 2. Update EVERY open project's live handoff
For each project with a `07-projects/<name>/PROJECT.md`, update its **live handoff**: what
changed this session, the current state, and the single next action to resume from. A
future agent should be able to pick up from that block alone. (`wsx session end` lists the
open projects for you.)

## 3. No active project? Capture loose ends in `06-context/open-threads.md`
If the session wasn't tied to a project, put anything worth carrying forward — an
unfinished idea, a question to revisit, a decision you're still weighing — into
`06-context/open-threads.md` so it isn't stranded in a fragment.

## 4. Record durable decisions
A load-bearing choice belongs in `06-context/memory/` (atomic) and/or an ADR in
`06-context/decisions/` — not just the session summary. Do this for anything you'd be annoyed
to see silently reversed later.

## 5. Write the attributed session fragment (mechanical)
Now record the session. Pass what you know; `wsx` stamps the machine and folds it in:

```bash
python3 wsx.py session end \
  --summary "<1–3 lines: what happened>" \
  --next "<the next action to resume from>" \
  --surface "<claude-code | cursor | …>" --agent "<model/agent>" \
  --project "<project(s) touched, or omit>"
```

This writes a conflict-free fragment (`06-context/sessions/<id>.md`) with Agent · Surface ·
Machine, then `compact` folds it into `06-context/session-log.md` (newest-first). Disjoint
fragments never collide across your devices or parallel agents.

## 6. Sync
Finally, `python3 wsx.py sync` to commit + push (if a remote is set).

## Ground rules
- You run the tools; the person never opens a terminal.
- Respect the privacy wall: never surface `06-context/personal.md` unless asked.
- Steps 1–4 are judgment (you do them); step 5 is the mechanical record. Don't skip 1–4
  and just write a bare summary — the point is that insight and handoffs are saved too.
