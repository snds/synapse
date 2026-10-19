---
name: self-improve
description: "Correct (run a detector), heal (smallest broken edge), or improve only if a cold agent will use it. Git is the sync."
triggers: [self-improve, heal the graph, mint a detector, correct this miss]
kind: hub
hub: self-improve
role: orchestrator
level: intermediate
source: generated
detector: health
---

# Self-improve — correct, heal, then maybe mint

## For future agent
- **TL;DR:** Detector first. Smallest broken edge second. Mint a skill only if a cold
  agent on another device will load, find, or prove something new.
- **Key claims:** git is the sync; nightly jobs must not invent skills; an essay with
  no load edge is not an improvement.
- **As of:** scaffold · **Status:** current

## When to use
A miss, an orphan, a silent hub, a knowledge note with no Triggers line, a produce with
no detector. Also when the person asks the vault to get smarter.

## How to do it
1. Correct — run the named detector (`wsx health`, `wsx lint`, `wsx reach`,
   `wsx dispatch`). If it is red, stop minting and fix that.
2. Heal — the smallest broken edge: add a trigger, a Related link, a knowledge
   Triggers line, a dest bind. Prefer one edge over a new file.
3. Improve — mint a skill or script only when the next cold agent will use it
   (trigger-routable, detector exists, not a dump into always-on adapters).

## Anti-patterns
- Inventing hubs from training data.
- A cron that authors skills overnight.
- Pasting close-out into every new SKILL.md instead of governed_by.
