---
title: Harnesses
type: plan
project: 26-synapse
status: approved in part; staged as Stage H
updated: 2026-10-22
---

# Harnesses

**TL;DR:** A harness is a portable definition of what good work looks like for one kind of output. It does two jobs. **Before** the work, it hands the agent a short, ordered path to the exact skills, knowledge, frameworks, intent and project values that the output depends on. **After** the work, it checks the output against named criteria and refuses `done` until they pass or a person decides. Harnesses are written once against the workspace model, not against anyone's files. Each user's workspace binds them at run time. Nothing in a harness names a path, a brand, a person or a model.

**Status:** 2026-10-22. Sean's answers came the same day (§11): harnesses are a standing tool for every piece of work (D115); they grow with the work through reviewed agent proposals (§4.1, D116); judges grow into counting, option D (§3.3, D117). The work is planned as [Stage H](../stage-h/STAGE-H.md), and H0 is built. Research behind it: the workspace note `08-knowledge/research/domain-harness-architecture.md`.

---

## 1. Why skills are not enough

A skill is advice that loads when its trigger fires. It cannot say "no." The workspace today has rules (constitutions, frameworks, lenses) and checks (`sy check`, close-out detectors, the visual prove engine), but no object joins a rule to the check that enforces it, or to the reading an agent needs to meet it.

Field evidence (cited in the research note):

- Instruction files are advisory. Only something that can block completion is a gate.
- Agents game gates. Asking them not to barely helps. Read-only checks, an escape hatch to a person, and a retry cap help a lot.
- Model judges are repeatable without being right. They need calibration against a person's labels.
- Design-system compliance is highest when the agent gets a machine-readable registry, not prose.

So a harness has to **supply** the right context, not only **refuse** the wrong output. Most failed work is an agent that never read the rule, not one that read it and broke it.

## 2. Two meanings of "independent of context"

1. **Independent of the user.** The same harness runs on Sean's workspace, on a generated one, and on an imported one in another format. It refers to roles in the model (the foundation of this area, the hub for this kind of output, knowledge tagged with this domain), never to file paths.
2. **Independent of the agent's memory.** The harness never relies on what happens to be in an agent's context window. It resolves from files, writes its plan and verdict to files, and gives the same answer to any agent on any surface.

## 3. Anatomy

A harness is a new node type in the model.

| Part | What it holds | Example (UI screen harness) |
|---|---|---|
| **Scope** | Which area, which kind of output, which triggers | Area `ui`; output kind `screen`; triggers "design a screen", "mock up" |
| **Criteria** | Numbered, testable statements, each `must`, `must-not` or `should` | "Every color, space and type value comes from the target system's tokens." |
| **Supply** | For each criterion, a selector for what the agent must read first | Foundation of area `ui` (color); the design-system's token registry; knowledge with domain `design` and trigger `tokens` |
| **Check** | For each criterion, how it is decided: a deterministic check, a calibrated judge, or a person | `values.on-token` (deterministic) |
| **Evidence** | What the output must leave behind for the check to run | A capture with provenance; the token report |
| **Policy** | Retry cap, escape hatch, explore or ship mode | 3 retries; `blocked: needs-person`; ship blocks |

### 3.1 Supply selectors

Selectors name roles. The resolver turns them into paths in one workspace.

| Selector | Resolves to | Comes from |
|---|---|---|
| `foundation(area)` | The foundations that area's hub loads first | Load chains (router) |
| `hub(area)` / `spokes(area, topic)` | The lead skill and the matching specialty skills | Domain and skill nodes |
| `framework(governs: area)` | The operating model with highest doctrine | Framework nodes |
| `knowledge(domain, triggers)` | Matched knowledge entries, freshest first | Knowledge index and hints |
| `intent(current)` | The task's approved contract: its numbered asks | The project's intent or plan file |
| `values(kind)` | The project's own values: tokens, budgets, engine, brand, content, components (its component code, added 2026-10-22 for the component-spec harness) | Project files (`DESIGN.md` and kin) |
| `reference(id)` | A standard others follow | Reference nodes |

A selector that resolves to nothing is a **supply gap**. The harness still runs. The gap is shown, and the criterion it serves is marked as at risk.

### 3.2 Check classes

| Class | Decided by | Counts toward pass? |
|---|---|---|
| `measured` | A deterministic check or tool, read-only to the agent | Yes |
| `judged` | A model judge from a different model family, one criterion per call, order swapped, with an "unknown" exit, that has passed its calibration floor | Yes |
| `person` | A named person's answer | Yes |
| `attested` | The agent or anyone saying so | No. Shown, never counted. |
| `unbound` | No check exists yet | No. Shown in coverage. |

Order is fixed: measured, then judged, then person. A failed measurement ends the run. A judge never overrules a measurement.

### 3.3 Judges: option D (D117)

**What a judge is.** Some criteria can't be measured by code. "The hierarchy reads in the right order" is one. A judge is a second model that looks at the output and answers pass, fail or unknown for one criterion.

**Why it needs care.** A judge can be very consistent and still wrong. It gives the same answer every time, so it looks trustworthy. It may prefer the first option it sees, longer answers, or text that sounds like its own. Studies in 2025 and 2026 found all three. Consistency is easy to check. Being right needs a person to compare against.

**What calibration means here.** The owner labels a few dozen real outputs for one criterion (an estimate; the right number shows up in the first set). Each label is pass or fail with one sentence of why. The judge grades the same outputs. If they agree well enough after allowing for luck (a kappa score; 0.6 is a common "substantial" floor), the judge's verdicts count. If not, the judge prompt is tuned or the criterion stays with a person.

**The options:**

| Option | How it works | Cost to the owner | Risk |
|---|---|---|---|
| A · Trust by default | Any strong model's verdict counts | None | Confident wrong passes; taste drifts toward the model's |
| B · Calibrate first | A judge counts only after it matches the owner's labels | A labeling session per criterion before it counts | Slow start; fewer criteria covered early |
| C · No judges | Only measured checks and people | Every taste call goes to a person | Review load; the harness can't scale taste |
| **D · Grow into it** (recommended) | The judge runs from day one, **advisory**: it shows its verdict but never counts. Each time the owner overrides or confirms it during normal review, that answer becomes a label. Once a criterion has enough labels and the judge clears the floor, the app proposes promoting it to counting. The owner approves. | No separate session; labels come from review the owner already does | Early on, taste calls still need a person |

D fits the rule in §4.1: harnesses grow with the work, and a person approves each change. Promotion to counting is just one more harness change. **Sean chose D on 2026-10-22 (D117).**

**For other users.** The owner is whoever owns the workspace. Labels are theirs and stay in their workspace. Create can ship starter labels for common criteria, marked as someone else's taste, which never count until the owner's own labels confirm them.

## 4. Lifecycle

1. **Resolve.** Bind the harness to this workspace: selectors become paths, checks become runnable commands. The result is a **plan**, keyed by the harness version, the workspace index hash and the task. Same key, same plan.
2. **Brief.** Give the agent the plan in three levels, to keep tokens down:
   - Level 1, always: the criteria list and what each will be checked by (a few hundred tokens).
   - Level 2, on start: the ordered reading path (the router's load set, narrowed to what the criteria need).
   - Level 3, on demand: deep references, opened when a criterion needs them.
3. **Work.** The agent produces. The harness is not in the loop.
4. **Gate.** Run the checks in order. Write the **verdict**: each criterion's class, result, evidence and the hashes of the harness and checks used.
5. **Return.** On a fail, the agent gets the failed criteria, why, and the supply path for each, so the retry reads the right thing. On the cap, or if the agent takes the escape hatch, the verdict is `blocked` and a person decides.
6. **Learn.** Supply gaps, unbound criteria, repeated fails, overrides and judge disagreements become harness proposals, beside any the agent filed. A person reviews them (§4.1).

### 4.1 Harnesses grow with the work

Sean's rule (2026-10-22): harnesses grow like knowledge does. Agents may propose changes. A person approves every change.

**Who proposes.**

- **The agent doing the work,** at any time, unprompted. It may find a criterion that is wrong, missing, too loose, too strict, or a better way to do the work that the harness does not allow.
- **The engine,** from patterns it can count: a criterion people keep overriding, a supply gap that keeps blocking, a judge that keeps disagreeing with its owner, a check that never fails anything.

**What a proposal must carry.** The bar is that the agent shows it understood the work, not only the rule.

| Field | Question it answers |
|---|---|
| Task and intent | What was asked, and which approved intent or plan it served |
| What the work required | The agent's own reading of what good looks like here, in a sentence or two |
| The friction | Which criterion, supply or check got in the way, with the run and verdict that show it |
| The change | The exact edit: add, change, retire, rebind, or allow an alternative path |
| Reach | Every other harness, project and workspace that uses this one, from the index |
| Proof | How the new rule would be checked: a test case, a planted defect, or "goes to a person" |
| Self-interest | Whether the proposal would turn the proposer's own failed run into a pass |

A proposal missing a field is returned to the agent before it reaches anyone. The engine fills in Reach and Self-interest itself; the agent cannot set them.

**What happens to the current run.** A proposal never waives a gate. The agent has two honest choices:

1. **Finish inside the harness** and file the proposal alongside. The verdict records both.
2. **Stop and ask:** the verdict is `blocked: proposal-pending`. The person can approve a one-time exception for this run, approve the change itself, or decline.

A run that fails and files a proposal is still a failed run until a person says otherwise. That is how proposals stay out of the cheating playbook.

**Review.** Proposals arrive in the app's existing proposal flow (the same one agent fixes use, D114), with the diff, the reach and a self-interest flag on top. Accepting one bumps the harness version. Verdicts record which version judged them, so old verdicts keep meaning what they meant.

**Guards.**

- Proposals that relax a gate the proposer just failed are flagged, and need evidence beyond that one run.
- Retiring a `must` criterion needs a reason in plain words, kept with the change.
- Proposals are capped per harness per day, so one stuck agent can't flood the queue.
- Every change is a file diff in git, reviewable and reversible.

## 5. Where it lands in the engine

| Crate or part | New work | Reuses |
|---|---|---|
| `sy-model` + `schemas/v1/` | `harness.schema.json`, `verdict.schema.json`; Harness and Criterion types | Check, Tool, Lens, Domain, Area |
| `sy-route` | `brief(task, harness)`: the load set narrowed to the criteria's supply | The router (exit test E2 still holds) |
| `sy-check` | Checks that target work outputs, not only workspace files; criterion → check binding | Check ids, severities, fixes |
| `sy-service` | Runs, verdict records, retry counts, receipts | `runs.rs` |
| `sy-surface` | Per-surface shims: a stop gate where the app has hooks, a rules block where it has rules, an MCP tool where it has neither | The installer (marked blocks, records, byte-exact uninstall) |
| `sy` CLI | `sy harness resolve`, `brief`, `gate`, `verdict` | The CLI is the floor every surface and CI can call |
| App | A Harnesses screen: coverage per domain, supply gaps, verdict history, calibration status | Health's issue list, Domains & skills |
| Create / Import | Create ships generic harnesses per domain. Import mines lenses and checks into criteria, marks the rest `unbound` | Templates, scorecards |

### 5.1 The agent interface

One small MCP server, the same on every surface:

| Call | Returns |
|---|---|
| `harness.find(task)` | Matching harnesses for this request |
| `harness.brief(id, task)` | Level 1 and 2 of the plan |
| `harness.open(id, criterion)` | Level 3 for one criterion |
| `harness.gate(id, run)` | The verdict |
| `harness.escalate(id, run, reason)` | `blocked`, with the reason for a person |
| `harness.propose(id, run, change)` | A proposal with the §4.1 fields, queued for review; returned if a field is missing |

The agent can read the harness. It cannot edit criteria, checks or thresholds. Those change only through the app's reviewed proposal flow.

## 6. Example: one harness, two workspaces

**Harness `ui.screen`, criterion 2:** "Every color, space and type value comes from the target system's tokens."

| | Sean's workspace | A new user's generated workspace |
|---|---|---|
| `foundation(ui)` | `design-foundations`, `found-color` | Create's generic design foundation |
| `values(tokens)` | The project's `DESIGN.md` and token package | The user's token file, or a supply gap if none |
| `knowledge(design, tokens)` | Token-architecture notes | None yet. Supply gap; the brief says so. |
| Check | `values.on-token` with the repo's lint | Same check; the lint profile is chosen from the stack it finds |

Same harness. Different paths. Same verdict vocabulary.

## 7. Starting library

One harness per output kind, grouped by domain. Each ships criteria, selectors, the checks that exist and honest `unbound` marks for the ones that don't.

| Domain | Harnesses | Measured today | Gaps to build |
|---|---|---|---|
| UX design | flow, state matrix, IA map | State completeness, accessibility | Flow-structure check |
| UI design | screen, component | Tokens, contrast, library components used | Hand-drawn shapes vs instances in Figma |
| Visual and graphic | composition, export | Contrast, type scale, grid | Grid probe for static comps |
| Visual QA | literal match, spirit match | Visual prove engine | None blocking |
| Design systems | token set, component contract | Schema, contract, tier lint | Code Connect parity |
| 3D, game assets | asset | Format validator, poly and texture budgets | Silhouette from several views (judge) |
| 3D, parametric | printable part | Solid validity, wall thickness, overhangs | Whole harness; no domain yet |
| Game design | system, economy | Headless simulation | Pillar fit (judge) |
| Research | finding, synthesis | Citations resolve, dates, confidence stated | Claim support (judge) |
| Engineering | change | Tests, lint, type check | Mostly present |

## 8. Measurement

New scorecard rows, numbered after the current list:

| Metric | Question | Starting gate |
|---|---|---|
| Harness coverage | What share of `must` criteria have a measured or calibrated check? | Tracked per domain; rises every release |
| Supply resolution | What share of selectors resolve in this workspace? | At least 90% on the north star; gaps listed on others |
| Brief determinism | Same task and index, same brief? | 100% |
| Check calibration | Do deterministic checks catch planted defects without false fires? | Zero misses, zero false fires on the seeded set |
| Judge agreement | Chance-corrected agreement with the owner's labels | Kappa at least 0.6, or the criterion stays advisory |
| Reliability | Pass on every one of k runs (pass^k), not any one | Tracked; release gate per harness once it has a golden set |
| Brief cost | Tokens in Level 1 and 2 | Under the session floor budget |
| Tamper | Edits to criteria, checks or thresholds outside review | 0 |

## 9. Risks

- **Green theater.** A verdict that cannot fail. Every check ships planted defects.
- **Gate editing.** The agent changes the test. Criteria and checks are read-only to agents and hashed in the verdict.
- **Judge drift.** A judge agrees with itself and not with the owner. Calibrate; below the floor, it is advisory and says so.
- **Brief bloat.** The brief costs more than it saves. Three levels, a budget, and a scorecard row.
- **Over-gating exploration.** Blocking kills divergence. Explore mode reports; ship mode blocks.
- **Surfaces without hooks.** Some apps cannot block. Their row says so; the MCP tool and CI are the backstop.
- **Wrong generic default.** A generic harness that fits no one. Create proposes; the user accepts per domain.

## 10. Phases

| Phase | Work | Exit test |
|---|---|---|
| H0 · Model | Schemas, types, three example harnesses (visual QA, UI screen, research finding) | Schemas validate; examples resolve on T1c and on two `corpus/t2` workspaces |
| H1 · Resolve and brief | `sy harness resolve` and `brief`, built on the router | Brief determinism 100%; supply resolution at least 90% on T1c |
| H2 · Gate | Measured checks on outputs; verdict records; retry cap; escape hatch; harness proposals and versioning (§4.1) | Planted defects: zero misses, zero false fires; tamper test refuses an edited threshold; a proposal missing a field is returned; a self-serving relaxation is flagged |
| H3 · Shims | Stop gate for apps with hooks; rules block; MCP server; CI recipe | Surface parity: same verdict from each shim on the same run |
| H4 · Judges | Calibration sets from the owner; cross-family judge; order swap | Criteria under the kappa floor stay advisory, and the brief says so |
| H5 · Create and Import | Generic library in Create; mining in Import; scorecard rows | Coverage and supply resolution reported for every T2 workspace |
| HC · Compiler | A role picks its harnesses; every supply gap is filled cheapest first, by a wire or a native draft with a research brief ([plan 10](10-harness-compiler.md)) | Every gap planned, the prediction holding on disk, drafts passing the checks (HC0–HC8) |

H0 to H3 need no agent. H4 needs the agent bridge (Stage 5). H5 rides with Create and Import. HC needs only H0; its reference track runs with an agent.

## 11. Decisions

Numbers are assigned once each is final.

| Proposal | Status | Why | Rejected |
|---|---|---|---|
| A harness is a model node with its own schema, used for all work (D115) | **Approved (Sean, 2026-10-22).** Harnesses are a standing tool every workspace uses for every piece of work. | It has to travel to every user's workspace | A skill with extra frontmatter (cannot refuse; mixes advice and law) |
| Supply is role selectors, never paths (D118) | Proposed; H0 is built on it | User independence | Paths with per-user overrides |
| One verdict vocabulary: measured, judged, person, attested, unbound, blocked (D119) | Proposed | Only the first three count; the rest stay visible | Pass/fail only (hides gaps) |
| The CLI is the gate; surface hooks only call it (D120) | Proposed | One mechanism, many shims, as the workspace already requires | Logic inside each app's hook |
| Agents never edit a harness; they propose changes (D116) | **Amended (Sean, 2026-10-22).** Agents never edit a harness directly, but may propose changes at any time, spontaneously, with the evidence in §4.1. A person approves every change. | The gaming evidence | Agent-editable criteria |
| Judges grow into counting (§3.3, D117) | **Approved: option D (Sean, 2026-10-22).** Advisory from day one; promoted by an approved proposal once it agrees with the owner. | Reliability is not validity | Trusting a strong model by default |
| Explore and ship modes (D121) | Proposed | Gates should not kill exploration | Always blocking |
