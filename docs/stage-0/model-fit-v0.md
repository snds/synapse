# Stage 0: model v1 fit against the T1 snapshot

**Run:** 2026-10-14. Model v1 draft, T1 snapshot (workspace commit `4e2b6cf`), layout map [`snds-workspace.layout.json`](../model/dialects/snds-workspace.layout.json) (102 rules), script [`scripts/model-fit.py`](../../scripts/model-fit.py).

**Raw results** (with full file paths) stay local, next to the snapshot: `~/Projects/synapse-sandbox/model-fit-t1@4e2b6cf.json`. They aren't committed, because some paths name the employer. This summary contains no employer names.

## Coverage: 100%

All 2,160 files are typed. One file is excluded with a reason (macOS folder metadata). Nothing is unknown.

| Type | Files | Type | Files |
|---|---|---|---|
| note | 389 | archive | 48 |
| skill | 348 | memory | 47 |
| code | 285 | reference | 42 |
| skill-resource | 255 | app-config | 36 |
| data | 210 | project (README + batons) | 26 |
| adapter | 136 | framework | 19 |
| knowledge | 126 | template | 13 |
| tool | 76 | context | 11 |
| asset | 73 | nav | 9 |
| workspace | 4 | session | 3 |
| route | 2 | surface, device | 1 each |

Reaching 100% took three passes. The first pass covered 97.8%. The misses were dotfiles, JSON Lines data, JavaScript lint tools, test fixtures, VS Code workspace files and setup templates, and each now has a rule.

## Fit after only the mechanical migration

"Mechanical migration" means changes a script can make with no judgment:

- Add an ID.
- Move skill fields under `metadata`, with lists as comma-separated text.
- Drop empty values and the legacy `hub: true` flag.
- Default bundled skills to spoke under their bundle.
- Rename `trigger_words` to `triggers`.

| Type | Pass | Of | Remaining failures |
|---|---|---|---|
| Skill | 296 | 348 | 52 descriptions over 1,024 characters (D53) |
| Memory | 43 | 47 | 3 files whose YAML doesn't parse, 1 missing `type` and `description` |
| Knowledge | 119 | 126 | 6 without frontmatter, 1 with a malformed `sources` item |
| Project README | 10 | 12 | 2 without frontmatter |
| Framework | 0 | 19 | 17 have no frontmatter and 2 lack `number`. The migration adds both from the file name. |

**Every failure is either D53 or a real defect below.** No failure points at a gap in the model.

## Real defects found (fix-back candidates)

These are the first deterministic scan findings. Each is a proposed fix to Sean's workspace. None has been applied.

| File | Defect | Fix |
|---|---|---|
| `06-context/memory/decision-shadcn-lint-independent-service.md` | Frontmatter YAML doesn't parse | Quote the value that contains a colon or bracket |
| `06-context/memory/fact-machine-layer-installs.md` | Frontmatter YAML doesn't parse | Same |
| `06-context/memory/feedback-vendor-terminology.md` | Frontmatter YAML doesn't parse | Same |
| `06-context/memory/feedback-cross-surface-token-aligned.md` | No `type` and no `description` | Add both |
| `08-knowledge/design/figma-opacity-variables.md` | A `sources` item became a key and value, because of an unquoted colon | Quote it |
| `08-knowledge/design/density-vertical-rhythm-audit.md` and 5 entries in `08-knowledge/research/` | No frontmatter | Add standard knowledge frontmatter |
| `07-projects/04-claude-figma-plugin/README.md`, `07-projects/18-bootstrap-generator/README.md` | No frontmatter | Add project frontmatter |
| 4 knowledge relation targets | Plain note names instead of wikilinks | The writer normalizes them |
| 6 wrapper skills | `metadata.hub: true` used as a flag | Drop it. `tier: hub` already says so. |

## Model changes this run caused

- **Relation types** now match the vault's own conventions: `builds-on`, `relates-to`, `contradicts`, `refutes`, `exemplifies` (D61). The first draft had invented names.
- **A `code` supporting type** was added for project source kept inside the workspace: 285 files, reported as should-move (D62).
- **Migration rules** were added for bundled skills, the legacy hub flag and empty values.

## How to rerun

```text
python3 scripts/model-fit.py <workspace-dir> docs/model/dialects/snds-workspace.layout.json <out.json>
```

Needs `jsonschema` and `pyyaml`. Write `<out.json>` outside the repo when the workspace is Sean's.
