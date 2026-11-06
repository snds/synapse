---
name: self-improve
description: "Records why each change to this workspace was made and how to tell later if it helped, so the workspace improves instead of only growing. Use after adding or changing a skill, rule, route, check or knowledge entry."
metadata:
  tier: cross-cutting
  triggers: "self-improve, record the change, did that help, change ledger"
---

# Self-improve

Each change to this workspace is a guess that it will help. Write the guess down, with a way to test it, so it can be checked later.

1. **Write the guess as one sentence:** "If I add X, the next agent will load, find or prove Y." If adding X or not changes nothing you can name, don't add it.
2. **Pick the cheapest test that proves it:**
   - `route`: a sentence that should now load the right skills, in order. List any skill it must not load in `forbid`.
   - `repeat`: the same problem, named as a short slug, doesn't come back.
   - `cost`: a token number, such as what every session reads at start, stays within a set amount of today's value. Use it for any change to a file read at every session start, and add `baseline` with today's value from `sy changes floor .`.
   - `none`: only when no test can prove the guess. Then only the owner can close it.
3. **Add one line to `06-context/change-ledger.jsonl`**, below the last line. Its fields are `kind` (`change`), `id` (a short slug), `ts` (UTC, like `2026-11-05T15:12:21Z`), `ref` (the commit or path), `class`, `guess`, `test`, `window_days` (14 unless there's a reason), and `surface`, `family` and `device` (who made it). Add `fires` with the paths that show the change in use, such as a new skill's `SKILL.md`. Run `sy check .` afterwards: it refuses a line that doesn't match the ledger's schema.
4. **Never edit an old line.** A correction is a new line. A verdict (`holds`, `probation`, `regressed` or `dead`) is also a new line. It names the change's `id`, the `evidence` in one line, and `by`: `check` when a test decided it, `owner` when the owner did.
5. **Never grade your own change alone,** and never change a test or a window to make a verdict pass. A regressed or dead change becomes a question for the owner, never a silent undo.
