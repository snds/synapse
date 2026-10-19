---
name: close-out
description: "After a produce: run a named detector or honest-skip. Never write done/verified without it."
triggers: [close-out, self-test this, prove this is done, named detector]
kind: hub
hub: close-out
role: orchestrator
level: intermediate
source: generated
detector: verify health
---

# Close-out — prove it, then call it done

## For future agent
- **TL;DR:** No done / verified without a named detector or an honest skip.
- **Key claims:** self-test first; page the human only if that fails; never paste this body into every hub (governed_by + invoke).
- **As of:** scaffold · **Status:** current

## When to use
The person just produced something (a file, a design, a migration, a skill) and wants
to stop. This skill is the gate. Session-end (wrap up the day) is a different skill.

## How to do it
1. Name the detector this produce already has (`detector:` on the producer hub, or
   `python3 wsx.py dispatch <hub>`).
2. Run it. Non-zero exit means not done. Do not rewrite the failure as a paragraph of confidence.
3. If no detector exists and you cannot mint a cheap one the next cold agent will actually
   run, honest skip — say so, and page the human. Do not invent looks-good.
4. Only then record the session / ship the file.

## Anti-patterns
- Pasting this checklist into every hub.
- LLM-as-judge as a merge gate.
- Claiming done because the files parse (well-formed is not reachable).
