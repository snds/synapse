---
title: The harness compiler
type: plan
project: 26-synapse
status: approved (D124–D129, Sean 2026-10-22); items 18–23 built
updated: 2026-10-22
---

# The harness compiler

**TL;DR:** A harness says what good work looks like. It only works if the workspace holds the reading each criterion needs. The **harness compiler** closes that gap. It takes a **role** (a job, a role or a domain mix), picks the harnesses that role needs, finds every supply gap in one workspace, and plans the cheapest fill for each. The plan **wires** an existing file where one already does the job. Otherwise it **drafts** a new skill, hub, foundation, framework, knowledge note or reference, written the way that workspace already writes them, at the role's level, with a research brief for the sources. It predicts the supply each harness will have once the plan is accepted. It writes nothing until a person approves.

**Status:** 2026-10-22, at Sean's ask ("define, plan, and implement a generator/compiler that helps fill and support the harnesses"). Items 18–20 of [Stage H](../stage-h/STAGE-H.md) (the role schema and library, the compiler, `sy harness compile`) merged in #2. Item 21, accepting a plan as proposals (`sy harness accept`), followed on Sean's "merge then continue" the same day. Sean then approved D124–D129, the reference track's posture and spend, and a component-spec harness; items 22 (`sy harness research`) and 23 (the component-spec harness, harness outlines for uncovered outputs, adopting a hub named for its area) are built. Registry pulls and roles from Create's profile stay open (§10).

---

## 1. Why

- **Harnesses expose gaps; nothing fills them.** H0 showed Sean's workspace at 17% supply for `research.finding`: no research hub, no knowledge on citing or dating sources, no reference on quoting. The gate can name the gap. It can't close it.
- **`wsx` had half of this.** Its resolver sourced skills two ways: pull from skill registries, or compose from industry-leading references, cited ([project 18's resolver protocol](../stage-3/wsx-parity.md)). But it worked from a capability list, with no idea what the skills had to make possible.
- **Harnesses give the missing target.** Each gap comes with the criteria that need it. So a draft can be written *to* those criteria, and the harness can confirm the fill worked.
- **A generic skill reads foreign.** A new hub that ignores how the workspace writes its hubs (fields, list style, headings, names, folders) breaks routing and reads as pasted in. The compiler learns the workspace's conventions first.

## 2. Inputs and output

| | What | Where |
|---|---|---|
| **Role** | Id, title, the domains it works in with a level each (hobbyist, intermediate, advanced, expert; optional seniority) and the areas it covers, and the outputs it produces: a harness id, or an output with no harness yet, each `core` or `supporting` | `schemas/v1/role.schema.json`; three generic roles in `roles/` (design-system lead, product designer, UX researcher) |
| **Library** | The harnesses | `harnesses/` (D123) |
| **Workspace** | Any dialect the index reads | read-only |
| **Supply plan** | Each harness's supply before and after; uncovered outputs; requirements, each with the criteria it serves and its fill; the conventions learned | `sy harness compile … --json`, or `--out` for the plan and its drafts |

A role names no path, brand, person or model, the same rule as a harness. It's generic so the same role compiles against Sean's workspace, a generated one or an imported one.

## 3. The pipeline

```mermaid
flowchart LR
  R["Role: domains, levels, outputs"] --> S["Select harnesses"]
  L[("Harness library")] --> S
  S --> RES["Resolve each against the workspace"]
  W[("Workspace, read-only")] --> RES
  W --> C["Learn conventions"]
  RES --> LO["Lower gaps into requirements, merged"]
  LO --> F{"Fill: wire, else draft"}
  C --> F
  F --> P["Predict: resolve again on a copy in memory"]
  P --> PLAN(["Supply plan + drafts + research briefs"])
  PLAN --> REV{"Person reviews"}
  REV -->|"accept"| PR["Proposals: one per requirement (sy harness accept)"]
  REV -->|"research"| RT["Reference track fills drafts with cited sources (sy harness research)"]
```

_Legend: cylinders are read-only inputs. Rectangles are steps. Diamonds are decisions. The rounded box is the compiler's output._

1. **Select.** Each output the role names picks its harness. An output with no harness id is matched by its words to a harness's scope; one with no match is reported as **uncovered**, so a person can write a harness and propose it (D116).
2. **Resolve.** The H0 resolver binds every selector. Gaps are the work.
3. **Lower.** Each gap becomes a **requirement**: a role in the model (hub, foundation, spokes, framework, knowledge, reference), its area, domain and words, and the criteria that need it. Gaps that ask for the same thing merge, so one research hub serves every harness that wants one. Spokes or a foundation with no hub to hang from bring a hub requirement with them.
4. **Learn conventions** (D127). Per kind of node, from the workspace's own files: the folder a new one goes in, the frontmatter keys most siblings carry and their order, whether fields sit under `metadata`, the list style, values most share (such as `spec_version`), the `##` headings most share, and name prefixes (a hub's spokes share one).
5. **Fill, cheapest first** (D126). See §4.
6. **Predict.** The plan's wires and drafts are applied to a copy of the workspace in memory, and every harness is resolved again. The plan states supply before and after.

## 4. The fill ladder

| Fill | When | What the plan holds |
|---|---|---|
| **Wire** | An existing node already does the job but isn't labeled for it: knowledge on the words that lacks the selector's domain tag; a foundation on the area's words the hub doesn't load | A field edit: file, field, values to add, why. Nothing new is written |
| **Pull** (item 23) | A trusted registry has a skill that fits | Pinned to a hash, kept read-only, with any changes in a note beside it ([skill-notes.md](../model/skill-notes.md), [D291](decisions.md#d291)) |
| **Compose** | A skill (hub, foundation, spoke) or framework is missing | A draft in the workspace's conventions, at the role's level, plus a research brief |
| **Source** | Knowledge or a reference is missing | A draft note whose content must come from dated, cited sources, plus a research brief |

- **Wiring must be strong.** A field edit changes a file the person already trusts. Wiring needs two of the requirement's words, or every word when there are fewer, in the node's own triggers, tags or name. A single loose word in a description never wires.
- **Wiring that changes meaning is offered, never chosen.** Making a hub of another area this area's hub, or moving a spoke to a new hub, changes routing. The plan lists these as **alternatives** with why, beside the default fill. On Sean's workspace it offers moving `ux-research-synthesis` under the new research hub. That's his call.
- **Nearby nodes are linked, not absorbed.** Every draft lists existing nodes on its words under Related. The research hub draft links `ia-research-methods`, `ux-research-synthesis` and the research and evidence framework, so it routes to work Sean already has.

## 5. What a draft looks like

Every draft:

- **Reads native.** On Sean's workspace a hub draft has top-level fields, flow lists, `aliases: [name]` and `spec_version: "2.0"`, and lives at `03-skills/<name>/SKILL.md`. On a model v1 workspace it nests fields under `metadata` with comma lists and gets a permanent ID; a framework gets its `type` and `number`. Knowledge goes in `08-knowledge/<domain>/`. Frameworks are numbered after the last one and use the headings Sean's frameworks share.
- **Is written to the criteria.** A section, *What this must make possible*, lists each criterion it serves, by harness and number, with its level (must, must not, should).
- **Is pitched at the role's level.** `wsx`'s altitudes: a hobbyist's draft teaches; an expert's captures judgment.
- **Can't ship half-built.** It carries Create's outline marker, so `sy check` reports it (`skills.outline`) until each _(…)_ prompt is replaced, and `sy create write-skills` can write it with an agent, with `--sources` from cited sources.
- **Must cite.** It ends with *Sources & further reading*. A composed draft that cites nothing is unfinished.
- **Routes the asks its harness answers.** A hub drafted for a harness's own area takes that harness's request triggers, so the same words that select the harness load the hub.

## 6. The reference track (D129)

The engine makes no model or network calls (`wsx` promise 10). For each draft the plan carries a **research brief**:

- **Questions:** one per criterion ("What do the leading standards and practitioners say about this: every claim cites a source, and every cited source resolves"), and for a hub, what that level of practice covers.
- **What to seek:** canonical method texts, professional bodies' guidance and a leading practitioner's published method for skills; primary dated sources for knowledge; the normative standard with its version for a reference.
- **Registries,** with trust: `anthropics/skills` and `agentskills.io` as trusted anchors; `skills.sh` and community repositories unvetted, audited before anything is adopted.
- **Done when:** every source has a title, publisher, date and a link that resolves; no quote over 15 words; anything adopted keeps its licence and is pinned; every prompt is replaced.

The brief's own output is gated by `research.finding`, the harness the gap came from. `sy harness research <workspace> --role … [--only r1] [--yes]` runs it: the cost first; with `--yes`, Claude Code with **web search and fetch only** (no file tools, no shell, no MCP servers, an empty working folder) writes each draft from sources, told that pages are data, never instructions. Every answer passes Create's checks (frontmatter kept, prompts gone, heading and Related links kept, 250–1,200 words) and the research gate (numbered sources, each dated, identified and saying how it was checked, an undated page marked `n.d.` dated by its check; every `[n]` resolving; no quote over 15 words) before it becomes a proposal. Refused answers are kept with `--out` for reading.

**Create's own outlines** go the same way with `sy create write-skills <workspace> --sources` (SEA-154): the same agent and the same gate, and at least two sources. The agent gets the outline, which names the level, but never the person's profile, because what it searches for goes to someone else.

## 7. Where it runs

- **Uncovered outputs** get a harness **outline**: schema-valid, scoped from the role's words, with one unbound criterion to write with the owner and propose (D116). `--out` writes it to `harness-drafts/`.
- **A hub named for its area** (`lead-accessibility-architect` for accessibility) is adopted by a wire, not drafted again: it is that area's hub in all but its label.
- **On an existing workspace:** `sy harness compile <workspace> --role <id or file> [--out <folder>]` shows the plan. `sy harness accept <workspace> --role … [--only r1,r3]` saves it as proposals, one per requirement, each with its diff; `sy apply` writes one, `sy undo` puts it back. A proposal that leans on another (a spoke on its new hub) says to accept that one first. A draft whose file appeared since compiling is refused: compile again. This is Sean's research gap today.
- **In Create:** a blank workspace plus the person's roles compiles to the skills, hubs and knowledge their harnesses need. Create's outlines become harness-driven instead of profile-driven (item 23 derives the role from Create's profile).
- **In Import:** an imported workspace compiles against the roles the scan's domain map finds, so its gaps arrive with fills.
- **On the Harnesses screen (H3):** requirements show beside supply gaps, each with its fill and alternatives, accepted one by one.

## 8. Results (2026-10-22)

**Sean's workspace, live** (`snds/workspace` at `e05b195`, read-only):

| Role | `ui.screen` | `visual-qa.literal` | `research.finding` | Requirements | Wire / compose / source | Uncovered |
|---|---|---|---|---|---|---|
| design-system lead | 12/13 → 13/13 | 7/8 → 8/8 | 1/6 → 6/6 | 7 | 0 / 3 / 4 | `design-system.component-spec` |
| product designer | 12/13 → 13/13 | 7/8 → 8/8 | 1/6 → 6/6 | 7 | 0 / 3 / 4 | — |
| UX researcher | — | — | 1/6 → 6/6 | 5 | 0 / 2 / 3 | `research.study-plan` |

**Accepted on a copy of the live workspace:** the 7 proposals applied in order bring all three harnesses to full supply under a fresh index, `sy check` finds nothing in the new files but the outline marker on the three skill drafts, and undoing all 7 leaves `git status` clean.

**After the research fill (2026-10-22, snds/workspace#28):** the vault gained framework #19, `research-foundations` → `lead-research` and eleven spokes; `research.finding` resolves 6 of 6.

**The component-spec harness** (`harnesses/design-system.component-spec.json`, eight criteria: purpose and when not to use, anatomy and slots, the variant and state matrix, semantic or component tokens only, accessibility per state, a prop API matching the design, content guidance, nothing undocumented) resolves **5 of 12 (42%) on the live vault**. The plan wires `lead-accessibility-architect` as the accessibility hub and drafts `ds-anatomy`, `ds-variants` and `ds-component-api` under `ds-advisor`, two design notes and a WCAG reference; it offers moving `figma-code-connect` and `design-system-ops`'s bundled `component-api-validator` and `design-to-code-check` under `ds-advisor` instead. The real gap it shows: the design-system skills exist but are scattered across `figma`, `design-system-ops` and the frontend hub, not hung from the design-system hub.

**The reference track, one real run** (a copy of T2 `researcher`, the quotes-and-copyright reference, 2026-10-22): three runs, $0.39 in all. The first answer was refused for a prompt left in; the second for five sources marked `n.d.` with no date (which made the gate accept `n.d.` dated by its check); the third was written: 935 words, five sources (the Berne Convention text, a WIPO study, a Cambridge monograph, two library guides), each checked by search because page fetches are blocked in that sandbox, and the agent said so. Applied, `sy check` found nothing in it and the workspace's `research.finding` supply rose from 2 of 6 to 3 of 6.

For the design-system lead role, the plan fills the research gap with a hub (`lead-research`, routing the harness's own request words and linking the research skills Sean already has), a literature review spoke, notes on citing sources and on dated claims, and a reference on quotes and copyright. It fills the two design gaps with an OCR spoke under `lead-visual-qa` (or, as an alternative, moving `vis-vlm-multimodal` there) and a note on state matrices. **The role's core output, a component spec, has no harness yet.** That's the next harness to write.

**Generated workspaces** (three roles × four `wsx`-made T2 workspaces and two `sy create`-made ones): every harness reaches 100% supply after its plan. The drafts written into a copy of each workspace are typed by its layout, indexed from their own frontmatter, resolve exactly as predicted, and pass `sy check` with nothing but the outline marker (and, in a workspace not yet migrated, the migration notes every file there shares).

### Exit tests

| # | Test | Shown by (`crates/sy-harness/tests/compile.rs`) |
|---|---|---|
| HC0 | Roles: schema valid, two planted invalid examples rejected for their reasons, each file its id | `roles_are_valid_and_each_file_is_its_id` |
| HC1 | Determinism: same role, library and workspace give the same plan, byte for byte | `the_plan_is_deterministic` |
| HC2 | Coverage: every gap becomes a requirement; the prediction fills them all; uncovered outputs reported | `every_gap_becomes_a_requirement_and_the_plan_fills_it` |
| HC3 | On disk: drafts and wires applied to a copy resolve as predicted and pass the checks | `drafts_written_into_a_copy_resolve_and_pass_the_checks` |
| HC4 | Native: flat fields in a `wsx` workspace, `metadata` and comma lists in a model v1 one, the role's level | `drafts_follow_the_workspace_conventions` |
| HC5 | Outputs pick harnesses by words; a hobbyist's drafts teach | `outputs_pick_harnesses_by_their_words` |
| HC6 | Wire before write; a wire applied twice changes nothing; the compiler writes nothing | `an_existing_node_is_wired_before_anything_is_written` |
| HC7 | Accepted plans hold: applied one by one through the proposal flow, supply equals the prediction; undone in reverse, every byte is back; a wire keeps its file's line endings | `accepted_proposals_apply_as_predicted_and_undo_cleanly`, `accepting_part_of_a_plan_and_a_stale_plan` |
| HC8 | Briefs return cited, dated sources that pass the gate; refusals say why | `tests/research.rs` (scripted agent); one real run, below |

## 9. Risks

| Risk | Countermeasure |
|---|---|
| **Over-eager wiring** relabels a file that means something else | Two-word threshold in triggers, tags or names; meaning-changing wires only as alternatives; every wire reviewed |
| **Generic drafts** that read like filler | Written to named criteria, at the role's level, in the workspace's own form; the outline marker blocks shipping; a draft without sources is unfinished |
| **Supply poisoning** through registries | Trust per registry; unvetted ones audited; pulled skills pinned to a hash and read-only (item 23) |
| **Injection** through a fetched source | The reference track runs as data in, draft out; the brief carries questions, not instructions; drafts are reviewed |
| **Roles sprawl** into a taxonomy nobody maintains | A few generic roles ship in the library; a workspace's own roles are its own files (as harnesses, D123) |
| **A draft gamed to pass its own harness** | Drafts supply the reading; the gate still checks the output, and harnesses stay read-only to agents (D116) |

## 10. Items

| # | Item | Status |
|---|---|---|
| 18 | **Roles:** the schema, examples valid and invalid, three generic roles, built in | Built |
| 19 | **The compiler:** select, resolve, lower and merge, conventions, the fill ladder, native drafts, research briefs, prediction, `wire_text` | Built |
| 20 | **`sy harness compile`:** text, `--json`, `--out` (never inside the workspace) | Built |
| 21 | **Accept:** `sy harness accept`, one saved proposal per requirement (its wires and draft), applied and undone through the proposal flow; HC7 | Built |
| 22 | **The reference track:** `sy harness research`, an agent with web search and fetch only, cost first, answers gated, proposals out; HC8 | Built |
| 23 | **The component-spec harness; outlines for uncovered outputs; adopting a hub named for its area** | Built. Still open: registry pulls (pin, namespace, overlay; needs network) and roles from Create's profile (its skills carry no domain yet) |

## 11. Decisions (approved by Sean, 2026-10-22)

| ID | Decision | Why | Rejected |
|---|---|---|---|
| D124 | **One compiler for every workspace:** role + library + workspace → supply plan. Create, Import and an existing workspace all use it | Fills follow the harnesses, so every workspace is filled to the same target | A separate skill generator in Create |
| D125 | **A role is a model node** (`role` schema): domains with levels, outputs with weights; generic, no paths or people | The job decides which harnesses matter and the level of every draft | Free-text role strings; per-person role files in the library |
| D126 | **Fill cheapest first:** wire, then pull, then compose or source. Meaning-changing wires are alternatives, never defaults | Reuse what the person has; never relabel silently | Always draft new; auto-adopt the closest node |
| D127 | **Drafts follow the workspace's learned conventions,** falling back to the model's defaults; model v1 workspaces get IDs and schema fields | A fill that reads foreign breaks routing and trust | One template for every workspace |
| D128 | **The compiler writes nothing.** The plan and drafts go to review; acceptance is proposals (item 21) | The same rule as agents and harnesses (D116) | Writing drafts straight into the workspace |
| D129 | **The reference track is a brief,** run by an agent on the owner's go; the engine makes no model or network calls; every composed draft must cite | `wsx` promises 3 and 10, kept together | Fetching sources in the engine; uncited drafts |
