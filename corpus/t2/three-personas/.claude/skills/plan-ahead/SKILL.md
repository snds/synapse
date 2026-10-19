---
name: plan-ahead
description: "Before multi-step work: numbered order of operations and the first later-breaker."
triggers: [order of operations, later-breaker, what's the sequence, plan this work]
kind: hub
hub: plan-ahead
role: orchestrator
level: intermediate
source: generated
detector: lint
---

# Plan-ahead — sequence before the first edit

## For future agent
- **TL;DR:** Numbered order plus first later-breaker, printed before you touch files.
- **Key claims:** local overlay is not CI; hot files should not be parallelized; a plan that
  cannot name a breaker is not a plan.
- **As of:** scaffold · **Status:** current

## When to use
Multi-step work, two repos, a consume, a migration, anything where the second step
depends on the first being true in the environment that will run it.

## How to do it
1. Write a numbered sequence (5–9 steps). Each step is a verb plus the file or command.
2. Name the first later-breaker — the step that will fail if an earlier assumption
   is only true on this machine (CI vs local, overlay vs main, dest vs vault).
3. Name merge-conflict hot files (one agent, one wave). Do not parallelize those.
4. Then execute step 1. Do not skip ahead because the later steps look more interesting.

## Anti-patterns
- A checklist in always-on adapters (token cost with no routing).
- Cloning one person's repo-pair story into every vault. The shape is portable; the
  incident is not.
