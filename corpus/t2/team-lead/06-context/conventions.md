# Vault conventions — how notes link, age, and get read

_The shared rules that keep this vault a connected, trustworthy graph instead of a pile
of files. The AI follows these; `wsx health` checks them. The deeper epistemic standards
live in [shared-references](../02-shared-references/epistemic-standards.md). Back to [[HOME]]._

## 1. Typed edges (`relations:`)

Beyond plain `[[wikilinks]]`, durable notes may declare *typed* relationships in front
matter, so the graph is queryable by relationship kind (not just "linked"):

    relations:
      builds-on:   ["[[note-a]]"]   # extends / depends on it
      relates-to:  ["[[note-b]]"]   # same topic area
      contradicts: ["[[note-c]]"]   # tension with; both currently held
      refutes:     ["[[note-d]]"]   # supersedes / disproves it (target now wrong)
      exemplifies: ["[[note-e]]"]   # a concrete instance of its general idea

Use them on knowledge notes, memory entries, and decisions; skip them on ephemeral logs.

## 2. Freshness — every claim is timeless / dated / pointer

- **timeless** — a decision, principle, or definition that doesn't expire.
- **dated** — a volatile/empirical fact: mark it `as of YYYY-MM` (+ source).
- **pointer** — defer to a live source via a link; don't restate it.

A dated claim past its horizon (or one you can't verify) gets the **`#stale`** tag →
re-check or archive. This is what stops the vault rotting into confidently-wrong facts.

## 3. The `## For future agent` preamble

Durable notes open with a retrieval-first block, written for the next agent, not for
human reading:

    ## For future agent
    - **TL;DR:** one line.
    - **Key claims:** the load-bearing facts (each timeless / dated / pointer).
    - **As of:** YYYY-MM · **Status:** current | aging | stale

Token-frugal by design: read this block, then decide whether to read the rest.

## 4. Never delete — archive with provenance

Deleting a note silently breaks every inbound link and destroys the reason it existed.
A stale note is a problem; a vanished one is a mystery. Retire notes instead:

    wsx archive <path> --reason "superseded by X"

That moves it to `_archive/` (mirroring its original path) and stamps `archived_on` /
`archived_from` / `archived_reason` on it, then tells you which notes still link to it.
Git keeps the full history either way — archiving keeps it *findable*.

## 5. Three graphs that must not mix

This vault is three graphs. Mixing them is how a well-formed note becomes unreachable.

| Graph | Where it lives | Edge shape | Who walks it |
|---|---|---|---|
| **Skill-load** | `03-skills/**/SKILL.md` | `## Related` (hub ↔ spoke) | trigger-router / `wsx loadset` |
| **Epistemic** | knowledge, memory, decisions | typed `relations:` | `wsx health` |
| **Project/docs** | `07-projects/**/PROJECT.md` | live handoff, not skill edges | session close-out |

Do not put a skill-load edge in `relations:`. Do not put an epistemic claim in `## Related`.
A project baton lives in `PROJECT.md`, not in a hub body.

Durable notes still open with `## For future agent`. Reciprocal edges: if A `builds-on` B,
B should `relates-to` (or `exemplifies`) A when that is true — `wsx health` reports dangling,
not missing reciprocals (those are judgment).
