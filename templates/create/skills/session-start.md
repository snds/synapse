---
name: session-start
description: "Opens a session: reads the workspace's hot facts, the project's baton and the top of the session log, then says where things stand. Use at the start of a session or when asked where things are."
metadata:
  tier: cross-cutting
  triggers: "start a session, where are we, where did we leave off, what's next"
---

# Session start

1. Read `06-context/CRITICAL_FACTS.md`.
2. Find the project in question. Read its `SESSION-STATE.md` Live handoff block, and nothing older unless it's needed.
3. Read the top of `06-context/session-log.md`.
4. Say, in a few lines: what was done last, what's next, what's waiting on a decision.

Don't read whole logs or every project. If no project is named, list the projects with a one-line state each, from their batons.
