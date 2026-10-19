# Memory — the typed, atomic durable store

_The facts an AI must **never re-derive**, recorded one-per-file so they can be indexed,
linked, and refuted. This is the smallest, highest-trust layer of the vault. Back to [[HOME]]._

## The four kinds (`type:` in front matter)

| type | what it holds | example |
|---|---|---|
| **fact** | a durable, load-bearing truth about you or your setup | "primary machine is `<host>`" |
| **decision** | a choice made, as an atomic pointer (full reasoning → an ADR) | "chose X over Y — see decision ADR" |
| **feedback** | a correction/preference the AI must carry forward | "always lead with the answer, not preamble" |
| **reference** | a canonical external source worth pinning | "the standard we follow for <topic>" |

## How it differs from its neighbours

- **memory/** = atomic, indexed, *never re-derive* — read at session start.
- **[knowledge](../../08-knowledge/README.md)** = synthesized insight (patterns, research) — read before domain work.
- **[decisions](../decisions/README.md)** = full narrative ADRs (context → decision → rationale → consequences).
- **[session-log](../session-log.md)** = what *happened*, chronologically.

## Conventions

- One entry per file: `<type>-<slug>.md` (e.g. `fact-primary-machine.md`).
- Copy [`_TEMPLATE.md`](_TEMPLATE.md); fill the `## For future agent` block; set `type` + `status`.
- Add a line to [`MEMORY.md`](MEMORY.md) — the index the AI scans instead of opening every file.
- Mark every claim *timeless / dated / pointer*; use typed `relations:` (especially
  `refutes`, so a superseded fact is flagged rather than left to mislead). See
  [conventions](../conventions.md).
