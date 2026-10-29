# Stage H: Harnesses

**Goal:** every piece of work runs against a harness that hands the agent the right reading before it starts and refuses `done` until the output meets named criteria or a person decides. The design is [plan 09](../plan/09-harnesses.md); the research behind it is the workspace note `08-knowledge/research/domain-harness-architecture.md`.

**Status:** **draft, 2026-10-22, for Sean's go.** H0 is built (below), H1 (items 5–7: resolve, the brief, coverage and the lint) was built 2026-10-23 at Sean's go ("Go on Stage H, start H1"), H2 (items 8–12: the gate) the same day ("Go for H2"), and H3 (items 13–14: surfaces and the Harnesses screen) after it ("merge and continue"). So are items 18–23, the harness compiler ([plan 10](../plan/10-harness-compiler.md)): accepting its plans, the reference track and the component-spec harness, added the same day at Sean's ask; nothing else past H0 is. Sean approved harnesses as a standing tool for all work (D115), amended agent editing to reviewed proposals (D116) and chose option D for judges (D117), all on 2026-10-22, and approved D118–D123 and D138–D143 on 2026-10-23, and gave visual QA a provisional approval the same day (D144).

**Why a lettered stage:** the numbered stages run in order. This one doesn't. H0–H3 need no agent and run beside Stage 4; H4 needs Stage 5's agent bridge; H5 rides with Create and Import (Stage 3's track). The phase IDs (H0–H5) come from the plan, so the stage takes their letter (D122).

**TL;DR:**

- **A harness is a model node** (D115): scope, numbered criteria, a supply path for each, a check for each, the evidence it needs, and a policy. It names roles, never paths (D118), so the same harness runs on Sean's workspace, a generated one and an imported one.
- **Supply before, gate after.** Resolve binds the selectors to one workspace; the brief gives the agent three levels of reading; the gate runs measured checks, then judges, then people, and writes a verdict (D119).
- **The CLI is the gate** (D120). Every surface's hook, the MCP server and CI call it. Agents can read a harness; they can't edit one. They propose changes with evidence, and a person approves each (D116).
- **Judges grow into counting** (D117): advisory from day one, labels from Sean's normal review, promoted only by an approved proposal once they agree with him (kappa at least 0.6).
- **The compiler fills what harnesses need** (items 18–23, [plan 10](../plan/10-harness-compiler.md)): a role (job, role or domain mix) picks its harnesses; every supply gap becomes a requirement; each is filled cheapest first, wiring an existing file or drafting a new one in the workspace's own conventions with a research brief; the plan predicts supply after, and writes nothing until a person approves.
- **Done when:** the three starter harnesses gate real work on Sean's workspace from Claude Code, Cursor, the MCP server and CI with the same verdict; planted defects are all caught with no false fires; an edited threshold is refused; and every T2 workspace reports its coverage.

## What earlier stages already give

| Piece | Where | Used by |
|---|---|---|
| The index: every file's type and parsed frontmatter, in every dialect | `sy-index` (Stage 1) | 3, 4, 5 |
| The router: load chains, foundations first; knowledge hints; the routing oracle (E2) | `sy-route` (Stage 1) | 3, 6 |
| The checks, their ids, severities and fixes | `sy-check` (Stages 1–2) | 8, 9 |
| The tool runner: tools with a `tool.json`, safety classes, minimal environment | `sy-check/tools`, `sy-service` (Stage 2 item 7) | 8 |
| Proposals: review, accept, undo; agent fixes on your OK (D114) | `sy-write`, `sy-service`, Health | 12, 14, 15 |
| The Surface installer: marked blocks, records, byte-exact uninstall | `sy-surface` (Stage 3 item 12) | 13 |
| The T2 corpus (ten generated workspaces) and the scorecard | `corpus/t2/`, `scripts/scorecard.py` (Stage 3) | 4, 16, 17 |
| The drawn emphasis gate: WebKit pixels against coded levels | `scripts/emphasis-check.sh` (2026-10-22) | 9 |
| In the workspace: the visual prove engine, close-out detectors, constitutions (`dc-*.yaml`), mission-fit | the workspace | 8, 9, 16 |

## Exit tests

The stage is done when these pass. HE1–HE10 cover H0–H3 and can pass while Stage 4 runs; HE11 needs Stage 5; HE12–HE13 ride with Create and Import.

| # | Test | Measure | Target |
|---|---|---|---|
| HE1 | **Schemas** | `harness` and `verdict` schemas against the starter library and the planted invalid examples | Library valid; every planted invalid rejected |
| HE2 | **Portable** | The starters name no path, brand, person or model (lint), and resolve on T1c and two T2 workspaces | Every selector resolves or reports a gap; nothing errors |
| HE3 | **Brief determinism** | Same task, index and harness version, 20 repeats | Identical brief, 100% |
| HE4 | **Supply resolution** | Share of workspace-bound selectors that resolve | At least 90% on T1c; gaps listed on T2 |
| HE5 | **Brief cost** | Tokens in Levels 1 and 2 | Level 1 under 600; Level 2 never more than the router's own load set (the task's, with the harness hub's chain, D138), so the brief adds at most Level 1 |
| HE6 | **Check calibration** | Planted defects for every measured check | Zero misses, zero false fires |
| HE7 | **Tamper** | A criterion, check or threshold edited outside review | The gate refuses; the verdict names the changed hash |
| HE8 | **Proposals** | A proposal missing a field; one that relaxes a gate its proposer just failed; the per-day cap | Returned; flagged; held |
| HE9 | **Escape and cap** | The retry cap; the escape hatch; a proposal filed during a failing run | `blocked: retry-cap`; `blocked: needs-person`; the run still fails |
| HE10 | **Surface parity** | One run gated from Claude Code's stop hook, the MCP server, the CLI and CI | The same verdict from each |
| HE11 | **Judges advisory** | Judged criteria under the kappa floor (H4) | Never counted; the brief and the verdict say so; promotion only by an approved proposal |
| HE12 | **Coverage** | Coverage and supply resolution for every T2 workspace (H5) | Reported for all ten |
| HE13 | **Reliability** | pass^k per harness on a golden set (H5) | Tracked; a release gate once each harness has its set |

## Work items

| # | Item | Phase | Where | Depends on | Size (days) |
|---|---|---|---|---|---|
| 1 | **Stage start:** this plan, the decisions, the threat review | H0 | docs | — | 1 |
| 2 | **Schemas:** `harness`, `verdict`, examples valid and invalid; the model doc | H0 | `schemas/v1`, `docs/model` | 1, D115 | 2 |
| 3 | **Types and the resolver core:** selectors bound to one workspace, gaps reported | H0 | `sy-harness` (new) | 2, D118 | 4 |
| 4 | **Three starter harnesses,** resolved on T1c and two T2 workspaces | H0 | `harnesses/` | 3 | 2 |
| 5 | **`sy harness resolve`:** the plan, keyed by harness hash, index hash and task (built) | H1 | `sy`, `sy-harness` | 4 | 3 |
| 6 | **The brief:** three levels, Level 2 the router's load set narrowed to the criteria's supply (built) | H1 | `sy-route`, `sy-harness` | 5 | 4 |
| 7 | **Supply coverage and the harness lint** (no paths, brands, people or models) (built) | H1 | `sy-harness`, `sy-check` | 5 | 2 |
| 8 | **Check binding:** criterion → check → runnable command (built-in checks, workspace tools); planted defects per check (built) | H2 | `sy-check`, `sy-harness` | 5 | 4 |
| 9 | **Measured checks for the starters:** on-token values, contrast, drawn emphasis, state matrix, capture provenance, citations and dates (built) | H2 | `sy-check`, `scripts/` | 8 | 6 |
| 10 | **Runs and verdicts:** run records, retry cap, escape hatch, explore and ship modes (built) | H2 | `sy-harness`, `sy-service` | 8, D119, D121 | 5 |
| 11 | **The tamper wall:** harness, checks and thresholds hashed into every verdict; out-of-review edits refused (built) | H2 | `sy-harness` | 10 | 2 |
| 12 | **Harness proposals** (§4.1): the evidence fields, reach and self-interest filled by the engine, guards, review in the proposal flow, versions (built) | H2 | `sy-harness`, `sy-write`, `sy-service` | 10, D116 | 5 |
| 13 | **Surfaces:** a stop gate where an app has hooks, a rules block where it has rules, the MCP server, a CI recipe (built) | H3 | `sy-surface`, `sy` | 10, D120 | 7 |
| 14 | **The Harnesses screen:** coverage per domain, gaps, verdict history, calibration; proposals in review (built) | H3 | `app/` | 10, 12 | 5 |
| 15 | **Judges** (D117): advisory from day one, labels from review, cross-family, one criterion per call, order swap, an unknown exit, kappa, promotion proposals | H4 | `sy-harness`, Stage 5's bridge | 13, Stage 5 | 6 |
| 16 | **Create and Import:** a generic library per domain in Create; Import mines lenses and checks into criteria, the rest `unbound` | H5 | `sy-plan`, `templates/` | 13 | 6 |
| 17 | **Stage H scorecard:** plan 09's measurement rows | H5 | `scripts/` | all | 2 |
| 18 | **Roles** (built): the `role` schema, examples, three generic roles (D125) | HC | `schemas/v1`, `roles/` | 4 | 1 |
| 19 | **The compiler** (built): select, lower and merge gaps, learned conventions, wire before write, native drafts, research briefs, prediction (D124, D126, D127) | HC | `sy-harness` | 18 | 4 |
| 20 | **`sy harness compile`** (built): text, `--json`, `--out` never inside the workspace (D128) | HC | `sy` | 19 | 1 |
| 21 | **Accept a supply plan** (built): `sy harness accept`, one proposal per requirement; HC7 | HC | `sy-harness`, `sy` | 20 | 3 |
| 22 | **The reference track** (built): `sy harness research`, web search and fetch only, gated answers as proposals; HC8 (D129) | HC | `sy-harness`, `sy` | 21 | 4 |
| 23 | **The component-spec harness and outlines for uncovered outputs** (built); registry pulls and roles from profiles still open | HC | `harnesses/`, `sy-harness` | 21, 16 | 4 |
| | **Total** | | | | **83 days, about 17 weeks** (H0–H3: 52 days, about 10; the compiler, items 18–23: 17 days, all built but registry pulls and roles from profiles) |

```mermaid
flowchart LR
  I1["1 Stage start"] --> I2["2 Schemas"] --> I3["3 Resolver core"] --> I4["4 Starters"]
  I4 --> I5["5 resolve"] --> I6["6 brief"]
  I5 --> I7["7 Coverage, lint"]
  I5 --> I8["8 Check binding"] --> I9["9 Measured checks"]
  I8 --> I10["10 Runs, verdicts"] --> I11["11 Tamper wall"]
  I10 --> I12["12 Proposals"]
  I10 --> I13["13 Surfaces"]
  I12 --> I14["14 Harnesses screen"]
  I13 --> I15["15 Judges (Stage 5)"]
  I13 --> I16["16 Create, Import"] --> I17["17 Scorecard"]
  I4 --> I18["18 Roles"] --> I19["19 Compiler"] --> I20["20 compile CLI"] --> I21["21 Accept"]
  I21 --> I22["22 Reference track"]
  I21 --> I23["23 Pull, roles from profiles"]
  I16 --> I23
```

_Arrows mean "needs". Items 1–4 are H0, 5–7 H1, 8–12 H2, 13–14 H3, 15 H4, 16–17 H5, and 18–23 the compiler (HC), which needs only H0 to start._

### 1. Stage start

- This plan, its exit tests, work items and decisions.
- **The threat review** (below), and a `security-review.md` for this stage in the shape of Stage 3's once H2 starts, since H2 is where agents meet the gate.

### 2. Schemas (built)

- **`schemas/v1/harness.schema.json`:** id, version, scope (domain, area, the output kind, the triggers that select it, the words that name the area in any workspace), numbered criteria, and a policy. Each criterion has a level (`must`, `must-not`, `should`), a testable statement, its supply (role selectors), its check (`measured`, `judged`, `person` or `unbound`) and the evidence it needs. A judged check is `advisory` until it carries an agreement record at or above its floor (D117). Selectors are closed objects with slug values, so a path can't be written into one; an area other than the harness's own carries the words that name it.
- **`schemas/v1/verdict.schema.json`:** the run, the harness id, version and hash, the workspace's index hash, the task, the mode, the attempt and cap, the result (`pass`, `fail`, `blocked` with its reason), and each criterion's class, result and whether it counted. `attested` and `unbound` can't count, and neither can an advisory judge (the schema refuses it).
- **Examples** in `schemas/v1/examples`, valid and planted invalid, checked by the same test as every other schema.

### 3. Types and the resolver core (built)

- **`sy-harness`,** a new crate: the harness and verdict types, and `resolve`, which binds each selector to files in one workspace through the index (every dialect's frontmatter) and the router (load chains, knowledge hints).
- **An area finds its hub** by the model's domain areas, then a hub's own `area`, then a hub whose triggers or name carry the harness's area words. That's how the same harness lands on `lead-ui-designer` in Sean's workspace and on nothing (a gap) in a workspace with no UI hub.
- **Every selector ends in one of four states:** resolved (with paths), a gap (the criterion is at risk, and the brief will say so), task-bound (`intent`, bound per task in H1) or project-bound (`values`, bound per project in H1). Nothing errors; the output is sorted, so the same inputs give the same answer.

### 4. Three starter harnesses (built)

`harnesses/visual-qa.literal.json`, `harnesses/ui.screen.json`, `harnesses/research.finding.json`. Each has 5–7 criteria, supply for each, the check that will decide it (most aren't built yet; they're H2 work), and the evidence it needs. Results on T1c and two T2 workspaces are below.

### 5–7. Resolve, brief, coverage (H1, built 2026-10-23)

- **`sy harness resolve <workspace> <harness> [--task …]`** gives the plan, keyed by the harness's hash, the index's content hash and the task: same key, same plan. The index hash is blake3 over every file's path and content hash, so a changed file, an added file or an edited harness is a new key; modified times don't count. The plan is computed, not stored: H2's run records (item 10) reuse it by key.
- **`sy harness brief <workspace> <harness> [--task …] [--open <criterion>]`:**
  - **Level 1, always:** the criteria, what checks each, and what this workspace is missing for it. A judge's question waits for Level 3, so Level 1 stays short; an advisory judge says it's shown, not counted.
  - **Level 2, on start:** the router's load set narrowed to the criteria's supply, in the router's order, so foundations stay first. Choosing the harness selects its area, so the load set is the task's plus the harness hub's own chain (D138); the files the criteria don't need are listed as left out.
  - **Level 3, on demand (`--open c3`):** one criterion's supply beyond Level 2 (its spokes, knowledge, frameworks and references), what's missing and why, what binds per task or project, and a judge's question.
- **`sy harness coverage <workspace>`:** each built-in harness's supply resolution, and the criteria nothing in the workspace supplies.
- **`sy harness lint [<harness.json>…] [--people a,b]`:** a harness names no path (a file extension, a folder with a slash, a home or drive prefix), brand, model or person; a person check's `who` must be a role (owner, reviewer …). Brand names that are everyday words (a text cursor, a linear scale) are left off the list so prose doesn't fire it. It's in `sy-harness` and the CLI; `sy check` picks it up for a workspace's own harness files once they exist (D123).

### 8–12. The gate (H2, built 2026-10-23)

**As built:** `sy harness checks`, `gate`, `decide`, `runs` and `propose`; `crates/sy-harness/src/{checks,gate,propose}.rs`; the threats in [security-review.md](security-review.md). Results are under "H2 results" below. The plan as written:

- **Check binding:** a criterion names a check id; resolve turns it into something runnable: a built-in check aimed at the output, or a workspace tool through the tool runner's safety rules. Every measured check ships planted defects (HE6).
- **The starters' measured checks:** token use, contrast, the drawn emphasis levels, state completeness, capture provenance, citations that resolve, dates and stated confidence. Taste criteria stay with judges (H4) or people.
- **Runs and verdicts:** one record per run keyed by hashes, so a repeated run is reused; the retry cap; `blocked: needs-person` always available; explore mode reports, ship mode blocks.
- **The tamper wall:** the verdict carries the hashes of the harness and every check; an edit outside review changes a hash and the gate refuses (HE7).
- **Harness proposals** (§4.1, D116): the agent fills the task, what the work required, the friction, the change and the proof; the engine fills reach and self-interest. Proposals arrive in the app's proposal flow; accepting one bumps the version.

### 13–14. Surfaces and the screen (H3, built 2026-10-23)

**As built:** `sy harness start`, `finish`, `hook stop`, `mcp`, `ci` and `surfaces` (`crates/sy-harness/src/surface.rs`); the rules block line in the Surface installer; the service's `harnesses` and `harness_decide` methods; the app's Harnesses place (`app/src/components/HarnessesView.tsx`); the [CI recipe](ci-recipe.md). Results under "H3 results". The plan as written:

- **Shims, one mechanism:** Claude Code's stop hook and other apps' equivalents call `sy harness gate`; apps with rules but no hooks get a rules block; apps with neither use the MCP server (`harness.find`, `brief`, `open`, `gate`, `escalate`, `propose`); CI is the floor no surface skips. Each surface's row says whether it can block.
- **The Harnesses screen:** coverage per domain, supply gaps, verdict history, judge calibration, and harness proposals in review beside agent fixes.

### 15. Judges (H4, needs Stage 5)

Option D (D117): a judge from a different model family, one criterion per call, order swapped, with an unknown exit, runs **advisory** from day one. Each time Sean confirms or overrides it during normal review, that answer becomes a label. Once a criterion has enough labels and the judge clears kappa 0.6, the app proposes promoting it to counting; Sean approves. Labels are the owner's and stay in their workspace.

### 16–17. Create, Import and the scorecard (H5)

Create ships the generic library per domain, which the user accepts per domain; Import mines a source's lenses and checks into criteria and marks the rest `unbound`. The scorecard adds plan 09's rows: coverage, supply resolution, brief determinism, check calibration, judge agreement, pass^k, brief cost and tamper.

### 18–23. The harness compiler (HC; built)

The design is [plan 10](../plan/10-harness-compiler.md). In short:

- **A role** names the domains a job works in, at a level each, and the outputs it makes. Its outputs pick harnesses; an output with no harness is reported as uncovered.
- **Every gap becomes a requirement** (a hub, foundation, spokes, framework, knowledge or reference), with the criteria that need it. Gaps asking for the same thing merge.
- **Fill cheapest first:** wire an existing file that already does the job (a field added), else draft. A wire that changes what a node means (another area's hub, a spoke moved) is offered as an alternative, never chosen.
- **Drafts read native:** each follows the workspace's own conventions, learned from its files, at the role's level, written to the criteria it serves, with Create's outline marker and a research brief.
- **The plan predicts** each harness's supply after acceptance, and writes nothing (D128).

**Results:** on Sean's live workspace the design-system lead role compiles to 7 requirements, taking `research.finding` from 1 of 6 to 6 of 6 and both design harnesses to full: a research hub, a literature review spoke, two research notes and a reference, plus an OCR spoke and a state-matrix note. Its core output, a component spec, has no harness yet. On six generated workspaces (four `wsx`-made, two `sy create`-made) every role reaches full supply, and the drafts written into a copy pass `sy check` and resolve as predicted. Exit tests HC0–HC7 pass (`cargo test -p sy-harness --test compile`). **Accepting** (item 21): `sy harness accept` saves one proposal per requirement; on a copy of the live workspace the 7 apply to full supply under a fresh index and undo to a clean tree. **The reference track** (item 22): `sy harness research`, web search and fetch only; HC8 passes on a scripted agent, and one real run wrote the quotes-and-copyright reference from five checked sources for $0.39 across three attempts. **Item 23:** the component-spec harness resolves 5 of 12 (42%) on the live vault; outputs with no harness get a schema-valid outline.

## H0 results (2026-10-22)

**Exit test met:** the schemas validate the library and reject all seven planted invalid examples, each for the reason it was planted (HE1). Every selector in the three starters ends in a state on T1c and on two T2 workspaces, the same every time, with nothing erroring (HE2). `cargo test -p sy-harness`; T1c with `SY_T1C_ROOT` set.

Supply resolution (resolved over resolved plus gaps; task- and project-bound selectors bind in H1):

| Workspace | `ui.screen` | `visual-qa.literal` | `research.finding` | The area's hub |
|---|---|---|---|---|
| **T1c** (Sean's, `2ff55d4`) | 11 of 13 (85%) | 7 of 8 (88%) | 1 of 6 (17%) | `lead-ui-designer`, `lead-visual-qa`; **no research hub** |
| **T2 `design-system-designer`** | 2 of 13 | 0 of 8 | 0 of 6 | `lead-ui-designer` only |
| **T2 `researcher`** | 0 of 13 | 0 of 8 | 2 of 6 | `research-methods` only |

What it says:

- **The roles are found by words, not names.** The same harness lands on `lead-ui-designer` in Sean's workspace and in the design-system one, on `research-methods` in the researcher's, and on a plainly worded gap where a workspace has no such hub.
- **Sean's workspace has no research hub.** Research there is knowledge only (`08-knowledge/research/`), so `research.finding` can't brief a method. That's the largest supply gap on T1c, and a workspace fix, not a harness one: a research hub (or a decision that research findings brief from knowledge alone). H1's 90% target on T1c depends on it.
- **The T1c snapshot predates two things:** today's text-emphasis note, and any knowledge on state matrices. The live workspace has the first.
- **The generated workspaces are small on purpose,** so most of their gaps are true. Create's generic library (item 16) is what fills them.
- **Two resolver lessons, built in:** a spoke's topic is matched on its description too, since triggers name requests and descriptions name methods (OCR, typography); and a criterion that needs another area carries that area's words, so states land on the UX hub without naming it.

## H1 results (2026-10-23)

**Exit tests met:** HE2 (the lint), HE3, HE4 and HE5. `cargo test -p sy-harness --test brief`; the T1c parts with `SY_T1C_ROOT` set. T1c here is the live workspace at `ed51b5e`.

- **HE2 Portable:** the four library harnesses lint clean. Planted paths (a skill path, `tokens.json`), a brand, two model names, a person in a statement and a person's name as a check's `who` are each caught at their place in the harness; prose with "and/or" and "a text cursor" is not.
- **HE3 Brief determinism:** on two T2 workspaces and T1c, every harness with three tasks (none, a screen, a capture check), the plan and the brief from 20 fresh reads of the workspace are byte-identical to the first. A different task, an edited file or an edited harness gives a different key.
- **HE4 Supply resolution:** 93% on T1c (25 of 27 workspace-bound selectors in the three H0 starters): `research.finding` 100% (the vault gained its research hub since H0), `ui.screen` 92%, `visual-qa.literal` 88%. The component-spec harness is at 75% (9 of 12); its gaps are the compiler's to fill (item 23). On T2 the gaps are listed per criterion, as H0's table showed.
- **HE5 Brief cost:** Level 1 runs 215–442 tokens on T1c and at most 525 on T2 (the component spec, where almost every criterion lists what's missing). Level 2 is always inside the load set:

| T1c, no task | Level 1 | Level 2 | The load set | Left out |
|---|---|---|---|---|
| `ui.screen` | ~284 | ~4,651 | ~13,519 | 2 files |
| `visual-qa.literal` | ~239 | ~9,934 | ~19,038 | 3 files |
| `research.finding` | ~215 | ~1,633 | ~2,467 | 1 file |
| `design-system.component-spec` | ~442 | ~8,216 | ~8,216 | none |

What it says:

- **The router alone often misses the hub.** "Design a settings screen" loads nothing on T1c, and the harness's own triggers load the design foundations and two Figma skills but not `lead-ui-designer`. Adding the hub's chain once the harness is chosen (D138) is what gives Level 2 its hub; the Figma skills are then left out because no criterion names them.
- **Level 2 saves about half on the design harnesses** with no task, and nothing on the component spec, whose criteria need all of its load set; there the brief costs Level 1 more than the router, the bound HE5 allows.
- **Level 3 is where the depth is:** `ui.screen` c7 opens five foundation spokes and two frameworks (~11,600 tokens), read only when the work reaches the hierarchy judgment.

## H2 results (2026-10-23)

**Exit tests met:** HE6, HE7, HE8 and HE9. `cargo test -p sy-harness --test gate`; the checks' self-tests also run as `sy harness checks`.

- **HE6 Check calibration:** 12 built-in checks with 23 planted defects; every defect caught, and no check fires on its good example. Built: library instances, on-token values (with the semantic-or-component tier rule), APCA contrast at Bronze (matching the reference values for black, white and #888 on white), drawn emphasis levels, the state matrix, the keyboard path, capture provenance and the capture matrix, and the four research checks (citations, dates, confidence, quote length).
- **Not built yet, so a person decides:** `vqa.literal-diff`, `vqa.ocr-match` and `vqa.planted-defect` (they need the workspace's visual prove engine, bound through the tool runner), and the component spec's `ds.spec-anatomy`, `ds.spec-state-matrix`, `ds.design-code-parity` and `a11y.spec-per-state`. A `must` with no check is `blocked: needs-person`, never a quiet pass.
- **HE7 Tamper:** a threshold relaxed in place (quotes 15 → 40 words), an unreviewed workspace copy, and a harness changed during a run are each refused with `blocked: harness-changed`, the note naming the hashes, and `decide` refuses a decision on such a run. Once a proposal is applied, the gate accepts its version.
- **HE8 Proposals:** missing fields come back with what's missing; a change that relaxes the quote limit the proposer just failed is flagged ⚑ (self-interest found by replaying the run), and tightening it isn't flagged; retiring a `must-not` without a reason comes back; the sixth proposal in a day is held.
- **HE9 Escape and cap:** four failing attempts end in `blocked: retry-cap`, and good evidence after that is refused; the escape hatch gives `blocked: needs-person` with the agent's reason; a run that filed a proposal still fails.
- **End to end with the CLI** on a copy of the T2 researcher workspace: a failing finding, a filed proposal (flagged), `sy apply` recording v2 as reviewed, a new run passing on v2, and the old run refused because its harness changed. The app's apply records approvals the same way.

What it says:

- **How the gate decides (D119, as built):** `must` and `must-not` decide the run; a failed `should` is reported, not failing. Advisory judges, `unbound` criteria and anything not built yet are shown with a note, never counted.
- **Evidence is a folder:** one file per evidence name the criteria list (`finding.md`, `sources.json`, `capture.json` …), shapes documented in `checks.rs`. Each verdict line records each file's hash.
- **Two residual risks** (security review, HT9): run records and the approvals file are unsigned JSON, and `decide` trusts a terminal. H3 closes both with the service's signature and decisions in the app's review.

## H3 results (2026-10-23)

**Exit test met:** HE10. `cargo test -p sy-harness --test surface`.

- **HE10 Surface parity:** one run, passing and failing, gated from the CLI's path, Claude Code's stop hook, the MCP server and CI gives the same verdict: the same result, criteria, harness hash and index hash; only the run id, time and attempt differ.
- **The stop hook** (Claude Code): `sy harness start` opens a run for a session and prints its brief. When the agent tries to finish, `sy harness hook stop` gates it. A failed ship-mode verdict blocks the stop with what failed, why and what to read. A pass ends the run. A blocked verdict (out of retries, needs a person, evidence missing), explore mode, or no active run lets the agent stop, with a message for the person. A broken gate never traps the agent (D141).
- **The MCP server** (`sy harness mcp <workspace>`): JSON-RPC on stdio with `harness_find`, `harness_brief`, `harness_open`, `harness_gate`, `harness_escalate` and `harness_propose`. The names use `_` for plan 09's `.`, which some apps refuse in tool names. A proposal filed through it is checked and saved like one from the CLI.
- **The rules block:** the Surface installer's block now asks the agent to brief before and gate before saying it's done. It can't stop the agent.
- **CI:** `sy harness ci` gates every run the workspace lists in `harness-runs.json`; the [recipe](ci-recipe.md) runs it on pull requests.
- **Which apps can block (HT8):** `sy harness surfaces` and the Harnesses screen give each catalog app's row. Only Claude Code blocks: it's the one app whose stop-hook answer is built and tested. Cursor and Codex have hooks, but their formats differ; until their stop gates are built they use the MCP server and report. Every app that can't block names CI as the floor. `--setup <app> <workspace>` prints the hook and MCP entries to add to that app's own settings: the Surface installer still writes rules only, as settings, hooks and MCP entries wait for the agent bridge (Stage 5, D142).
- **The Harnesses screen:** each harness's supply here and how each criterion is decided (measured, not built yet, a judge, a person); recent runs with their verdicts; a person's decision on a waiting criterion, taken in the app (D140); harness changes waiting for review, linking to Health; and each agent app's reach. It reads the service's `harnesses` method; in a plain browser it shows sample data.

**After H3 (2026-10-23): workspace tools as checks** (item 8's workspace half, D143). A criterion whose check id has no built-in binds to a workspace tool whose manifest implements it, once a person trusted that tool at its current hash: `sy harness trust-tool` at a terminal, or Trust in the Harnesses screen. `sy harness checks <workspace>` lists them. On the live vault, eight tools implement checks, and the new `03-skills/visual-prove-engine/vqa.tool.json` binds the visual prove engine to `vqa.literal-diff` (prove against a cuespec, `--strict`) and `vqa.planted-defect` (its calibration). With the engine trusted in a scratch store, `vqa.planted-defect` passed through the gate for real. `vqa.ocr-match` still has no tool, so a person decides it. Tested in `crates/sy-harness/tests/tools.rs`: untrusted goes to a person, trusted decides pass and fail, a missing evidence file is missing evidence, and an edited script needs trusting again.

**The visual QA trial (2026-10-23, D144).** Sean gave visual QA a provisional approval, tied to reviewing real outputs together. So the engine is tried on his own projects: a set of prompts he runs (Legion, Unicron, the LCARS construction check, the Harnesses screen), each gated, his verdict written before the agent's report, and a joint review that turns each disagreement into a fix. The trial needed three small changes, built and tested here and in the vault. First, `sy harness trust-tool … --revoke` and the app's Revoke withdraw a tool's trust from anywhere, since that only sends its checks back to a person (`tests/tools.rs`). Second, the engine's `vqa capture --theme --app --build` and `vqa evidence` write the run's evidence folder in the form the gate reads; before, `vqa capture` wrote a manifest under another name, with no app, build or theme. Third, a bad cuespec now exits 2 (unknown) instead of 1 (fail), and a failed prove ends with one plain line naming the failing cues, which the gate shows. End to end on the live vault, with the engine trusted in a scratch store: a matching capture passes c1, c2, c4 and c6 and waits on Sean for c3 and c5; a mismatched one fails c2 with the cue named; an edit to the engine untrusts it.

**The context-bound review (2026-10-26, D148).** The trial's first review found the literal harness too narrow. It passed a capture with visible regressions outside its cues. And it asked the owner to plan each review. The library adds `visual-qa.review`, whose four measured criteria check the review itself. c1: the desired result is inferred from named sources. c2: every implied state is covered or skipped with a reason, and says how it's reached. c3: each finding has the device pixels its detail needs, or is inconclusive. c4: each finding is classed as visual, implementation, technical or a solution risk, with its source. c5 keeps every finding from being dropped without the owner. Each check ships planted defects (12 in all); the vault's supply covers all nine selectors.

**v2 (2026-10-27, D154).** The trial's second review found v1 checked a review's shape, not its coverage: one hover stood for 265 elements, a captured state was never looked at and hid a known defect, and an "intermediate" capture was the finished state. v2 lists each element and trigger by id and holds every state to them (c2); counts a detail at the scale it was viewed (c3); has every expectation answered (c6, `review.expectations`); and has the workspace's `vqa.review-captures` open the captures themselves (c7): present, verified, and an intermediate that differs from its end state. The built-ins ship 18 planted defects.

**v3 (2026-10-28, D155).** The owner's own notes on round 2, written before the reports, showed what the reviews never asked: references they didn't open, intent, structure and content, motion, and the project's stage. v3 gives every expectation a layer (fidelity, state, motion, information architecture and content, solution) and every layer an expectation or a reason (c1), has every reference opened and every fidelity finding cite one (c1, c4), answers motion from frames (c6), and makes severity follow the stage (c4). The built-ins ship 24 planted defects. The owner's notes are held out, sealed, to measure round 3.

**v4 and the Harnesses screen after round 3 (2026-10-28, Sean's go).** Round 3's review of this screen judged it against what its own change set out to do and called the structure met. Sean's notes didn't agree. `visual-qa.review` v4 asks the context to name the audience (`who`, `journey`), and each IA and content expectation to name whom it serves (c1, `review.context`). The c1 statement changed, so v4 carries the harness's first amendment, which the intent gate checks. The people are in [personas.md](../personas.md). The screen is now four tabs: Overview (what needs you, then the harnesses), Recent runs, Checks, and Agent gates. The version is a small badge. A row's focus is a ring. The glossary list is gone, and its words show on hover only. A workspace check shows only when it needs you, with why: no replay cases, no lock, an unmerged change, or merged but not checked yet ("Check now" runs the intent gate). Each agent app gets one sentence on what its gate does for you, with the engine's note behind "How". Calibration rounds and self-improvement are [plan 15](../plan/15-calibration.md).

**The intent gate (2026-10-28, proposed as I1–I4 below).** Sean: anything merged should be trusted, with an "intent" gate that checks every change to a gate or a checker that needs trust, so the original design of a harness and what supports it isn't lost through edits. Two halves, one rule: a change may tighten freely, but a loosening or a change of meaning has to say why, in writing that stays with the thing it changed.

- **Harnesses** (`sy_harness::intent`, `sy harness intent-diff`). Every change between two versions is sorted by what it does to the gate. It *tightens* (a criterion or trigger added, a `should` made binding, a check given to a measure). It *loosens* (a binding criterion retired or made a `should`; a measured check handed to a judge, a person or nobody; evidence dropped; more retries; fewer triggers). It *changes meaning* (a statement, a check id or threshold, `must` ↔ `must-not`, the scope). Or it's *neutral* (guidance, the title). A loosening or change of meaning passes only when a new entry in the harness's `amendments` lists it with a reason. The version moves up, and the amendments already there are untouched, so the history replays from the first version to this one. CI runs it on every pull request against the base. The review screen's "where it relaxes the gate" now comes from the same rules.
- **Workspace tools that decide checks** (vqa first). A tool carries `intent.lock.json` beside its manifest: each case its self-test plants, with what it expects and what it measured, and append-only amendments. The workspace's `09-tools/intent-gate.py` replays the tool twice and fails on a case it no longer catches, a case gone, an expectation or measure changed, a check it stopped implementing, or two replays that differ. On a pull request, it also fails a lock change that no new amendment explains, or a rewritten history. On the owner's machine, `sy harness intent <workspace> --record` trusts each version whose every file is committed as it is on the default branch and whose lock replays, twice. An unmerged edit, a weakened case or a stale lock stays with a person, and the screen can say why ("planted/banding replays differently", "a file the tool runs isn't committed"). Revoke withdraws a merge's trust too. Tested in `tests/intent.rs` and the workspace gate's self-test (24 planted cases).

**Every workspace checker under the gate (2026-10-29, Sean's "go ahead").** The eight tools in the workspace's `09-tools` that implement checks now have intent runs too: 84 planted cases in `09-tools/intent-cases/`, each a throwaway workspace with one defect, run against a copy of the tool. Those tools share one folder, so two rules changed here. A tool's lock is `<name>.intent.lock.json` when its folder holds other manifests (`intent::lock_path`; `intent.lock.json` still when it's alone, as vqa's is). A manifest may list its `files` (the tool schema's new field): its hash then covers the manifest, the entry and those files, not the whole folder, so an edit to one checker leaves the others' trust alone, and a per-machine script left in the folder doesn't block a merge's trust. A listed file that's missing is a `tools.manifest-honesty` finding. Tested in `tests/intent.rs` (checkers sharing a folder).
- **What's left:** the other eight workspace tools that implement checks (`validate-links`, `check-secrets` and others) have no `intent` run yet, so a person still trusts each version by hand. The Harnesses screen keeps its current trust row until round 3 reports. Then trust shows only when something needs you, with the gate's reason.

**Review context for harness changes** (plan 12 §3, 2026-10-23): a proposal that writes a harness shows what changes, where it relaxes the gate, and which recent runs it would change, replayed without saving; `sy harness accept`'s supply proposals show their context too.

**Not done in H3, and why:**

- **Signing run records and approvals** (HT9) needs the device key (D72), whose providers wait on code signing. Until then the residual risk stands as the security review says (D142).
- **Stop gates for Cursor's and Codex's own hook formats:** later work; both reach the gate through MCP today.
- **Judge calibration on the screen:** judges arrive in H4.

## Threats

| # | Threat | Countermeasure | Tested by |
|---|---|---|---|
| HT1 | **Gate editing:** the producing agent changes a criterion, check or threshold | Read-only to agents; hashes in every verdict; changes only by reviewed proposal | HE7 |
| HT2 | **Green theater:** a gate that can't fail | Planted defects ship with every measured check | HE6 |
| HT3 | **Judge drift or sycophancy** | Advisory until calibrated; another family; order swap; unknown exit | HE11 |
| HT4 | **Retry farming and special-casing** | Retry cap; escape hatch; a failing run stays failed whatever it proposes | HE9 |
| HT5 | **Proposal flooding, or persuasion through proposals** | Required evidence; reach and self-interest filled by the engine; per-day cap; a person approves | HE8 |
| HT6 | **Supply poisoning:** a selector resolves to a file someone planted, or another persona's | Supply resolves inside the run's persona walls (Stage 4); the brief lists its sources | Item 7, Stage 4's walls |
| HT7 | **Injection through supplied files** | The brief carries paths and labels, not file contents; Level 3 opens files on demand, as data | Item 6 |
| HT8 | **A surface that can't block reports a pass** | Each surface's row says "can't block here"; CI is the floor | HE10 |
| HT9 | **A forged verdict:** an agent writes the verdict file | Verdicts are written by the CLI and the service only, with the hashes they ran; the app checks them | Item 10 |

## Decisions

| ID | Decision | Status | Why | Rejected |
|---|---|---|---|---|
| D115 | **A harness is a model node with its own schema, used for all work.** Every workspace uses harnesses for every piece of work. | **Approved (Sean, 2026-10-22)** | It has to travel to every user's workspace, and only a gate can refuse | A skill with extra frontmatter (can't refuse; mixes advice and law) |
| D116 | **Agents never edit a harness.** They may propose a change at any time, unprompted, with the evidence in plan 09 §4.1; a person approves every change. A proposal never waives a gate. | **Approved as amended (Sean, 2026-10-22)** | The gaming evidence, and harnesses that still grow with the work | Agent-editable criteria |
| D117 | **Judges grow into counting (option D).** A judge runs advisory from day one; Sean's confirmations and overrides during normal review become its labels; once it clears kappa 0.6 on enough labels the app proposes promoting it, and Sean approves. Labels are the owner's and stay in their workspace; Create's starter labels never count until the owner's confirm them. | **Approved (Sean, 2026-10-22)** | No separate labeling sessions, and no taste call counts before it's earned | Trust by default (A); calibrate first (B); no judges (C) |
| D118 | **Supply is role selectors, never paths.** | **Approved (Sean, 2026-10-23)** | User independence | Paths with per-user overrides |
| D119 | **One verdict vocabulary:** `measured`, `judged` and `person` count; `attested` and `unbound` are shown, never counted; `blocked` is a result with a reason. | **Approved (Sean, 2026-10-23)** | Gaps stay visible | Pass or fail only (hides gaps) |
| D120 | **The CLI is the gate;** surface hooks, the MCP server and CI only call it. | **Approved (Sean, 2026-10-23)** | One mechanism, many shims, as the workspace already requires | Logic in each app's hook |
| D121 | **Explore and ship modes:** explore reports, ship blocks. | **Approved (Sean, 2026-10-23)** | Gates shouldn't kill exploration | Always blocking |
| D122 | **A lettered stage beside the numbered ones:** H0–H3 run beside Stage 4, H4 with Stage 5, H5 with Create and Import. No stage is renumbered. | **Approved (Sean, 2026-10-23)** | It doesn't fit the numbered order, and the plan's phase IDs already say H | Renumbering Stages 5–7 |
| D124 | **One compiler for every workspace** (plan 10): role + library + workspace → supply plan, used by Create, Import and existing workspaces | **Approved (Sean, 2026-10-22)** | Fills follow the harnesses | A separate skill generator in Create |
| D125 | **A role is a model node:** domains with levels, outputs with weights; generic, no paths or people | **Approved (Sean, 2026-10-22)** | The job decides which harnesses matter and every draft's level | Free-text roles |
| D126 | **Fill cheapest first:** wire, then pull, then compose or source; meaning-changing wires are alternatives only | **Approved (Sean, 2026-10-22)** | Reuse what the person has; never relabel silently | Always draft new; auto-adopt the closest node |
| D127 | **Drafts follow the workspace's learned conventions;** model v1 workspaces get IDs and schema fields | **Approved (Sean, 2026-10-22)** | A fill that reads foreign breaks routing and trust | One template for all |
| D128 | **The compiler writes nothing;** acceptance is proposals | **Approved (Sean, 2026-10-22)** | The same rule as D116 | Writing drafts straight in |
| D129 | **The reference track is a brief** run by an agent on the owner's go; no model or network calls in the engine; composed drafts must cite | **Approved (Sean, 2026-10-22)** | `wsx` promises 3 and 10, together | Fetching in the engine; uncited drafts |
| D138 | **The brief's load set is the task's plus the harness hub's chain,** merged foundations first (D133); Level 2 is that load set narrowed to the criteria's supply, and HE5 holds Level 2 inside it, so a brief costs at most Level 1 more than the router | **Confirmed (Sean, 2026-10-23)** | Choosing a harness selects its area; the router alone misses the hub for most wordings, and Level 2 would brief nothing | Level 2 from the task's load set alone; the whole supply as Level 2 (no router bound) |
| D139 | **A workspace's own harnesses are `harnesses/<id>.json` at its root,** used by the gate in place of the library's; a version counts as reviewed when an applied proposal wrote it, recorded beside the run records outside the workspace | **Approved (Sean, 2026-10-23)** | One place every dialect shares, so a harness proposal is an ordinary file diff; the review, not the file, is the authority | A folder per dialect; hashes kept in the harness file itself (an agent could edit both) |
| D140 | **A person's decision on a criterion is taken at a terminal or in the app's review, never from an agent's shell;** until the service signs records (H3), the CLI refuses without a terminal and asks for the criterion id | **Approved (Sean, 2026-10-23)** | `person` counts (D119), so it has to come from a person | A flag on `gate` (an agent could pass it); `attested` only (no person could ever pass a person criterion) |
| D141 | **The stop hook blocks only a failed ship-mode run.** A pass ends the run; a blocked verdict, explore mode, no active run, or a gate that can't run lets the agent stop, with a message for the person | **Approved (Sean, 2026-10-23)** | The retry cap and the escape hatch end in `blocked`, so a hook that blocked on those would trap the agent; a person decides those | Block on anything but a pass; never block (rules only) |
| D142 | **Until the agent bridge (Stage 5), Synapse shows the hook and MCP entries and never writes them; until the device key (D72), run records and approvals are unsigned** | **Approved (Sean, 2026-10-23)** | The installer's settings writes and signing each need groundwork that isn't here, and neither should be faked | Writing settings files now; signing with a key kept in a file an agent can read |
| D143 | **A workspace tool can decide a check the engine has no built-in for,** when its manifest lists the check id in `implements` and a person trusted it at its current hash (manifest and script). Its run named after the check id gets `{evidence}` and `{threshold}`; exit 0 passes, 1 fails, anything else is unknown; a file the run names in the evidence folder that isn't there is missing evidence. An untrusted or edited tool's checks go to a person | **Approved (Sean, 2026-10-23)** | The workspace's own engines (the visual prove engine) decide what the library can't, behind the same tamper wall as harness copies | Built-in checks only; running any tool that claims a check id |
| D144 | **Visual QA earns trust from outcomes on the owner's own work:** the visual prove engine decides `vqa.literal-diff` and `vqa.planted-defect` for a trial the owner runs and reviews with Claude; a false pass or a missed planted defect revokes it | **Provisionally approved (Sean, 2026-10-23)**; full approval after the joint review | Calibration shows the detectors work, not that they see what the owner sees | Approving on calibration alone; deciding every visual check by hand |
| D148 | **Visual QA reviews a project on the whole, informed by its bound context:** expected results inferred from code, references, northstars and plans; every implied state covered; findings at a resolution that supports them and classed as visual, implementation, technical or solution risk (`visual-qa.review`) | **Asked by Sean (2026-10-26)** | A literal cuespec passed visible regressions it didn't cue, and the owner shouldn't have to plan | One literal harness; a judge deciding the whole review |
| D154 | **`visual-qa.review` v2 checks coverage, not only shape:** each element and trigger by id, every state held to them, captures viewed and counted at their viewing scale, every expectation answered (`review.expectations`), and the captures opened by the workspace's `vqa.review-captures` | **Asked by Sean (2026-10-27)** | Round 2 passed every measured check with a known defect missed and an intermediate that was the end state | Per-kind coverage; a judge deciding coverage |
| D155 | **`visual-qa.review` v3 asks what the owner asks:** expectations by layer (fidelity, state, motion, IA and content, solution), references opened and cited, motion from frames, severity by stage | **Go from Sean (2026-10-28)** | Round 2 missed most of the owner's notes on structure, content and intent | A judge scoring intent; the owner writing expectations |
| I1 (D161) | **A merged change to a workspace tool that decides checks is trusted without asking, when its intent lock replays:** every file it runs committed as on the default branch, each locked case the same twice, every case passing, the same checks implemented. Anything else stays with a person, with the reason | **Approved by Sean 2026-10-29** | Sean: anything merged should be trusted; the lock is what makes a merge safe to trust | Every version trusted by hand (D143 as it was); trusting any merge with no replay |
| I2 (D162) | **A checker's intent is the cases its self-test plants, locked with their measures,** in `intent.lock.json` beside its manifest, with append-only amendments; a lost catch, a gone case, a changed expectation or measure, or a dropped check fails until an amendment says why | **Approved by Sean 2026-10-29** | Measures change before verdicts do, and an agent can weaken a detector and its verdict together | Locking verdicts only; the tool's own pass/fail |
| I3 (D163) | **A harness change that loosens the gate or changes what it means must be listed, with a reason, in a new `amendments` entry,** the version must move up, and earlier amendments must stay as written; tightenings need no amendment | **Approved by Sean 2026-10-29** | The original intent stays readable from the file itself, and the history replays | A free-text changelog; refusing every loosening |
| I4 (D164) | **The intent gate runs in CI on every pull request** (Synapse's harnesses, the workspace's locks) and on the owner's machine before a merged version is trusted; the review screen's "relaxes the gate" uses the same rules | **Approved by Sean 2026-10-29** | The person reviewing the merge sees the loosening before it's trusted | Checking only after the merge |
| D123 | **Where harnesses live:** the app's library in the repo (`harnesses/`), shipped by Create; a workspace's own harnesses are files of type `harness` in that workspace, seeded from the library, and every change is a reviewed proposal in its git. | **Approved (Sean, 2026-10-23)** | Harnesses grow per workspace (D116), and the library stays generic | One shared copy every workspace edits |

## What you'll be asked for

- **The compiler:** approved (D124–D129, 2026-10-22). Next asks: review the component-spec harness's criteria, and accept its plan for the vault. Then, for your own workspace, accept or change the design-system lead plan's research fill (a new `lead-research` hub, or one of the alternatives) and say whether a component-spec harness is next.

- **Your go** for what's next on this stage: H4 (judges) needs Stage 5's agent bridge, and H5 (Create and Import, the scorecard) rides with Stage 3's track. Run the visual QA trial (D144): trust the engine, run the prompts, and review the outputs with Claude in a session on the Personal MBP.
- **Review of the three starters' criteria:** they're Sean's taste written down, and H2 builds checks against them.
- **Labels, later and only through normal review** (D117): when a judge's verdict shows beside your review, confirming or overriding it is the label.
