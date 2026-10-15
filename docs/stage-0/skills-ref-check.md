# Stage 0 item 3: Agent Skills spec check

**Run:** 2026-10-14, with the official validator `skills-ref` 0.1.0 (from `agentskills/agentskills`), against the T1 snapshot (workspace commit `4e2b6cf`, 308 skills). Sean approved the install.

## Results

| Layout | Valid | Invalid | Why invalid |
|---|---|---|---|
| **Today's frontmatter** | 0 | 308 | 1. Inline lists like `aliases: [x]` are rejected by the validator's strict YAML reader. 2. With that fixed, the custom top-level fields (`tier`, `hub`, `domain`, `triggers`…) are rejected, because only six fields are allowed at the top level. |
| **D51 layout** (custom fields under `metadata`, lists as comma-separated text, no `aliases`) | 256 | 52 | All 52 have a `description` over the spec's 1,024-character limit. Nothing else fails. |
| **D51 layout plus `aliases` at the top level** (sample of one) | 0 | 1 | `aliases` is not an allowed top-level field |

**Allowed top-level fields:** `name`, `description`, `license`, `compatibility`, `metadata`, `allowed-tools`.

**`metadata` holds text values only.** None of today's list items contain a comma, so comma-separated text is safe for every existing list.

## The one real conflict: Obsidian's `aliases`

Obsidian needs `aliases` at the top level so `[[skill-name]]` links resolve, since every skill file is named `SKILL.md`. The spec rejects it. Proposed handling, D52:

- **Inside the workspace:** keep `aliases` at the top level as a block list, so Obsidian keeps working. Everything else moves under `metadata`.
- **Wherever a skill leaves the workspace** (exports, the Surface installer, a skill shared with someone else): write a strictly valid copy with `aliases` removed.
- **Synapse's own check:** the official validator, plus exactly this one allowed exception.

## Descriptions over 1,024 characters (52 skills)

These use the description as long routing prose. The fix is to move the routing detail into `metadata.triggers` or the body, and keep the description to what the skill does and when to use it. This is a **fix-back candidate** for the workspace, proposed in D53. It isn't applied in Stage 0.

First eight, alphabetically: `3d-asset-pipeline`, `a11y-assistive-tech`, `a11y-audit-toolkit`, `be-api-design`, `be-auth-patterns`, `be-caching-performance`, `be-data-modeling`, `be-integration-patterns`. The full list comes from rerunning the check.

## How to rerun

1. Install `skills-ref` from `git+https://github.com/agentskills/agentskills.git#subdirectory=skills-ref` into a throwaway virtual environment.
2. Run `skills-ref validate <skill-dir>` for each skill folder. Run it on copies converted to the D51 layout to repeat the second row above.

The validator's package index download needs network access outside Claude's sandbox. The sandbox's network filter breaks certificate checks for pypi.org.
