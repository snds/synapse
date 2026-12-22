# Workspace model v1

**Status:** v1, approved by Sean 2026-10-14 (Stage 0, item 5). **Date:** 2026-10-14.

**TL;DR:** This document is the exact definition of a workspace: every kind of thing in it, which file it lives in, which fields it carries, how things connect, and the checks that keep it healthy.

- **Machine-readable schemas** sit beside it in [`schemas/v1/`](../../schemas/v1/).
- **It was written against the T1 snapshot** of Sean's workspace (commit `4e2b6cf`), so every rule says how today's files fit.
- **The plan's [workspace model overview](../plan/01-workspace-model.md)** explains the ideas. This document is the contract.

## 0. How to read this

**Rule words:**

- **must:** breaking it is an error, and checks fail.
- **should:** breaking it is a warning.
- **may:** optional.

**Scope:** markdown and JSON files in a workspace folder tracked by git. App state (the index, install records, secrets) lives outside the workspace and is covered only where it touches files.

**Four rules outrank everything here:**

1. **Files are the source of truth.** Any index is a cache.
2. **Readable without Synapse.** Every file reads correctly with the app uninstalled.
3. **Standards first.** Stay inside the Agent Skills spec and plain Markdown (CommonMark). Synapse adds conventions, never syntax.
4. **One home per fact.** Values other files repeat have exactly one source.

## 1. The workspace root and its manifest

**The root** is the nearest folder that contains `AGENTS.md`.

**`workspace.json`** at the root is the model's manifest ([schema](../../schemas/v1/workspace.schema.json)). It holds:

| Field | Meaning |
|---|---|
| `model_version` | This model's version, `"1.0"` |
| `id` | The workspace's permanent ID (see §2) |
| `name` | Display name |
| `layout` | The layout map: ordered rules that say which files are which type (§3) |
| `personas` | Where persona files live, by default `personas/` |
| `file_locale` | Optional. The locale for values written into views and slots (§8). Default: none, so files use standard forms. |
| `views` | Where view definitions live, by default `views.json` |
| `exclude` | Paths the model ignores entirely, such as `.git/` and editor caches |

A workspace without `workspace.json` is still readable. The importer writes one, and a missing manifest is a warning, not an error.

## 2. Identity

**Every node must have a permanent ID.**

- **Format:** `n-` followed by 8 characters from the lowercase Crockford base-32 alphabet (`0-9`, `a-z` without `i`, `l`, `o`, `u`). Example: `n-7f3k9q2m`. Pattern: `^n-[0-9a-hjkmnp-tv-z]{8}$`.
- **Random, never built from a name.** IDs are unique within a workspace. The writer checks for collisions before saving.
- **Permanent.** An ID never changes. Renames, renumbering and moves change properties, not identity.

**Where the ID lives:**

| File kind | Location |
|---|---|
| Markdown note | Frontmatter `id` |
| Skill (`SKILL.md`) | `metadata.id` (the Agent Skills spec allows custom fields only there) |
| JSON manifest | Top-level `"id"` |
| Script or other code | The `id` in its `tool.json` |
| Image, PDF or other asset | A sidecar `<file>.meta.json` only if something must reference it by ID. Otherwise, assets are tracked by path. |

**Moves:** when a file with a known ID appears at a new path and the old path is gone, it's a move. The writer updates wikilinks that pointed at the old name after review.

**Files without frontmatter today** (most frameworks, some references) get minimal frontmatter (`id`, `type`, `title`) during migration.

## 3. Node types and the layout map

### 3.1 How a file's type is decided

1. **Layout map first.** `workspace.json` → `layout` is an ordered list of rules: `{ "match": "<glob>", "type": "<type>", "subtype": "<optional>" }`. The first matching rule wins. Globs use `**` for any depth.
2. **Frontmatter `type` second.** If a note's frontmatter has `type`, it must name the same node type, or one of that type's subtypes (§3.3). A disagreement is a warning, and the layout map wins until it's resolved.
3. **Nothing matched means unknown.** Unknown files are reported, never dropped. A workspace is 100% accounted for when every file is typed or excluded with a reason.

The layout map is how one model fits many folder styles. Sean's numbered folders are one dialect ([`dialects/snds-workspace.layout.json`](dialects/snds-workspace.layout.json)). A freshly generated workspace is another.

### 3.2 Core node types

Each type has a schema in `schemas/v1/`. "Today" means the T1 snapshot.

| Type | What it is | Schema | Today |
|---|---|---|---|
| `workspace` | The root manifest | `workspace.schema.json` | `AGENTS.md`, `workspace-manifest.json` |
| `persona` | A side of life with its own accounts, apps and walls | `persona.schema.json` | Context profiles, `devices.json` identities |
| `domain` | A body of knowledge, holding areas | `domain.schema.json` | Only a `domain:` tag (13 values) |
| `skill` | A capability in Agent Skills format. Tiers: foundation, hub, spoke, cross-cutting. | `skill.schema.json` | 348 `SKILL.md` (308 top-level, 40 in a bundle) |
| `framework` | An operating model, the highest doctrine | `framework.schema.json` | 18 numbered files, mostly without frontmatter |
| `knowledge` | Insight from real work, with freshness | `knowledge.schema.json` | 128 entries |
| `memory` | A decision, fact, feedback or reference outside any project | `memory.schema.json` | 46 entries |
| `project` | A body of work with a baton | `project.schema.json` (README), `baton.schema.json` | 28 projects |
| `session` | One session's record | `session.schema.json` | Fragments + log |
| `route` | Trigger phrases and what they load | `routes.schema.json` | `trigger-routes.json` (314), `knowledge-hints.json` |
| `tool` | A script or program, with a manifest | `tool.schema.json` | 47 Python scripts, no manifests |
| `surface` | An agent app, with installs | `surface-catalog.schema.json` | `surfaces.json` (22) |
| `integration` | A connection to an outside service | `integration.schema.json` | MCP configs |
| `device` | A machine | `devices.schema.json` | `devices.json` (3) |
| `view` | A generated block definition | `views.schema.json` | None (project-context and the registry are hand-kept) |
| `plugin` | An extension | `plugin.schema.json` | None |
| `reference` | A standard, spec or preference others follow | `note.schema.json` | `02-shared-references`, `04-preferences` |
| `harness` | What good work looks like for one kind of output: criteria, the reading each needs (role selectors, never paths) and how each is decided ([Stage H](../stage-h/STAGE-H.md), D115, D118) | `harness.schema.json`; each gate run's record is `verdict.schema.json` | None yet; the app ships a starter library (`harnesses/`, D123); a workspace's own copy is `harnesses/<id>.json` at its root, gated only as reviewed (D139) |
| `role` | A job, role or domain mix a workspace must support: its domains with a level each, and the outputs it makes. The harness compiler reads it to pick harnesses and fill their supply ([plan 10](../plan/10-harness-compiler.md), D125) | `role.schema.json` | None yet; the app ships generic roles (`roles/`) |

### 3.3 Subtypes

A subtype narrows a node type. **A subtype name may stand in `type`.** That keeps today's memory files valid unchanged (`type: decision` means a memory of kind decision).

| Node type | Subtypes |
|---|---|
| `memory` | `decision`, `fact`, `feedback`, `reference` |
| `skill` | `foundation`, `hub`, `spoke`, `cross-cutting` (held in `metadata.tier`, not `type`) |
| `reference` | `standard`, `spec`, `preferences`, `playbook` |
| `session` | `fragment`, `log`, `log-archive` |
| `context` | `critical-facts`, `role`, `project-context`, `registry`, `index` |

### 3.4 Supporting types

These complete the "100% accounted for" rule. Most need no schema beyond the generic note.

| Type | What it is | Today |
|---|---|---|
| `context` | Workspace-level documents about the person and the state of work | `06-context/*.md` |
| `template` | A file other files are created from | `00-bootstrap/templates/`, `_session-state-template.md`, memory `_template.md` |
| `adapter` | A generated file for one agent app. Never hand-edited. | `CLAUDE.md`, `.cursor/rules`, `.claude/skills` wrappers, `copilot/` |
| `nav` | Human navigation pages (maps of content), regenerated as views | `_HOME.md`, `_SKILLS.md`, `_PROJECTS.md` … |
| `note` | Any other markdown note, such as project documents | Project docs, lessons |
| `skill-resource` | A file inside a skill folder other than `SKILL.md` | `references/`, `scripts/` in skills |
| `asset` | An image, PDF or other binary | Images, PDFs |
| `data` | A JSON, YAML or CSV file that isn't a manifest the model knows | Token files, fixtures |
| `app-config` | Configuration for another app, kept in the workspace | `.obsidian/`, `.github/`, `.gitignore`, `.code-workspace` files |
| `code` | Project source code kept inside the workspace. A should-move finding, because code belongs in the `Projects` folder (workspace rule). | 285 files under `07-projects/` |
| `archive` | Retired material, read-only | `_archive/` |

### 3.5 Skill bundles

A skill folder may contain further skills in `skills/<name>/SKILL.md`. Example: `design-system-ops` holds 40.

- **A bundled skill's hub defaults to the bundle skill,** unless it declares its own.
- **Bundled skills are skills in every other way:** same schema, same checks.
- **The Agent Skills spec has no bundle concept.** Exports flatten bundles into separate skill folders.

## 4. Frontmatter

### 4.1 Common fields (every markdown node except skills)

[Schema: `note.schema.json`](../../schemas/v1/note.schema.json)

| Field | Type | Rule |
|---|---|---|
| `id` | ID | Must (§2) |
| `type` | text | Should, unless the layout map makes it obvious |
| `title` | text | Should |
| `aliases` | list | May. Obsidian link targets. |
| `tags` | list | May |
| `persona` | persona id | May. The persona this note belongs to. Unset means the workspace default. |
| `status` | text | May. Type-specific values. |
| `created`, `updated` | date (`YYYY-MM-DD`) | Should |
| `as_of` | date | May. When the content was last true. Drives freshness. |
| `valid_from`, `valid_until` | date | May. The first and last day the note holds (L7.4, [validity.md](validity.md)). Skills put them in `metadata`. |
| `confidence` | `low` / `medium` / `high` | May |
| `relations` | map of typed edges | May (§5) |
| `sealed` | object | Only on sealed notes (§9) |

**Lists in note frontmatter** may use YAML block style (`- item`) or inline style (`[a, b]`). Synapse writes block style. Inline style stays valid for notes, unlike skills.

**Synapse writes frontmatter that reads the same in YAML 1.1 and 1.2 readers (D74):**

- Block lists.
- Wikilinks in quotes, one per list item (`- "[[note]]"`). Unquoted, YAML reads `[[note]]` as a list inside a list.
- Versions, and any value an old reader would retype (`yes`, `no`, `on`, `off`, `1:30`, `0755`), in quotes.
- Bare dates (`2026-10-14`) unquoted. That is Obsidian's Date form, and Synapse reads it as text.
- No anchors, merge keys, tags, tabs or duplicate keys.

### 4.2 Skills (Agent Skills compliant, D40, D51, D52)

[Schema: `skill.schema.json`](../../schemas/v1/skill.schema.json)

**Top level, allowed fields only:** `name`, `description`, `license`, `compatibility`, `allowed-tools`, `metadata`, plus `aliases` (D52: kept inside the workspace for Obsidian, removed on export).

**Claude Code's skill fields are allowed too** (Stage L follow-up to L6.7): `when_to_use`, `argument-hint`, `arguments`, `disable-model-invocation`, `user-invocable`, `disallowed-tools`, `model`, `effort`, `context`, `agent`, `background`, `hooks`, `paths`, `shell`, and `version`, which its plugins write.
Catalog skills carry them, and a copy keeps its pinned bytes, so they stay at the top level.
The schema gives each its type (`user-invocable` is true or false, `effort` is one of five levels, and so on), and `allowed-tools` may be a block list as Claude Code allows.
Any other top-level key is still refused, by the schema and by `skills.spec`.

- `name` must equal the folder name: 1–64 characters, lowercase letters, digits and single hyphens.
- `description` must be 1–1,024 characters (D53 fixes the 52 that are longer).
- **All lists must be YAML block style.** The official validator rejects inline lists.

**`metadata` (text values only, per the spec):**

| Key | Meaning | Format |
|---|---|---|
| `id` | Permanent ID | ID |
| `tier` | `foundation`, `hub`, `spoke` or `cross-cutting` | text |
| `domain` | Primary domain id | slug |
| `area` | Area id within the domain (hubs and spokes) | slug |
| `hub` | The hub a spoke belongs to | skill name |
| `triggers` | Routing phrases | comma-separated text |
| `prerequisites` | Hard load-before edges (0–2) | comma-separated skill names |
| `related` | Soft links | comma-separated skill names |
| `governed_by` | Lenses that run after output | comma-separated skill names |
| `governs` | Inverse of `governed_by`, for lenses | comma-separated skill names |
| `defers_to` | Skills or frameworks that win on conflict | comma-separated names |
| `uses` | Capabilities this skill calls on when a task needs them, in any domain (D67) | comma-separated skill or area ids |
| `surfaces` | Where the skill applies. Default `*`. | comma-separated surface ids |
| `requires` | Capability ids this skill needs | comma-separated ids |
| `rigor_role` | Domain Rigor Stack layer | text |
| `project` | Set for project-specific skills, which belong to their project rather than a domain area | project id |
| `spec_version` | Frontmatter contract version | `"3.0"` |

Keys are not prefixed (proposed D54). They are distinctive enough, and prefixes would make every skill harder to read.

### 4.3 Per-type fields

Each type adds a few fields on top of the common ones. The schemas are authoritative. In short:

- **`domain`:** `areas` (list of `{id, hub, title, shared, uses}`), `foundations`, `frameworks`, `knowledge` (path), `triggers`. A domain may have no areas (foundation-only, like science). In a domain with no lead hub, a foundation may lead an area (D66). `shared: true` marks a shared capability area (D67).
- **`persona`:** `class` (`personal`, `employer` or custom), `conduct` (a conduct rule id), `devices`, `surfaces` (surface instance ids), `integrations`, `thresholds`.
- **`framework`:** `number`, `governs` (domains or `workspace`), `layer` (`L1` and so on, from the Domain Rigor Stack).
- **`knowledge`:** `triggers`, `sources`, `related_skills`, `related_projects`, `domain`. Today's `trigger_words` maps to `triggers`.
- **`memory`:** `description` (one-line summary), `confidence`, `relations`. The kind sits in `type` (§3.3).
- **`project`:** `status`, `triggers`, `frameworks`, `related_projects`, `persona`, `repo` (path or URL), `conduct` (context profile).

## 5. Edges

An edge has a source, a target, a kind, a strength (hard or soft) and an origin (the field or link that declared it).

| Kind | Declared by | Strength |
|---|---|---|
| `hub` | skill `metadata.hub`, or bundle membership | Hard: load the hub first |
| `prerequisite` | skill `metadata.prerequisites` | Hard |
| `related` | skill `metadata.related`; knowledge `related_skills`; note `related` | Soft |
| `governed_by` / `governs` | skill metadata | After-output lens |
| `defers_to` | skill metadata | Wins on conflict |
| `uses` | skill `metadata.uses`, or a domain's shared capability areas | On demand: loads only when the task needs it, never as part of the load chain, and freely across domains (D67) |
| `belongs_to` | `domain`, `area`, `project`, `persona` fields | Grouping |
| `builds-on`, `relates-to`, `contradicts`, `refutes`, `exemplifies` | `relations` map, using the workspace's own vocabulary (vault graph conventions). `refutes` marks the target as superseded or wrong. Targets are wikilinks. Plain note names are accepted, and the writer turns them into wikilinks. An item in another connected source is named `<source id>:<item key>` (L7.4, [validity.md](validity.md)). | Typed relation |
| `routes_to` | route files | Load hint |
| `implements` | `tool.json` → `implements` | — |
| `owns` | persona file | Wall boundary |
| `generated_from` | adapter header or the install record | Never hand-edit the target |
| `instance_of` | view and slot markers (§7) | Live |
| `mentions` | tracked mentions in the index (§7) | Live or pinned |
| `link` | any `[[wikilink]]` or relative markdown link in a body | Untyped |

**Links must resolve.** A wikilink resolves to a node by alias, file name or path. Path-style links must point at tracked files.

### 5.1 Crossing domains (D67)

Domains organize skills. They never wall them off. A skill reaches another domain's skills through three kinds of link:

| Link | When it loads | Use it for |
|---|---|---|
| `prerequisite` | Always, before the skill | Only what the skill can't work without. Keep it to 0–2, and inside the domain where possible. |
| `uses` | On demand, when the task needs it | Capabilities from any domain: computer vision for visual review, typography rules for a vision check, rendering knowledge for a 3D comparison |
| `governed_by` | After the work | Lenses that review the output |

**Shared capability areas** are marked `shared: true` in their domain file. They are written to serve every domain: a clear entry point, no assumptions about the calling domain, and triggers that name the capability, not everyday words. Any skill may `uses` a shared area as a whole, and the router then picks the right member for the task.

**The `uses` edge is two-way by design.** A typography skill uses computer vision to check rendered text, and the vision skill doing that check uses typography and perception foundations to judge it.

## 6. Values

**Stored standard, shown local** (D42). These forms are required in frontmatter, manifests, views and slots:

| Kind | Form | Pattern or example |
|---|---|---|
| Date | ISO 8601 | `2026-10-14` |
| Date and time | ISO 8601 with offset | `2026-10-14T16:15:00-07:00` |
| Money | Amount, space, ISO 4217 code | `1250.00 USD` |
| Number | Dot decimal, no grouping | `1250.5` |
| Duration | ISO 8601 | `P2W` |
| Language or locale | BCP 47 | `en-US` |
| Version | Semantic version, or the project's own scheme, as text | `"1.4.0"` |

Prose may use any format. Checks only read values inside frontmatter, manifests, views and slots.

**Date-times without an offset** are read as local time on the device that wrote them. Obsidian's "Date & time" property writes them that way (`2026-10-14T09:30:00`). `values.standard-form` warns and offers to add the offset. Synapse's own writes always include one (D74).

## 7. Facts, views, slots and mentions

**A fact** is addressed as `<node-id>.<field>`, for example `n-7f3k9q2m.status`. Its home is that field on that node.

**Labeled bullets are fields.** In a baton, a bullet such as `- **Next action**: …` inside the `Live handoff` section is the field `next_action` of that project's baton. Batons stay ordinary readable Markdown and still serve as fact homes. [`baton.schema.json`](../../schemas/v1/baton.schema.json) lists the labels.

### 7.1 Markers (HTML comments only)

The prefix is the neutral `sy:`, not the codename, so a rebrand never touches user files (D55, proposed).

**A view** is a generated block:

```markdown
<!-- sy:view projects-active -->
- **Synapse:** Stage 0. Next: model v1 review.
<!-- /sy:view -->
```

- The view id refers to a definition in `views.json` ([schema](../../schemas/v1/views.schema.json)): which nodes, which fields, in what order, rendered with what template.
- Text between the markers is generated. Hand edits there trigger the override-or-reset choice.

**An inline slot** is a single value, used sparingly:

```markdown
The repo lives at <!-- sy:fact n-7f3k9q2m.repo -->~/Projects/synapse<!-- /sy:fact -->.
```

**Grammar:**

```text
view-open   = "<!-- sy:view " view-id *( " " key "=" value ) " -->"
view-close  = "<!-- /sy:view -->"
slot-open   = "<!-- sy:fact " node-id "." field *( " " key "=" value ) " -->"
slot-close  = "<!-- /sy:fact -->"
sealed-open = "<!-- sy:sealed " node-id "." field " -->"   ; text inside is a generic stand-in, never the value
sealed-close= "<!-- /sy:sealed -->"
pin-open    = "<!-- sy:pinned -->"          ; optional, marks a frozen region
pin-close   = "<!-- /sy:pinned -->"
view-id     = slug
key         = "fmt" / "locale"
```

- Markers must not nest.
- Markers must not appear in skill frontmatter.
- Markers should not appear in skill bodies, which are exported to other apps.
- A project's work list and asks carry single notes of their own (`sy:goal`, `sy:item`, `sy:ask`, `sy:asks`; plan 13). They mark no region and tie no text to a fact, so the marker grammar passes over them. The views Synapse renders into a baton itself (`next-items`, `open-asks`) need no `views.json` definition.

### 7.2 Tracked mentions

A mention is plain text that matches a fact's value, recorded by the index. It is never marked up in the file. Mentions are checked for drift, and any change to them is only ever a proposal.

### 7.3 Pinned by default

These are history and are never updated by fact changes:

- `session` nodes
- decision-log rows
- `## History` sections
- `archive` nodes
- regions between `sy:pinned` markers

## 8. Locale

- **Files use the standard forms in §6.** If `workspace.json` sets `file_locale`, views and slots render values for that locale.
- **The app formats for the device's region.** It reads the OS regional-format setting first, then the OS language, then the time zone as a hint, then ISO forms. It never makes location lookups.
- **Triggers may be language-tagged:** `triggers` plus optional `triggers.<bcp47>` keys, for example `triggers.de`.

## 9. Sealed notes and sealed facts

### 9.1 Sealed facts (D64)

**A sealed fact is a specific value that must not sit in plain files:** an internal hostname, a design-file key, a private repo name, an employer product detail. The file keeps the intent and a generic stand-in in plain words. The real value lives in a **persona store**.

```markdown
The parent design system owns shared component defects. In the employer's setup, fixes land in
<!-- sy:sealed n-4k2m9c7d.ds_package -->[the employer's design-system package]<!-- /sy:sealed --> first.
```

**The file reads correctly without Synapse** and never exposes the value. Anyone reading it, in Obsidian, on GitHub or in another persona's session, sees the stand-in.

**The persona store:**

- **Encrypted** with the persona's key, in the `age` format.
- **Lives outside git,** only on devices allowed that persona. The employer store is on the Work MBP only (D15).
- **Moves between allowed devices** only through device linking (QR code plus safety phrase) and passkey-protected key sharing (D47). Never in a file.

**Resolving a slot:** in a session for that persona, on an allowed device and after a presence check, Synapse's agent bridge shows the agent the real value. Everywhere else the stand-in stays.

**Write guard:** the store's values also act as a local deny list. Synapse checks every write and import against it, so a sealed value can't be pasted back into a plain file. The comparison happens locally, and the values are never logged.

**Obfuscation is not allowed as a substitute.** Renaming, encoding or hashing a short identifier doesn't protect it. Only the encrypted store counts.

### 9.2 Sealed notes

A sealed note has a readable frontmatter and header, and an encrypted body.

```yaml
---
id: n-k2m8v4c9
type: note
title: Health notes
sealed:
  persona: personal
  reason: medical
  format: age
---
This note is sealed by Synapse. Open it in Synapse, or with your recovery key and any `age` tool:

`sed -n '/^-----BEGIN AGE/,/^-----END AGE/p' health-notes.md | age -d -i recovery-key.txt`
```

The encrypted body follows the header as an ASCII-armored `age` block inside a fenced code block (`` ```age ``), so Markdown formatters leave its lines alone (D77).

- **The recovery command's patterns are anchored to line starts.** The instruction line itself mentions the markers, and an unanchored command would copy it too.
- **Keys:** a note is sealed to the persona's device key, the printed recovery key and a passkey-derived key. Each opens it alone.
- **Passkey-derived key:** the passkey's PRF output (32 bytes) goes through HKDF-SHA256 (salt `sy/age-identity/v1`, info `persona:<id>`) and is written as a standard `AGE-SECRET-KEY-1…` identity. One passkey gives each persona its own key, and any `age` tool can use it. Proven in the [sealed-note spike](../../spikes/age-sealed/RESULT.md).

## 10. Routes

[Schema: `routes.schema.json`](../../schemas/v1/routes.schema.json). Today's `trigger-routes.json` maps a phrase to free text ("path — note", sometimes several paths joined by `+`). Model v1 makes each route structured:

```json
{ "trigger": "audit", "targets": [ { "path": "01-frameworks/06-qa-operating-model.md", "kind": "framework", "when": "before" } ], "note": "pre-output gate" }
```

`kind` is one of `skill`, `framework`, `knowledge`, `reference` or `tool`. `when` is `before` or `after`. Knowledge hints become routes of kind `knowledge`. The importer parses today's strings, and anything it can't parse becomes a finding.

## 11. Tools

[Schema: `tool.schema.json`](../../schemas/v1/tool.schema.json). Every script the workspace runs should have a `tool.json` in the same folder, named `<script>.tool.json` when several scripts share a folder. Fields:

- `id`, `name`, `language`, `entry`, `runtime`
- `safety`: `read-only`, `writes-workspace` or `writes-outside`
- `network`: true or false
- `implements`: check ids
- `run`: named runs. Each is a list of arguments, or an object with `args` plus any of `safety`, `network`, `output` and `timeout_s`, which override the tool's defaults for that run (D78).
- `params`: the inputs runs refer to as `{name}`, each with a description and whether it's required (D78)
- `output`: `json`, `text-report` or `exit-code`

**Definitions (D78):**

- Writing only to the OS temporary folder counts as `read-only`.
- `implements` may name a check the tool covers only in part.
- The tool-level `safety`, `network` and `output` are defaults. A scheduler runs read-only runs freely, and asks before any run that writes.

A tool without a manifest is a warning, and can't be scheduled.

## 12. Checks

Every check has an id, a target type, a severity and, where possible, a fix. "Today" names the existing tool that already does it.

| Id | What it checks | Severity | Today |
|---|---|---|---|
| `structure.schema` | Frontmatter and manifests match their schema | error | `validate-workspace.py` (partly) |
| `identity.present` | Every node has an ID | error | — (new) |
| `identity.unique` | No duplicate IDs | error | — (new) |
| `links.resolve` | Wikilinks and edges resolve to tracked files | error | `validate-integrity.py`, `validate-links.py` |
| `reach.routed` | Every hub and foundation is reachable by a route | warning | `wsx reach` |
| `chain.acyclic` | Load chains have no cycles and load foundations first | error | `build-registry.py` |
| `skills.spec` | Skills pass the Agent Skills validator, except `aliases` (D52) | error | `skills-ref` (new) |
| `skills.description-length` | Descriptions are 1,024 characters or fewer | error | `skills-ref` |
| `facts.view-current` | View contents match their definition | error | — (new) |
| `facts.drift` | Tracked mentions agree with their source | warning | — (new) |
| `values.standard-form` | Dates, money and numbers use standard forms | warning | — (new) |
| `frontmatter.portable` | Values that YAML 1.1 and 1.2 read differently, unquoted wikilinks, tabs, duplicate keys (D74) | warning | `scripts/standards-lint.py` (new) |
| `names.ledger` | Every appearance of the app's name is in the name ledger, and no identifier carries it (D37, D43) | error | `scripts/name-ledger.py` (new) |
| `freshness.stale` | Knowledge and memory older than their freshness rule | warning | `vault-health.py` |
| `validity.expired` | A live item past its `valid_until` (L7.4) | warning | — (new) |
| `validity.range` | Validity dates that aren't real dates, or end before they start (L7.4) | warning | — (new) |
| `walls.persona-content` | No employer content in personal areas | error | `wall_guard.py`, `check-secrets.py` |
| `secrets.none` | No tokens or keys in any file | error | `check-secrets.py` |
| `generated.untouched` | Adapters and wrappers aren't hand-edited | error | `closure.py`, `build-local-skill-plugin.py` |
| `tools.manifest` | Every script has a `tool.json` | warning | — (new) |
| `tokens.budget` | Session floor and worst-case load stay under budget | error | `workspace-harness.py` |
| `coverage.accounted` | Every file is typed or excluded with a reason | error | — (new) |

**Ported from today's validators (Stage 1, item 5),** so `sy check` finds everything they find (exit test E1). Severities follow the tools: their errors are `error`, their warnings `warning`.

| Id | What it checks | Severity | Today |
|---|---|---|---|
| `coverage.should-move` | A nested repository inside the workspace (D86) belongs in Projects (D62) | warning | — (new) |
| `coverage.too-large` | A file over the 16 MB the engine reads is indexed by path and hash only; its frontmatter, links and text aren't read | warning | — (new, Stage 1 item 11) |
| `tools.manifest-honesty` | A manifest's claims (no network, read-only) match the network and write signals in its script | warning | — (new, Stage 1 item 6) |
| `tools.run` | A tool run that fails, for a tool that implements no check | error | — (new, Stage 1 item 6) |
| `facts.markers` | `sy:` markers follow the §7.1 grammar: closed, not nested, valid ids and keys; none in skill bodies (a hint) | error | — (new, Stage 1 item 7) |
| `links.reciprocal` | Typed `## Related` relations in skills are mutual (`foundation` ↔ `applies-in`, `hub` ↔ `spoke`, `peer`, `governed-by` ↔ `governs`) | error | `validate-links.py` |
| `links.ambiguous` | A wikilink's name fits one file, not two or more; the issue names them and never guesses | warning | `vault_links.py` |
| `links.anchor` | A link's `#heading` or `#^block` is in the note it points at | warning | `vault_links.py` |
| `lifecycle.superseded` | A file marked `superseded_by` lives under `_archive/`, and its target exists | error (target: warning) | `validate-integrity.py` |
| `quality.scaffold` | Authored files hold no unfilled template tokens | error | `validate-integrity.py` |
| `quality.stub-marker` | Authored files hold no line that is only a TODO, TBD, FIXME, PLACEHOLDER or XXX | warning | `validate-integrity.py` |
| `skills.thin-description` | Skill descriptions are 40 characters or longer | warning | `validate-integrity.py` |
| `skills.foundation-link` | A design or engineering spoke's Related block reaches a foundation or hub | warning | `validate-links.py` |

**Added in Stage L.**

| Id | What it checks | Severity | Today |
|---|---|---|---|
| `seed.provenance` | In a workspace Create made, every skill, tool, plugin, framework and knowledge file it placed has an allowed origin (a Synapse default or a pinned catalog copy), and every pinned item's licence allows use ([seed-provenance.md](seed-provenance.md)) | error (a copied stamp: warning) | — (new, Stage L L6.8) |

`links.resolve` also covers the Related block's targets (`validate-links.py`) and the skill names in hub, prerequisites, `governed_by` and `related` (`build-registry.py`).

## 13. Migrating today's workspace (v2 → v3 frontmatter)

| Type | Change | Files |
|---|---|---|
| Skills | Move custom fields under `metadata`, turn lists into comma text, keep `aliases` as a block list, add `metadata.id`. Then D53 shortens long descriptions. | 348 |
| Frameworks | Add frontmatter: `id`, `type: framework`, `title`, `number` | 18 |
| Knowledge | Add `id`. Rename `trigger_words` to `triggers`. Add `domain` from the folder. | 128 |
| Memory | Add `id`. Nothing else changes, because `type: decision` stays valid. | 46 |
| Projects | Add `id` and `persona` to each README. Batons unchanged. | 28 |
| Routes | Restructure into `routes.json` (§10). Knowledge hints merge in. | 2 files |
| Tools | Add `tool.json` per script | 47+ |
| Context and nav | Project-context Active Projects and the registry become views. Nav pages become views. | ~10 |
| Everything else | Add `id` where something references it | as needed |

**Migration details learned from the snapshot:**

- **Bundled skills** with no `tier` get `tier: spoke` and `hub: <bundle>`.
- **Six wrapper skills** (`ds`, `figma`, `motion`, `qa`, `redesign`, `type`) carry `metadata.hub: true` as a flag meaning "this is a hub". Their `tier: hub` already says so, so the flag is dropped.
- **Empty values** (an empty list or empty text) are dropped, not written as empty strings.

All of it runs as scripts, with a diff shown first, approved before writing, and undoable through git. No prose is rewritten.

## 16. Fit against today's workspace

Measured on the T1 snapshot with [`scripts/model-fit.py`](../../scripts/model-fit.py). Full report: [docs/stage-0/model-fit-v0.md](../stage-0/model-fit-v0.md).

- **Coverage:** 2,160 of 2,160 files typed (100%), with one file excluded with a reason.
- **After only the mechanical migration:**
  - Skills: 296/348 pass.
  - Memory: 43/47.
  - Knowledge: 119/126.
  - Project READMEs: 10/12.
- **Frameworks** need frontmatter added (17 have none).
- **Every remaining failure is a known item:** the 52 long skill descriptions (D53), or a real data defect the report lists by file.

## 14. Versioning

- **`workspace.json` → `model_version`** says which model a workspace follows.
- **Schemas have stable identifiers:** `urn:sy:schema:v1:<name>`.
- **A new major version** ships with a migration script and a diff preview. Minor versions only add optional fields.

## 15. Decisions this model made (approved 2026-10-14)

| Id | Proposal |
|---|---|
| D54 | Skill `metadata` keys stay unprefixed (`tier`, not `sy-tier`), for readability. |
| D55 | Markers use the neutral prefix `sy:`, not the codename, so a rebrand never rewrites user files. |
| D56 | A subtype name may stand in `type`, so today's memory files (`type: decision`) stay valid unchanged. |
| D57 | Labeled bullets in a baton's Live handoff are fact fields. Batons stay plain Markdown. |
| D58 | Skill bundles (`skills/<name>/SKILL.md` inside a skill) are first-class, and exports flatten them. |
| D59 | IDs are `n-` plus 8 Crockford base-32 characters. |
| D60 | Supporting types (context, template, adapter, nav, note, skill-resource, asset, data, app-config, code, archive) complete the 100%-accounted rule. |
| D61 | Relation types are the workspace's own: `builds-on`, `relates-to`, `contradicts`, `refutes`, `exemplifies`. |
| D62 | Project code found inside the workspace is typed `code` and reported as a should-move finding, never silently ignored. |
| D74 | (Approved 2026-10-15.) Frontmatter Synapse writes reads the same in YAML 1.1 and 1.2. Date-times without an offset are read as local time, with a fix offered. |
| D77 | (Approved 2026-10-15.) Sealed notes keep the armored block in a fenced code block, print an anchored recovery command, and derive passkey keys through HKDF. |
| D78 | (Approved 2026-10-15.) A tool's runs may override its safety, network, output and timeout, and `params` declares run inputs. |

## 17. Stage L kinds (plan 18)

Stage L adds nine kinds and one field ([plan 18 §8](../plan/18-workspace-layers.md#8-the-model-whats-new), item L0.2). Each has a schema in `schemas/v1/` and examples in `schemas/v1/examples/`. This is a minor version: everything is new or optional, so v1 files stay valid.

| Kind | What it holds | Lives in | Schema |
|---|---|---|---|
| `source` | One connected source: its kind and location, switches for the whole source, each category and each item, mute, its place in the order of preference, and the listener's schedule | `sources.lock` | `source.schema.json` |
| `lock-entry` | One adopted item: its source, the commit or version, the content hash, the licence, the adopt date, and copy or link | `sources.lock` | `lock-entry.schema.json` |
| `overlap` | A cluster of items that do the same job, or rules that contradict: the members in ranked order, the signals that agreed, the recommendation and its state | The app's state; proposals in the change ledger | `overlap.schema.json` |
| `summary` | The L0 line and L1 overview for a folder and each item in it, each with its source's hash | One generated file per folder (D250) | `summary.schema.json` |
| `direction` | One item's ordered read path, with a hash and a depth (L0, L1 or full) per step | Generated route files | `direction.schema.json` |
| `notice` | A course correction: what changed, why, what to do differently, the rule it serves, its scope, and who has seen it | The session-start card | `notice.schema.json` |
| `session-rule` | An extra session-start rule with its token budget, scope and end date | The contract's generated section | `session-rule.schema.json` |
| `lease` | A claim: its holder, an item or a pattern or a branch, exclusive or shared, a duration, a grant counter, an epoch and a signature | The hub's SQLite; history in git | `lease.schema.json` |
| `dialect` | The signs that recognise a folder shape, and the layout rules that map it onto the model's types | Engine adapters | `dialect.schema.json` |

**L5.7 adds `handoff`:** one session passing its work to the next. It holds who hands off, the app it goes to, the baton fields it sets (one line each, Next action required), the leases kept, passed or let go, the ready prompt and the notice. It lives in the hub's SQLite, with its history in git. Schema: `handoff.schema.json` ([handoffs.md](handoffs.md)).

**Shared definitions.** `common.schema.json` gains `sha256`, `gitCommit`, `itemKind`, `itemRef`, `scope` and `duration`. An `itemRef` names one item by its source's id and its path inside that source. A `scope` is the whole workspace, one named project, or one named surface.

**Rules the schemas enforce:**

- **Hashes are content hashes.** Every hash is `sha256:` plus 64 hex characters.
- **Adopted items are pinned.** A lock entry must carry a hash and either a commit or a version. A copy must say where it lives.
- **A cluster needs agreement.** An overlap has at least two members and at least two signals. A proposed or applied overlap names its proposal.
- **L0 is one line.** It fits in 200 characters, with no line break.
- **Every step of a direction carries a hash.** A moved or changed file then fails the check.
- **Notices are typed, not pasted.** Each text field has a length limit. Every notice names the rule it serves.
- **Session rules carry all three limits.** The budget is at most 300 tokens. The scope and the end date are required.
- **Leases use durations, not clock times.** A lease has no expiry time, only `duration_s` from receipt. It must be signed, and it must carry its grant counter and epoch. Its target is exactly one of an item, a pattern or a branch.
- **A dialect says how to recognise it,** unless it is the fallback. Its layout rules are the same as `workspace.json`'s.

**`change-effect` gains `origin`.** A change row may say where the change came from: `adopt`, `combine`, `correct`, `drift` or `grow`. The evaluator uses it to judge each layer's changes apart. The field is optional, so rows written before Stage L stay valid.

**The starter-persona catalog (L6.4)** adds two data kinds that live in the repository, not in a workspace: `starter-sources` (`catalog/starter/sources.json`, the public sources) and `starter-persona` (`catalog/starter/personas/<n>-<id>.json`, one manifest per persona). Their pins reuse the `sources.lock` format, in `catalog/starter/catalog.lock`. See [starter-catalog.md](starter-catalog.md).

**Readers come later.** L0.3 builds the dialect layer ([dialects.md](dialects.md)). L0.5 builds the contract section and the notice block ([session-start.md](session-start.md)). L0.6 builds the `sources.lock` reader and writer ([sources-lock.md](sources-lock.md)).
