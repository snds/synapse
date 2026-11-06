---
name: session-end
description: "Closes a session: rewrites the project's baton so the next session starts exactly where this one stopped, and adds a short entry to the session log. Use at the end of a session or before handing off."
metadata:
  tier: cross-cutting
  triggers: "end the session, wrap up, hand off, save where we are"
---

# Session end

1. **Rewrite the Live handoff** in the project's `SESSION-STATE.md`: focus, working set, last action, next action, open decisions, blocked on. Replace stale lines; don't append to them.
2. **Keep it small.** A baton over 12 KB moves its older history to `history/YYYY-MM.md` beside it, word for word.
3. **Log the session:** two or three lines at the top of `06-context/session-log.md`: the date, what changed, what's next.
4. **Durable things go home:** a lasting fact to `06-context/memory/`, a choice and its reason to `06-context/decisions/`, a lesson to `08-knowledge/`.
5. **Changes due a verdict:** run `sy changes check . --write`. It runs each due change's test and adds the verdict as a new line in `06-context/change-ledger.jsonl`. List each one marked for the owner in the log entry, with its `id` and its guess. Without `sy`, find the changes whose `window_days` have passed with no closing verdict, run their tests yourself, and add the verdicts by hand.
