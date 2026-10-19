---
name: close-out
description: "Checks finished work before it's called done: against the request, then the workspace's own checks. Use after producing anything, or when asked whether something is done."
metadata:
  tier: cross-cutting
  triggers: "is it done, check this, close out, before we ship"
---

# Close-out

Run this after producing work, before saying it's done.

1. **Against the request.** List what was asked; mark each part done, partly done or not done.
2. **The workspace's checks.** Run `sy check .` when `sy` is installed, and fix what it finds that this work caused.
3. **Say it plainly.** What you checked, what passed, what you didn't check and why. Never call unchecked work verified.

When the same problem turns up twice, write it down as a check or a rule (see `01-frameworks/skill-authoring.md`), so it's caught next time without you.
