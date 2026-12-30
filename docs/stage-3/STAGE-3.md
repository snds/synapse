# Stage 3: Import, create, measure

**Goal:** bring workspaces in and create new ones, with proof. The goal comes from the [roadmap](../plan/07-roadmap.md#stage-3-import-create-measure); the pipelines are in [Create and import](../plan/04-generator-and-importer.md), the gates in [Measurement](../plan/05-measurement.md). Size: 8–12 focused weeks in the roadmap; this plan sizes it at about 13, because Import into this workspace (D99) joined it.

**Status:** started 2026-10-18, on Sean's go ("Continue with stage 3"). **Item 2 done (2026-10-18):** `sy-plan` and `sy plan from|check|diff|write`, with `plan.schema.json`. On T1b the identity round trip is exact: 2,168 entries (2,158 files, 10 links, none excluded) written byte for byte. **Item 3 done (2026-10-18):** `sy import snapshot` (a git source at a commit, a folder copied, links never followed, read-only, with a manifest) and `sy import inventory` (seven dialects, detected by name with the evidence shown, each with its layout map). T1b: 100% accounted for, 100% mapped. T4's six formats are in `corpus/t4/`, each detected, fully accounted for and round-tripping. **Item 4 done (2026-10-18):** `sy import baseline`, `sy import compare` and `sy import prepass`. On T1c the baseline is the Python oracle exactly (5,488 requests, the same answers both runs), and the pre-pass puts 655 files in 9 packets with every skill reachable. **Item 5 built (2026-10-18), not yet run on T1c:** `sy import scan` and `sy import assemble`, with [protocol v2](scan-protocol-v2.md). Each pass is Claude Code with read tools only; ledgers, assembly, retractions, synthesis and the deny-list gate are in the engine. A real run waits for Sean's go: T1c is 9 passes over 655 files, about 5.8 million tokens. **Item 7's command built (2026-10-18):** `sy score`, gates 1–8 and 13; a copy import of T1c passes all but gate 3, which the source's own 52 over-long skill descriptions fail; T4 is scored in CI. **Item 6 built (2026-10-18):** the Import screen and the service's import jobs: snapshot, pre-pass, a scan only with the cost confirmed, review, and a write that's scored. Health → Create and import lists every write's scorecard with the change from the one before, so item 7 is built. **Item 8 built (2026-10-18):** T2's ten workspaces made by `wsx`, checked in CI with T3's defects planted in each; the engine now reads `wsx`'s numbered layout fully and routes a `wsx` workspace exactly as it routes itself. **Item 13 built (2026-10-18):** fix-back: your workspace gets a branch for your review, made beside your checkout and never pushed; an employer's, or one whose owner isn't known, gets nothing. **Item 11 built (2026-10-18):** Import into this workspace: a snapshot, a merge planned item by item (placement by type, clashes keeping yours by default, list unions, near-duplicates in the inbox, links rewritten, the deny list), then one proposal applied whole, with undo. **Item 12 built (2026-10-18):** the Surface installer's writes: a marked pointer block in each app's rules file and, when you pick them, thin pointer skills, each recorded, with an uninstall that restores every file byte for byte. **Item 9's engine built (2026-10-18):** `sy create` makes a workspace from a profile with Create's generic templates and skills at each domain's level; all ten T2 profiles pass the Create gate with no issue at any severity, migrated from the first write; the Create screen walks the profile in six steps, then shows the plan and the gate before writing. **Item 10's skill writer built (2026-10-18):** `sy create write-skills` has an agent with no tools write each outline at the person's level, checked before use, as one proposal with undo; the conversation that fills the profile waits for the agent bridge. **Item 14's table written (2026-10-18):** `sy create` meets 9 of `wsx`'s 11 promises, each with a test ([wsx-parity.md](wsx-parity.md)); the two left (skills that cite references, an MCP server) keep `wsx` the reference and project 18 unarchived. **Item 16 run (2026-10-18):** the [Stage 3 scorecard](SCORECARD.md) on T1c: 6 of 12 exit tests pass, 2 fail (C3 on the source's own errors, C12 on the two open promises), 4 wait for agent runs or the live test signal. Stage 2's remaining steps (signing, the Windows PC, Sean's walk-throughs) run alongside; nothing here waits on them. The decisions below (D101–D105) were approved by Sean on 2026-11-02, as recommended.

**TL;DR:**

- **One shared middle:** the *workspace plan*, a JSON list of every node, edge and file, shown as a diff and written by the same writer into a new folder (item 2).
- **Import:** a pinned, read-only snapshot, then inventory, the baseline of today's routing, a pre-pass, a deep scan by agents with read-only tools, assembly, the sanitize gate, synthesis into a domain map, your review, then write, verify and score (items 3–6).
- **Create:** a profile from forms or an agent interview, a resolver that picks or adapts skills, the defaults the first scan taught, then the same plan, writer and gate (items 9–10).
- **Proof:** `sy score` for every run, a corpus in CI (T2 generated, T3 seeded breakage, T4 other formats), and your own workspace (T1) locally (items 7–8).
- **Plus:** importing *into* this workspace (D99), the Surface installer's writes, fix-back to the original, and `wsx` parity, after which project 18 is archived here.
- **Done when:** your workspace round-trips within every starting gate, each T2 profile produces a workspace that passes every check and task equivalence, and `wsx` parity lets project 18 be archived.

## What earlier stages already give

| Piece | Where | Used by |
|---|---|---|
| The model v1 and its schemas, `finding.schema.json` among them | `schemas/v1/`, [model-v1](../model/model-v1.md) | 2, 5, 9 |
| The index: every file typed, frontmatter, links, typed edges, permanent IDs | `sy-index` | 3, 4, 7 |
| The checks, and the tool runner for a workspace's own tools | `sy-check` | 4, 6, 7 |
| The router, identical to `skill-loadset.py` on 5,488 requests (E2) | `sy-route` | 4, 7 |
| The writer: compare-and-swap, atomic writes, proposals, undo | `sy-write` | 2, 6, 11, 13 |
| The facts engine: homes, slots, views, drift | `sy-check/facts` | 2, 9 |
| The scan protocol, its pre-pass and assembler, run once on your workspace | [scan-protocol-v1](../stage-0/scan-protocol-v1.md), `scripts/scan-*.py` | 4, 5 |
| The routing oracle and T1/T1b snapshots, local | `~/Projects/synapse-sandbox/` | 4, 7 |
| T3 seeded breakage with its answer key | `corpus/t3/` | 7, 8 |
| Surface detection and the catalog | `sy-surface`, `catalog/surfaces.json` | 12 |
| The app: Health, the Library, proposals, the workspace control (D99) | `app/` | 6, 7, 9, 11 |
| `wsx`: interview, profile, resolver, scaffold, adapters, its `VALIDATION.md` contracts | vault project 18 | 8, 9, 14 |

## Exit tests

The stage is done when these pass on Sean's Mac and on Windows. Numbers in brackets are the [measurement](../plan/05-measurement.md) metrics.

| # | Test | Measure | Target |
|---|---|---|---|
| C1 | **Coverage** [1] | Files of T1b mapped, or excluded with a written reason | 100% accounted for; at least 99% mapped |
| C2 | **Edge fidelity** [2] | Recall of edges, T1b against its import | At least 99% for hard edges, 97% for soft |
| C3 | **Structural validity** [3] | Errors from every check on each output (T1b's import, every T2 workspace) | 0 |
| C4 | **Routing and close-out** [4, 5] | The oracle's requests on the import: identical load sets, and lens sets | At least 95% exact each; no foundation later than the source put it, 100% |
| C5 | **Token cost** [6] | Session floor, median and p95 load set, worst case, against T1b | No regression above 5% |
| C6 | **Determinism and idempotence** [7, 8] | The same input twice; the output imported again | 100% identical; 0 new proposals |
| C7 | **Scanner recall and precision** [9] | Findings on T3 against its answer key | Recall at least 90%, precision at least 80% |
| C8 | **Scan stability** [10] | Findings shared by two scans of the same snapshot | At least 90% |
| C9 | **The Create gate** | A deep scan of each generated T2 workspace | No high or critical findings |
| C10 | **Task equivalence** [12] | Real tasks run by an agent against source and output, graded by a rubric with Sean's spot checks | Equal or better on at least 90%. Run once for the release. |
| C11 | **Surface reach and install safety** [18, 19] | Each file-based app loads the rules; each app's config before install and after uninstall | 100% reach; identical after uninstall, 0 of your lines changed |
| C12 | **`wsx` parity** | Each `wsx` `VALIDATION.md` contract, run through `sy create` | Every contract met, so project 18 can be archived with provenance |

Also tracked, without a gate yet: agent dependence [11], review load [13], scan cost [20].

## Work items

| # | Item | Where | Depends on | Size (days) |
|---|---|---|---|---|
| 1 | **Stage start:** this plan, the decisions, the [security review](security-review.md) | docs | — | 2 |
| 2 | **The workspace plan:** schema, build, diff, write into a new folder | `sy-plan` (new), `sy-write` | — | 5 |
| 3 | **Import A–B:** snapshot and inventory, for any dialect | `sy-plan`, `sy-index` | 2 | 4 |
| 4 | **Import C–D:** the baseline and a general pre-pass | `sy-route`, `sy-check` | 3 | 4 |
| 5 | **The deep scan as an agent job:** packets, read-only agent passes, ledgers, assembly, the sanitize gate, synthesis | `sy-service`, `sy-check` | 4, D102 | 7 |
| 6 | **Review and write:** the Import screen, the plan written and verified | `app/`, `sy-plan` | 2, 5 | 6 |
| 7 | **The scorecard:** `sy score`, and Health → Create and import | `sy`, `app/` | 2 | 5 |
| 8 | **The corpus in CI:** T2 profiles, T4 formats, T3 on T2 | `corpus/`, CI | 7, D104 | 4 |
| 9 | **Create:** the profile, the forms, the resolver, learned defaults, the Create gate | `sy-plan`, `app/` | 2, 7, D101, D105 | 8 |
| 10 | **The agent interview** for Create | `sy-service`, `app/` | 9, D102 | 3 |
| 11 | **Import into this workspace** (D99): the merge and its clash rules | `sy-plan`, `app/` | 6 | 4 |
| 12 | **The Surface installer's writes:** review, placement, records, uninstall | `sy-surface`, `app/` | 2 | 5 |
| 13 | **Fix-back** to the original, through its own process | `sy-plan`, `app/` | 6 | 2 |
| 14 | **`wsx` parity,** then project 18 archived here | all | 8, 9 | 2 |
| 15 | **Windows parity** | all | 2–14 | 2 |
| 16 | **Stage 3 scorecard** | `scripts/` | 7 | 2 |
| | **Total** | | | **65 days, about 13 weeks** |

```mermaid
flowchart LR
  I1["1 Stage start"] --> I2["2 Workspace plan"]
  I2 --> I3["3 Import A–B"] --> I4["4 Import C–D"] --> I5["5 Deep scan"]
  I5 --> I6["6 Review and write"]
  I2 --> I7["7 Scorecard"] --> I8["8 Corpus in CI"]
  I2 --> I9["9 Create"] --> I10["10 Agent interview"]
  I6 --> I11["11 Import into this workspace"]
  I6 --> I13["13 Fix-back"]
  I2 --> I12["12 Surface installer"]
  I8 --> I14["14 wsx parity"]
  I9 --> I14
  I14 --> I15["15 Windows parity"] --> I16["16 Scorecard"]
```

_Arrows mean "needs". Items 7 and 12 need only the plan, so they can run beside Import._

### 1. Stage start

- This plan, with its exit tests and work items.
- **The decisions** below, each proceeding on its recommendation.
- **The [security review](security-review.md):** what importing untrusted workspaces, running agents over them and writing new ones adds.

### 2. The workspace plan (`sy-plan`)

- **A JSON document** (`plan.schema.json`): the workspace's nodes, edges, files and adapters, each with its source (your answers, an imported file, or a finding). Files carry their text, or the path and hash they're copied from.
- **Built, diffed, written.** `sy plan diff` shows it against a folder (as a list and as file diffs); `sy plan write` writes it into a **new, empty folder** through the writer, never over anything. The same plan always writes the same bytes.
- **Checked after writing:** every check runs on the result, and the plan records what each file was for.

### 3. Import A–B: snapshot and inventory

- **A. Snapshot:** a git workspace is exported at a pinned commit (tracked files only, no `.git`, no hooks), read-only, with a manifest; a folder without git is copied the same way. Symlinks are recorded, never followed; the size caps of the index apply.
- **B. Inventory:** the dialect is detected (this workspace's, a plain Obsidian vault, an `AGENTS.md` repo, Cursor rules, a Claude Code skills folder, a flat `wsx` workspace), its layout map applied, every file typed or excluded with a reason. Coverage (metric 1) comes from here.

### 4. Import C–D: baseline and pre-pass

- **C. Baseline:** the source's own routers run on a fixed request set (every trigger, plus the committed edge cases), twice, to prove the answers stable. In the engine, `sy route --batch` replaces `build-routing-oracle.py` for any workspace whose routing the engine understands; a workspace with its own router runs it through the tool runner only when it's yours (D80).
- **D. Pre-pass:** the link graph, the rule checks, reachability from the baseline, and **packets computed from the graph** (by domain and hub, 45–100 files each), not the hand-made map scan v1 used.
- **Built (2026-10-18):**
  - **`sy import baseline <folder> [--edge <jsonl>] [--out <file>]`** asks the engine's router (`sy-route`, field for field the Python routers, E2) the oracle's request set in the oracle's order: every skill trigger, curated route, knowledge hint and index trigger, bare and inside the carrier sentence, then the workspace's own cases and the edge cases. It runs twice, with the router loaded fresh each time, and hashes the five routing inputs. On T1c it equals `build-routing-oracle.py` row for row (the ignored test `the_baseline_is_the_oracle`). A workspace whose routing the engine doesn't read gets an empty baseline; running a workspace's own router through the tool runner (D80) waits for one that needs it.
  - **`sy import compare <baseline> <folder>`** asks an output the same requests: exact load sets, exact lens sets, and foundations no later than the source put them. The last is measured against the source, because the source itself can load a foundation late (below).
  - **`sy import prepass <folder> [--dialect <d>]`** gives the files to read deeply, the packets, reachability and the rule checks by severity.
    - **Read deeply:** skills, frameworks and other doctrine, knowledge, project batons and READMEs, references and memory. A workspace with none of these (a plain vault) has its notes read instead. Everything else is counted only.
    - **Packets:** skills group by domain and hub, knowledge by domain, notes by top folder. A group of 45 or more splits evenly into parts of at most 100; smaller groups share packets up to 100; a last share under 45 joins the smallest packet with room.
    - **Reachability:** a skill is reached when a baseline request loads it or names it as a lens, when it sits in a reached skill's folder (a hub that wraps vendored skills), or when a reached skill names it. Without a router, the tool picks: by description, by `alwaysApply` or `globs`, or as a command run by name.
  - **T1c:** 655 files to read deeply in 9 packets (30 to 100 files), 1,539 counted only. Skills: 168 routed, 40 bundled under one hub, 140 named by a reached skill, none unreachable. T4: each format's pre-pass puts every deep file in exactly one packet, and none of their skills is unreachable.
  - **A finding about the source:** 174 of T1c's 5,488 answers load a foundation after another skill. The routers put foundations first within each skill's chain, then merge the chains in registry order, so one matched skill's chain can come before another's foundation. `AGENTS.md` says "foundations first" for the merged set. Whether to sort across chains is Sean's call; it would change those 174 answers, so the oracle would be rebuilt with it.

### 5. The deep scan as an agent job

- **One agent pass per packet,** in parallel, each reading every file of its packet and following links out of it when judging. The agent has **read-only tools and no network beyond its model** (D102), works on the snapshot, and reports only through `finding.schema.json`, with quoted evidence and a coverage ledger.
- **Assemble:** ledgers cover their packets; findings validated, synonyms mapped, duplicates merged; rule findings the agents disproved are recorded as retractions (they fix the rules).
- **The sanitize gate:** raw findings stay on the machine; anything shown outside the app is checked against the deny list.
- **Synthesize:** issues that cross domains, and the domain and area map with the decisions a person must make.
- **Before each run,** the app shows its expected cost (today about 8.4 million agent tokens per 1,000 files) and runs only when you confirm. A run stops at its budget.

- **Built (2026-10-18):**
  - **`sy import scan <snapshot> --out <new folder>`** runs the pre-pass, prints the passes, files and expected tokens, and stops. Only `--yes` starts it. Each pass stops at `--budget-usd` (10 by default) or `--timeout-min` (30); the scan stops starting passes at `--total-usd`; `--parallel` passes run at once (4).
  - **The agent:** `claude -p` with `--tools Read,Grep,Glob` (no other tool exists for it), `--restricted` (no settings files, so no hooks; file tools confined to its folders), `--strict-mcp-config` with no servers, `--permission-mode dontAsk`, `--no-session-persistence`, and the answer's JSON Schema enforced by the CLI. **Refinement of D102:** its working folder is an empty one of its own, and the snapshot is added with `--add-dir`, so the snapshot's own `CLAUDE.md` is never loaded as instructions. Tool uses the CLI refused are recorded per pass.
  - **The scan's folder** must be new or empty, outside the snapshot and outside any git work tree, so raw findings can't be committed by accident. It holds the packets, each pass's result, the merged findings, the ledger, coverage, the synthesis and the summary.
  - **Assembly** is scan v1's, in Rust: ledgers checked against packets, findings normalized and validated against `finding.schema.json`, duplicates merged (the more severe keeps its place, evidence pooled), retractions recorded with the pass that made them. A stopped pass's unlisted files go in the ledger as `skipped`, saying why.
  - **Synthesis** is the domain and area map from the skill packets, the agent findings that span packets, and the findings a person must decide. An agent synthesis pass over the whole can follow if the map needs judgment.
  - **The gate:** the summary (counts, the area map, critical and high findings, no quotes) is written only when it passes the deny list, `deny-terms.txt` in the app's data folder (or `--deny`). With no list, nothing is written.
  - **Tests:** the command line holds no other tool and none of the snapshot's settings; a stand-in `claude` gets the prompt on standard input in its own folder; budget, time and API-error stops are reported, never taken as complete; the gate blocks a planted term. `corpus/scan/u1-injection/` and an opt-in live test (`SY_LIVE_AGENT=1`) cover U1 with the real agent. The service will run the passes behind the Import screen (item 6), where you confirm the cost.

### 6. Review and write

- **The Import screen:** the domain map's decisions, then each finding as a proposal (accept, edit, reject), the plan as a list, a graph and file diffs.
- **Write and verify:** the approved plan is written into a new folder, every check runs on it, and `sy score` compares it with the source and the baseline.

- **Built (2026-10-18):**
  - **The service runs imports** (`imports.rs`), each in `imports/<id>/` in the app's data folder (never a workspace, never in git): `import_prepare` takes the snapshot, inventory, baseline and pre-pass in the background; `import_scan` starts only when the app sends back the expected tokens it showed, one scan at a time, and finds Claude Code on the `PATH` or in its installer's places; `import_findings`, `import_review` (accept, edit with your fix, reject, or clear) and `import_write`. An `import` event carries every change. Six methods joined the window's allow-list.
  - **The write** copies the snapshot into a new or empty folder you pick, never inside the source, the snapshot or the app's imports (links resolved first: on the Mac `/var` is `/private/var`, which a first version let through, caught by its test), applies the mechanical fixes of the rule findings you didn't reject, and scores the result against the snapshot and its baseline.
  - **The Import screen** (`/import`): the five steps as a row, then a section each: the snapshot and inventory, the pre-pass, the scan (its cost, the per-pass and total caps, then each pass as it ends), the review (the domain map, then every finding with a filter by decision; a finding opens in the side sheet with its evidence, the fix, and Accept, Edit or Reject), and the write with its scorecard. Sample data walks it end to end in a browser; the accessibility run covers three of its states.
  - **Still to come here:** the plan as a list, graph and file diffs before writing (the write is a copy plus accepted mechanical fixes today), and agent findings' fixes, which need an agent to apply.

### 7. The scorecard

- **`sy score <source> <output>`:** metrics 1–8 and 13, saved as JSON and a readable page; every failed gate links to the files, edges or requests that differed.
- **`sy score --corpus T2,T3,T4`** for CI, and `--corpus T1` for your snapshot, locally.
- **Health → Create and import:** each run's scorecard, with trends.

- **Built (2026-10-18):**
  - **`sy score <source> <output>`** with `--plan`, `--baseline`, `--scan` and `--out` (JSON and a page per scorecard). Gates: 1 coverage (by the plan, the same path, or the same bytes, so moved files count), 2 edge fidelity (hard and soft recall, precision), 3 structural validity (critical and high issues, saying which the source already had), 4 routing (exact load sets; no foundation later than the source put it), 5 close-out, 6 token cost (the session floor `AGENTS.md` and `CLAUDE.md`, and the median, 95th-percentile and largest load set, at a quarter of the bytes), 7 determinism (the source planned twice), 8 idempotence (the output planned again, and mechanical fixes beyond the source's own), 13 review load (a scan's proposals per 100 files). Each failed gate lists up to 20 of what differed.
  - **T1c, copied:** every gate but 3 passes: 2,204 of 2,204 files, 5,573 of 5,573 edges, 5,488 of 5,488 load and lens sets, no token change, deterministic, idempotent. Gate 3 fails on the 52 skill descriptions over the Agent Skills spec's 1,024 characters, all in the source: clearing them is Import's work (or a fix-back).
  - **`sy score --corpus T4`** runs in CI: a copy import of each format, every gate passing. T2 and T3 join with item 8.
  - **Health → Create and import:** each write's scorecard (kept as `score-<time>.json` beside its import), newest first: which gates fail, and how many fewer or more than the same source's write before it. A row opens its import. The service's `import_scores` answers it.

### 8. The corpus in CI

- **T2:** about ten generated profiles (D104), each with its expected results.
- **T4:** small fixtures of each other format.
- **T3 on T2:** the seeded-breakage script run on T2 copies, so CI checks scanner recall without your workspace.
- Every gate on T2–T4 blocks a release (measurement's rules); T1 failures block until you've reviewed them.

- **Built (2026-10-18):**
  - **T2:** `corpus/t2/profiles.json` holds D104's ten fictional people (`wsx`'s Priya Nair, a work-only engineer, a hobbyist, a design-system designer, a researcher with many notes, a writer with no code, three personas, a team lead with shared projects, a minimal one-skill user, a Windows-only user). `scripts/build-t2.py` makes each with `wsx` (init, profile, skills at each domain's level, projects, the person's notes, emit, wire), as git keeps it: what the workspace's own `.gitignore` keeps local, like the walled `personal.md`, is left out. `<id>.expected.json` lists the skills, projects, notes and routes asked for, and `wsx`'s known issues.
  - **`scripts/t2-check.py`** (CI): each workspace detected as `wsx` and 100% accounted for; every skill and project there; each skill's first trigger loads it; **routing parity**: every trigger, bare and in the carrier sentence, gives the same ordered skills from the engine as from the workspace's own `09-tools/skill-loadset.py` (399 requests across the ten, all identical); `sy check` finds nothing beyond the known issues; and a copy import of each passes every gate but 3, which fails only on errors the workspace already has.
  - **`scripts/t3-on-t2.py`** (CI): seven of T3's self-contained planted defects copied into each T2 workspace; recall and precision 100% in all ten.
  - **Two engine gaps found and fixed.** `wsx`'s numbered layout is not Sean's: a fresh `wsx init` was 54.8% accounted for. The new `wsx` dialect is Sean's layout with `wsx`'s files first (`.wsx/`, `wsx.py`, `COMMANDS.md`, `HOME.md`, `adapters/`), composed in code so the two can't drift; `.wsx/` with `03-skills/` now detects as `wsx`. And `wsx` routes differently (a plain substring match on each skill's own frontmatter triggers, hubs first, at most eight, no load chains or lenses), so the router reads a list-shaped registry as `wsx`'s and answers by `wsx`'s rules (`sy-route/src/wsx.rs`, with `wsx`'s YAML subset ported). `sy check` and `sy index` take `--dialect`.
  - **Found in `wsx`'s output (fix-backs for item 13):** the conventions template shows example wikilinks in an indented code block, which the workspace validator's rules read as five dangling links (gate 3 fails on every T2 workspace for this alone); and `skills.registry.json` carries a clock time, so a rebuild isn't byte-identical.
  - **Scoring a fixture in place differed from Import:** inside the repo the index honors a fixture's `.gitignore`, outside git it doesn't, so a copy looked like it gained a file. `sy score --corpus` now snapshots each fixture first, as Import does. The same rule means a non-git source's git-ignored files (a `wsx` workspace's walled `personal.md`) are in its snapshot and its scan (see the security review, U5).

### 9. Create

- **The profile** (from `wsx`'s `profile.yaml`): devices and apps, personas and walls, domains and expertise, integrations, preferences, lifecycle.
- **The forms** (steps 1–6) in the app, and **the resolver** (step 7): for each domain, pick a skill from the template library, adapt one, or mark one to write.
- **Learned defaults** from the first scan: triggers on every spoke, no cross-domain hard prerequisites, lenses scoped to their domains, project skills tagged, no grants in batons, sealed facts from the first write, one source per rule, skills within the Agent Skills spec.
- **The patterns** every generated workspace gets (the session card, batons, Layer 0 routing, close-out, the QA gate, walls, the harness with token budgets, plain language), never anyone's personal or employer content.
- **The Create gate:** the generated workspace passes the deep scan with no high or critical findings (C9).

- **Built (2026-10-18), the engine:**
  - **`sy create <spec> --out <new folder> [--only <id>]`**: a spec is a person and what they asked for (name, handle, profile fields in `wsx`'s dotted form, skills each at its domain's level, projects, notes): the shape of `corpus/t2/profiles.json`, so `wsx` and `sy create` run on the same inputs. The workspace is built as a plan and written by the writer into a new folder, then the Create gate runs every check on it.
  - **The templates** (`templates/create/`, D105): the contract (`AGENTS.md`, portable: any agent follows it by reading, `sy` is optional help), a pointer for Claude, Gemini, Cursor, Copilot and Windsurf, the skill rule, conventions (example links fenced, the fix wsx's template needs), preferences, the hot facts, the profile (`wsx`'s YAML subset), memory and decision homes, the session log, a baton per project, the knowledge index with triggers, and four pattern skills (session start, session end, close-out, plan-ahead). `scripts/template-check.py` (CI, U9) fails on an email address, an outside web address, a home-folder path, a phone number or the codename in any template, and its self-test plants one of each.
  - **Skills** are skeletons at the person's level in that domain (`wsx`'s altitudes: a hobbyist's teaches, an expert's captures judgment, a staff expert's adds setting the bar), in the Agent Skills spec's shape: name and description on top, everything else under `metadata` as text (D51). A description that doesn't say when to use the skill gets it from its triggers.
  - **From the first write:** permanent IDs on every note, made from the profile and the path so the same input gives the same bytes; `workspace.json` declaring model v1 and its layout, so the workspace is checked as migrated (D88); a registry in this workspace's shape, so the engine routes it hub first.
  - **Create on T2** (`scripts/t2-check.py`, CI): every profile's workspace has no issue at any severity, every skill, project and note `wsx`'s has, and loads each expected route's skill; T2's `wsx` workspaces fail gate 3 on `wsx`'s own template, which these don't repeat.
  - **The Create screen** (`/create`, "Create a workspace" in the workspace control): you; apps and devices; work and personal (whose it is, walled or shared, the role, interests; accounts per persona wait for Stage 4); skills (each domain a hub at your level, with jobs within it as spokes, what it does and the phrases that load it); projects; how you like to work; then review and write: every file with what it's for and the Create gate's verdict on a trial copy (`create_plan`), then the write into a new folder (`create_write`). Each step names what it still needs before Next.
  - **Still to come in item 9:** a library of finished generic skills to pick from (the resolver's "pull" and "adapt"), beyond the four patterns; today every domain skill starts as an outline at your level, which item 10's agent writes.

### 10. The agent interview

- With an agent connected, steps 1–6 can be a conversation that fills the same profile, and step 7 can write a skill at your level for a domain the library lacks. The interview's output is the profile, reviewed like any other.

- **Built (2026-10-18), the skill writer** (`sy-plan` `author.rs`, `sy create write-skills <workspace>`):
  - **The agent** is Claude Code (D102) with **no tools at all** (`--tools ""`, restricted mode, no MCP servers, no saved session): it sees only the prompt (the rules, the person's `profile.yaml`, the outline) and answers with the skill's body in a JSON Schema the CLI enforces. It never reads or writes a file. The flags were checked against the real CLI at no cost.
  - **Every answer is checked before use:** the frontmatter stays exactly the person's (name, description, triggers, level); every writing prompt and the "To be written" mark are gone; the body opens with the skill's heading, keeps its Related links and runs 150 to 2,000 words. A failing answer is refused with why, and the outline stays.
  - **The cost first:** the number of outlines and about 12,000 tokens each; nothing runs without `--yes`. Each skill stops at `--budget-usd` (1 by default); the run stops starting skills at `--total-usd`.
  - **One proposal:** the written skills are saved and applied together, so `sy undo` puts every outline back. Tested with a stand-in agent end to end: written, the workspace still checks clean, undone byte for byte.
  - **Still to come:** the interview (steps 1–6 as a conversation filling the same profile), which needs an agent that talks back: the bridge (Stage 5). The Create screen will offer the writer once it can run agent jobs in the service, as Import's scan does.

### 11. Import into this workspace (D99)

- The importer's stages, then a **mechanical merge**: identical files skipped; same name, different content: keep both with a suffix, replace, or keep yours (yours by default); frontmatter lists unioned; links rewritten; walls and the sanitize gate enforced; batons split by D98. One proposal, applied whole, with undo.
- Without an agent, near-duplicates wait in an inbox with the mechanical default.

- **Built (2026-10-18):**
  - **The plan** (`sy-plan` `merge.rs`): each typed file of the source's snapshot placed by its type and where it sits: a skill's whole folder to the skills folder (by its name), knowledge under the knowledge folder by its path, a project's folder under the projects folder, memory, frameworks and shared references to theirs, and loose notes and docs into one project named for the source. Flat and numbered layouts map both ways. What describes the source stays with it (its README, contract, context, indexes, adapters, settings, tools, code, data, Claude Code commands and agents), each with why.
  - **Clashes:** identical bytes skipped; a different file keeps yours, taking the other's new values for its frontmatter lists (triggers, aliases, tags, related, `governed_by`, prerequisites) when there are any; you can pick replace, or keep both (`<name>.from-<source>.<ext>`; not a skill, whose name must match its folder). Your choices are checked against each item's own.
  - **The inbox:** a skill under another name with the same description, or a note with the same title elsewhere, is brought in beside yours and marked, for an agent or you to judge (D99's mechanical default).
  - **Links:** relative markdown links to files that move are rewritten to their new places, anchors kept; wikilinks, outside links and code are left alone. **The deny list** holds back any file naming a denied term. **Batons** over the limit are split losslessly by the service's own fix once the merge settles (D98, D100).
  - **The service:** `merge_plan` (snapshot and plan, refused for this workspace or a folder inside it) and `merge_apply`: the writes as one saved proposal, applied the way any proposal is, so `undo` puts every byte back and removes what it added. **The screen** (`/merge`, "Import into this workspace" in the workspace control): the near-duplicates and clashes first, each with its choices, then what's new, held, already here and staying behind, and "Bring it in", whose toast offers Undo.
  - **Tests:** placement, clashes, unions, the inbox, held files and link rewriting on a flat source going into a numbered workspace; an end-to-end merge through the service, applied and undone, with the source only read.

### 12. The Surface installer's writes

- **One review,** then placement in each app's location, an **install record** per app (`install-record.schema.json`), tests that each app loads the rules (metric 18), and an uninstall that leaves each app's config as it was (metric 19).

- **Built (2026-10-18):**
  - **What it writes** (`sy-surface` `install.rs`): for each app's user-level rules file the catalog says may be written (`~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, `~/.gemini/GEMINI.md`, Windsurf's, OpenCode's, Goose's, Amp's), one **marked block** at the end that points to the workspace's `AGENTS.md`, not a copy of it; and, only for skills you pick, a thin **generated `SKILL.md`** in the app's skills folder pointing to the workspace's own (name and description only, strictly valid, D52).
  - **What it never writes:** admin-managed files and anything the catalog marks `never`; your own lines (the block goes after them and is the only thing changed); a skill of yours with the same name; settings, hooks and MCP entries (they come with the agent bridge); places only in an app's own screens, which the review lists with their steps. Since 2026-10-19 (D108), also a skill whose name an external of the workspace provides (`externals.json`): the workspace links that skill itself. Health raises nothing about an external's wiring (`.mcp.json`, the skill links), even where the code isn't installed and the links dangle (`dialect::tests::an_externals_wiring_raises_no_issue`).
  - **One review:** the plan shows each file, whether it's new, and the exact text; the install writes only if the plan is still exactly what you reviewed, and refuses if any file changed since.
  - **Records** (`install-record.schema.json`) in the app's data folder, `installs/<app>.json`, with a backup of each file that was there. **Uninstall** restores the backup byte for byte when the file is otherwise as the installer left it; when you've edited your own lines since, it removes only its block; a generated file goes only while it's still exactly what was written, else it's yours; a file the installer made goes. **Reach** (metric 18, its file half): each record still in place, changed or missing.
  - **The service:** `surface_plan`, `surface_install`, `surface_uninstall`, `surface_records`. **The screen:** Settings → Agent apps → an app → Connect this workspace: review, Connect, and once connected, each place with its state and Disconnect.
  - **Tests (U6, metric 19):** install then uninstall leaves `CLAUDE.md` byte for byte as it was and removes the skill folder it made; your later edits stay and a changed generated file stays yours; a stale review is refused; a file the installer made goes; through the service, only the reviewed writes are made.
  - **Still to come:** skills picked on the Library's skill page, project-level placement per workspace, and the live test signal (an app asked to repeat a token from the block), which starts the app.

### 13. Fix-back

- Chosen findings go to the original **through its own process**: for your workspace, a branch for your review; for an employer workspace, never from here.
- **Built (2026-10-18):**
  - **Whose workspace it is** comes from your word first, then the workspace's own declaration (`wsx`'s `06-context/profile.yaml`: `context: work` or `personal-solo`). An unresolved one is treated as an employer's: refused, with the question asked back.
  - **Yours** gets `sy/fix-back-<import>` at the commit the snapshot was taken from: a temporary git worktree there, the mechanical fixes of the rule findings you accepted (the same ones the write applies), one commit, then the worktree goes and the branch stays. Your checkout, its branch and its uncommitted work are never touched; your hooks run as they would for you; nothing is pushed. Accepted agent findings, which need a person or an agent to make, are listed in the commit message.
  - **Refused:** an employer's workspace, an unresolved one, a source that wasn't git when imported (copy the fixes by hand), an existing branch of the same name, and nothing to fix; each leaves no branch and no worktree.
  - **The service:** `import_fixback`; **the Import screen:** "Send fixes back…" under the review, asking whose workspace the original is, then the branch and the command to review it.
  - **Tests (U7):** a branch with one commit on the snapshot's, the checkout and its work in progress untouched; an employer's and an unresolved workspace refused; a failed fix leaves nothing behind; through the service, end to end on a git source.

### 14. `wsx` parity

- Each `wsx` contract runs through `sy create`. When all pass, project 18 is archived into this repo with provenance, and `wsx` stops being the reference.

- **Built (2026-10-18):** [the parity table](wsx-parity.md), and what closing it took: `sy create` makes a git repository with its first commit (`--no-git` to skip), writes `.agents/context-pack.md` for chats that can't read files, and `sy check` reports skills still in outline (`skills.outline`). Not yet: a library of finished skills to pull and adapt, with their sources (item 9's remainder), and the MCP server (Stage 5). Project 18 is archived only when every row is met, on Sean's word. **Both since met; archived 2026-12-30** ([D293](../plan/decisions.md#d293)).

### 15. Windows parity, 16. Stage 3 scorecard

- Every exit test on the Windows PC; `scripts/scorecard.py --stage 3`.

- **Item 16 built (2026-10-18), on this Mac:** `scripts/scorecard.py --stage 3` runs C1–C12 and publishes [SCORECARD.md](SCORECARD.md), counts only. On T1c: 6 of 12 pass (C1, C2, C4–C7). C3 fails on the source's own 52 over-long skill descriptions, which a copy keeps and Import's fixes are meant to clear. C12 fails on the two open `wsx` promises. Four wait for something outside the code: C8 and C10 need agent runs on Sean's go, C9's deep scan too (its rule checks pass on all ten T2 workspaces), and C11's reach needs the live test signal (install safety passes). Item 15 runs the same command on the Windows PC.

## Decisions (proposed 2026-10-18)

Approved by Sean 2026-11-02 ("D101–D105 confirmed"), as recommended below; the rows in the [decision log](../plan/decisions.md#d101) say so.

| # | Decision | Recommendation | Why |
|---|---|---|---|
| D101 | **The generator's engine** (the big picture's open decision 3) | Create is rebuilt in the Rust core. `wsx` is its spec and its test oracle until parity (C12). | One engine for Create and Import; the same writer, checks and scorecard; no Python on Windows. |
| D102 | **The deep scan's agent** | Claude Code run headless (`claude -p`), one process per packet, with only read tools (Read, Grep, Glob), no network beyond the model, in the snapshot's folder; the service runs the passes. | It uses your existing sign-in, so no API key is stored; its tool limits are enforced by the program, not by the prompt. The alternative is the Agent SDK with an API key. |
| D103 | **Where output is written** | Always a new, empty folder you pick; an import of your own workspace goes beside its snapshot in the sandbox. Never into the source, never over a non-empty folder. | Import must never touch the original, and a plan's write is all or nothing. |
| D104 | **The T2 profiles** (your part of Stage 3) | Ten: `wsx`'s "Priya Nair", a work-only engineer, a personal-only hobbyist, a designer with a design system, a researcher with heavy knowledge, a writer with no code, a mixed user with three personas, a team lead with shared projects, a minimal one-domain user, and a Windows-only user. | Breadth across personas, domains and devices, as measurement asks; change any of them. |
| D105 | **The template library** | Start from `wsx`'s templates and the general patterns of your workspace, rewritten as generic skills. Nothing personal or employer-specific; the name ledger and the employer-substance check run on it. | Create without an agent needs skills to pick; your workspace is the best-tested source of patterns, but only its patterns may leave it. |

## What you'll be asked for

- Confirm or change D101–D105 (the work proceeds on the recommendations meanwhile).
- **Pick the T2 profiles** (D104), or keep the ten above.
- **Confirm each deep scan** before it runs, with its expected cost.
- **Review the import proposals** for your workspace, the domain map's decisions first.
- Spot-check task equivalence (C10) once, for the release.
