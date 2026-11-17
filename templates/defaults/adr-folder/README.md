# Architecture decisions

An **architecture decision record** (ADR) is a short note on one technical choice: what was chosen, why, and what it means for the code.
This folder holds the ones that cover the whole workspace. Decisions about one codebase belong in that repository's own `docs/adr/` folder.

- One file per decision, numbered in order: `0001-use-postgres.md`, `0002-…`.
- Start each one from the ADR template.
- Never edit an accepted ADR's decision. Write a new one that replaces it, and mark the old one "replaced by".

Write one when a choice is hard to undo, affects more than one part of the system, or will puzzle the next person to read the code.
