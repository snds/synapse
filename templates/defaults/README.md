# Starter defaults (Stage L item L6.5)

Small, generic files that fill the gaps no published, licensed source covers ([plan 18a](../../docs/plan/18a-starter-personas.md), §4).
Each persona manifest in `catalog/starter/personas/` names the ones it uses, by id.
The full story is in [docs/model/starter-defaults.md](../../docs/model/starter-defaults.md).

- **Written fresh** (D252). Nothing here is copied, adapted or paraphrased from anyone's own library of skills, tools or notes. The folder layout and naming follow Create's (`templates/create/`), which D252 allows.
- **Licence:** CC0-1.0 (see `LICENSE`). A person's workspace carries no conditions from these files.
- **`defaults.json`** lists every default: its id, the gap it fills, its files and where each one goes in a new workspace.
- **Placed by Create**, never by a second generator: `sy_plan::create::build` places the defaults a spec names, stamps every file but a template with its origin, and lists every file in `workspace.json`'s seed record (L6.8).
- **`defaults.json` has a schema:** `schemas/v1/starter-defaults.schema.json`.
- `scripts/template-check.py` checks this folder for personal or employer content in CI, as it does `templates/create/`.

| Id | For | Files |
|---|---|---|
| `starter-contract` | All | `AGENTS.md` |
| `contract-section` | All | A section of `AGENTS.md` |
| `done-gate` | All | A skill |
| `learning-routing` | All | `01-frameworks/learning-routing.md`, `06-context/inbox/README.md` |
| `change-ledger`, `session-start`, `session-end`, `close-out`, `plan-ahead`, `self-improve` | All | Create's own files, stamped |
| `side-effects-safety` | 1, 8, 9 | A skill |
| `para` | 1, 4, 8, 9 | Four READMEs and a note template |
| `one-method-check` | 2 | A skill |
| `adr-folder` | 2 | `06-context/adr/README.md` and an ADR template |
| `design-tokens` | 3 | A skill |
| `writing-harness`, `style-guide`, `coauthoring` | 4 | Skills |
| `claim-ledger`, `research-harness` | 5 | Skills |
| `decision-log`, `prd-template` | 6 (decision log also 8) | A log and templates |
| `spec-completeness` | 6 | A skill |
| `reproducibility-check` | 7 | A skill |
| `analysis-log` | 7 | `06-context/analysis-log.md` and a template |
| `founder-harness` | 8 | A skill |
| `investor-update`, `fundraising-tracker` | 8 | A template and a tracker |
