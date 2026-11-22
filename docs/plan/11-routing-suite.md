---
title: The routing suite
type: plan
project: 26-synapse
status: built 2026-10-23; D133, D135 and D137 approved and built; D134 approved with a split (D276) and built 2026-11-20; D130–D132 proposed
updated: 2026-11-20
---

# The routing suite

**TL;DR:** `sy routing test <workspace>` checks that a workspace's router sends each request to the skill that owns it, in the right order, without loading what the request didn't ask for, and cheaply. It works on any workspace the router reads, in either dialect, because it **writes most of its cases from the workspace itself**: every trigger, every phrase a description quotes, every load chain. Then it adds everyday sentences that must load nothing, architecture lints from the design-skill rearchitecture, the workspace's own routing cases, and budgets for tokens and time. The E2 oracle (Stage 1) proves the Rust router answers like the Python one; this suite proves the answers are *right*.

**Status:** built 2026-10-23 at Sean's ask ("create a comprehensive testing suite for the router that would work for any potential routing … make sure [the app] can route agents correctly and efficiently"). It runs on Sean's workspace, the ten T2 workspaces and generated ones. D130–D134 are proposed; work proceeded on them.

---

## 1. Why

The design-skill rearchitecture (2026-10-22) found that most design subspecialties were present but unreachable: in 19 everyday asks, 2 reached their owner. Nothing had measured it. The E2 oracle compares two routers with each other, so a wrong answer both give passes. The workspace's own corpus (`skill-routing-cases.jsonl`) checks the asks someone thought to write down. Neither asks whether *every* skill can be reached, or whether ordinary English sets the router off.

## 2. What it checks

Each family writes its cases from the workspace, so it needs no list for a new workspace. A **gate** fails the run; a **warning** fails it only with `--strict`; a **note** never fails it.

| Family | Cases | Gate |
|---|---|---|
| **own-trigger** | Every trigger, bare and inside three neutral carrier sentences, must reach its own skill | gate |
| **chain** | Every load chain ends with its skill, names each step once, names only skills that exist, puts foundations before hubs before spokes, and contains the spoke's hub; the same request twice gives the same answer. Answers that load a foundation after another chain's hub or spoke are counted | gate; the cross-chain count is a warning |
| **reach** | Each skill is reached by its own triggers, through another skill's chain, as a lens, by a curated route, or only through its hub's prose | unreachable is a gate; hub-prose-only is a warning |
| **description** | Each phrase a description quotes ("Trigger on …") is asked; it should load the skill | warning (recall metric) |
| **noise** | Everyday sentences and work chatter (`corpus/routing/noise.txt`, no workspace's own terms) must load nothing; each carrier with a nonsense word in place of the trigger must load nothing | over the rate budget is a gate |
| **metamorphic** | Politeness ("Please — … Thanks!") and upper case don't change what matches | warning |
| **lint** | Stopword and one-letter triggers; filler-only phrases; one trigger loading unrelated chains | stopword is a gate; filler a warning; collisions a note |
| **architecture** | One hub per `area`; one domain per spoke-name prefix; every spoke has a hub that exists; hubs with spokes declare an area; hubs over the thin-hub budget; likely duplicate spokes under different hubs | contested area and a missing hub are gates; the rest warn or note |
| **cases** | The workspace's routing cases: `expect_skills`, `forbid_skills`, `expect_routes`, `forbid_routes`, `expect_knowledge`, `forbid_knowledge`, `min_layer0` | gate |
| **efficiency** | Estimated tokens (bytes ÷ 4) each answer loads, p50, p95 and max, with the widest answers named; microseconds per answer | p95 tokens and max time are gates; max tokens warns |

Budgets (`Budget::default()`): p95 16,000 tokens, max 32,000, 50 ms per answer, 5% of everyday sentences, thin hubs 1,500 words, 50% description overlap for a likely duplicate. `--max-tokens` sets the p95.

**Dialects.** A `wsx` workspace's router loads no chains, by design (its rules, ported for C12). The suite reports that once, as a warning that spokes load without their hub, instead of failing each spoke.

**Privacy.** The report names triggers, which can be private. It's printed for the workspace's owner and never sent anywhere. The noise corpus holds no workspace's terms.

## 3. How it's tested

`crates/sy-route/tests/suite.rs`:

- **A clean workspace passes** with no warning: every trigger reaches its skill, every quoted phrase too, nothing is hub-prose-only, its case passes.
- **Fourteen planted defects are each caught** by the family that owns them: a contested area, a hub-prose spoke, an unreachable spoke, a hubless spoke, a spoke loaded before its hub, a chain naming a missing skill, a spoke whose hub isn't in its chain, a stopword trigger, a filler trigger, an everyday trigger over the noise budget, a prefix across two domains, a likely duplicate, an unreached description phrase, a failing case, and an over-budget p95.
- **Generated workspaces** (25 rounds, a deterministic generator): own-trigger recall is 100%, nothing fires on noise, no chain fails, and two runs agree.
- **The T2 corpus** (ten `wsx` workspaces): no failure, own-trigger recall 100%.

`crates/sy/src/main.rs` tests the command: the exit codes, `--json`, and a cases file that fails the run.

## 4. Results on Sean's workspace

| | Before (2026-10-23, after the design rearchitecture) | After the all-domains pass |
|---|---|---|
| Triggers | 1,806 | 2,586 |
| Own triggers that reach their skill | 100% | 100% |
| Skills reached only through hub prose | 129 | 0 |
| Description phrases that reach their skill | 155 of 476 (33%) | 234 of 476 (49%) |
| Everyday sentences that load a skill | 2 of 60 (`battery`, `pasta`) | 0 of 82 |
| Routing cases | 143 of 143 | 143 of 143 |
| Tokens per answer p50 / p95 / max | 4,552 / 13,181 / 22,741 | 7,223 / 13,387 / 28,687 |
| Answers loading a foundation late, across chains | 361 | 515 (more answers now load spokes); 0 after D133 |
| Time per answer, max | 3–5 ms | 2–3 ms |

p50 rose because answers now reach spokes, which load their hub and foundation too: the right reading costs more than the hub alone, and p95 barely moved. The workspace-side changes are recorded in the vault (`07-projects/19-workspace-brain/reports/routing-architecture-all-domains_v1.0_2026-10-23.md`).

## 5. Decisions

| # | Decision | Why | Alternatives |
|---|---|---|---|
| D130 | **Proposed; built on it:** the suite writes its cases from the workspace (triggers, description phrases, chains) and adds a fixed, workspace-free noise corpus; a workspace's own cases file is read when present | Works on any workspace with no list to maintain, and finds what nobody thought to write down | A fixed request list per workspace |
| D131 | **Proposed; built on it:** gates are the routing contract (own triggers reach, chains in order, nothing unreachable, one hub per area, the owner's cases, the p95 and time budgets); recall, collisions and architecture taste warn or note | A failure must mean the router is wrong, not that a workspace is young | Everything gates; nothing gates |
| D132 | **Proposed; built on it:** hubs declare `area`, read by the suite, the compiler and the resolver; a contested area fails | One home per subspecialty, machine-checked | Infer areas from names |
| D133 | **Approved by Sean 2026-10-23; built:** foundations load first across chains, not just within each (a stable partition after the merge; suggestions and lenses keep the merge order). The suite's count went from 515 to 0 | The contract says foundations first; today it holds per chain only | Keep per-chain order (the oracle's answers unchanged) |
| D134 | **Approved with a split by [D276](decisions.md#d276) (2026-11-20); built:** Health runs the full suite (on demand and nightly); a workspace's CI runs `sy routing test --no-directions`; each run carries metric 21 ([§10](#10-in-health-and-in-ci)) | Routing regressions show up when a skill is added, not weeks later | Run it by hand only |

## 6. Not yet

- **Description recall** is a metric, not a gate. Half the quoted phrases still miss; some are full sentences an author wrote as examples. Whether every quoted ask should become a trigger is the owner's call.
- **Requests mined from session logs** (metric 4's second source) wait for the scan's agent passes.
- **Hint lines** (Layer 0's curated, knowledge and index tiers) are covered only by the cases file's `expect_routes` and `expect_knowledge`; a generated family for them would mirror own-trigger.

## 7. Hub depth

**Why.** A hub loads in full before any of its spokes. When it also carries a subspecialty's
depth, an agent answers from the hub, the spoke never loads, and the two copies drift. Word count
alone doesn't show it: on Sean's workspace 20 hubs are over 1,500 words, and almost all of that is
hub material (spoke tables, principles, the execution protocol #13 asks for, cross-hub references).

**What it does.** `sy routing hubs <workspace> [--json] [--all]` reads each hub with spokes,
section by section, and compares every section with the hub's spokes and the foundations it loads:
five-word shingles for shared wording, TF-IDF cosine (over every skill in the workspace) for shared
subject. Each section gets a kind:

| Kind | Rule (defaults in `hubs::Limits`) | Movable |
|---|---|---|
| routing | names two or more spokes, on a quarter of its lines or more | no |
| contract | a heading every hub carries (principles, protocol, grammar, boundaries, references, commands …); a contract that hands stages to two or more spokes stays one | no; over 600 words it's reported as heavy |
| duplicate | 15% or more of its five-word runs are in one spoke or foundation (reference lists aside) | yes |
| territory | more like one spoke than the spokes together, and either cosine 0.30 with a 0.15 lead over the next spoke, or 600+ words with cosine 0.20 and twice the next | yes |
| homeless | 250+ words, not a contract, and unlike any spoke and the area as a whole | yes |
| standard | anything else | no |

`sy routing test` adds each hub's movable words as an architecture note. Each movable section carries its review context ([plan 12](12-review-context.md)): the shared passages or subject, how many skills load the hub, what points at the section and the decision notes that govern it, or a one-line "no context needed" when it's an exact short copy. The kinds are a
reviewer's starting point, never an edit: nothing is moved without a reviewed change.

**Calibration.** On the vault as it stood before the design rearchitecture (2026-10-22, `f278851`), it
finds the case the audit found by hand: `ds-advisor`'s 2,689-word "Foundational Design Principles"
as `design-foundations`' territory. A test (`tests/hubs.rs`) plants one section of each kind.

**On Sean's workspace (2026-10-23).** 5 hubs were flagged. One move was made:
`material-symbols-project`'s 581-word Figma icon-positioning technique went to a reference file the
hub reads on demand (1,159 → 671 words). The other flags were reviewed and kept as hub material:

- `lead-visual-qa`'s delta-analysis method is the one every visual-QA spoke shares;
- `lead-game-developer`'s architecture principles belong to the Legion context the hub is scoped to;
- `lead-motion-designer`'s directive is area-wide;
- the boilerplate standards pointers are shared on purpose.

Two heavy contracts are listed for later: `figma`'s execution protocol (1,122 words) and
`lead-accessibility-architect`'s principles (810). **Precision is the limit:** method and philosophy
sections read as homeless or territory, so a reviewer still decides each one.

| # | Decision | Why | Alternatives |
|---|---|---|---|
| D135 | **Approved by Sean 2026-10-23; built:** hub depth is a report (`sy routing hubs`, notes in `sy routing test`), never a gate and never an automatic move | Its kinds need a reviewer; a move changes what loads | A gate on hub size; moving sections automatically |

## 8. Accepted exceptions

**Why.** A reviewed finding that the owner keeps (a heavy contract section, a trigger that is an
everyday word on purpose) shouldn't be raised again on every run. Sean, 2026-10-23: "allow for
exceptions that can be noted and accepted by the routing scripts".

**How.** A workspace keeps `02-shared-references/routing-exceptions.jsonl` beside its routing
cases (`--exceptions <file>` names another). Each line is one exception:

| Field | Meaning |
|---|---|
| `id` | Its name, unique in the file |
| `family` | A suite family (`noise`, `description`, `architecture` …) or `hubs` for a hub section; optional |
| `skill` | The skill or hub it covers; optional |
| `section` | A hub section's heading, exactly; optional |
| `contains` | Text the finding's message or request contains; optional |
| `reason`, `accepted_by`, `date` | Why it's accepted, who accepted it, when. All three are required |

At least one of `skill`, `section` or `contains` is required, so no exception covers everything.
`sy routing test` lists a finding an exception covers under "accepted", with the reason. Accepted
findings count as neither failures nor warnings; families tally them separately. `sy routing hubs`
lists an accepted section as accepted, outside the movable and heavy counts. An exception that
matches nothing any more is reported (`matches nothing any more; remove it`), so the file stays
current. The file is the workspace's own and reviewed like any change (D116's rule): the scripts
only read it.

**On Sean's workspace (2026-10-23).** Ten hub sections are accepted: `figma`'s execution protocol
and `lead-accessibility-architect`'s principles (accepted by Sean), and the eight the hub-depth
review kept (accepted by Claude's review, reported to Sean). One flag stays open:
`material-symbols-project`'s partly copied "Shared config.json".

| # | Decision | Why | Alternatives |
|---|---|---|---|
| D137 | **Approved by Sean 2026-10-23; built:** the routing scripts read the workspace's accepted exceptions. A finding or hub section one covers is listed as accepted, with its reason, and counts as neither a failure nor a warning; an exception that matches nothing is reported for removal. Every exception carries a reason, who accepted it and when | Reviewed findings the owner keeps shouldn't come back every run, and accepting one stays visible and reversible | Suppress by editing the thresholds; no exceptions; exceptions without provenance |

## 9. Directions (Stage L item L3.5)

`sy routing test` also runs the suite on directions (plan 18 §5.2): every routed item's path, each own trigger asked as a request, the route files' hash check (X8), and the tokens a cold agent spends from directions against today's route files (X9, X10). It works in both dialects. The families, the token counts and the results are in [routing-directions.md](../model/routing-directions.md). `--no-directions` skips them.

## 10. In Health and in CI

[D134](decisions.md#d134), approved with a split by [D276](decisions.md#d276), is built as two forms of one run.

| Where | What runs | When |
|---|---|---|
| **Health** | The full suite: the router's families and the directions families (a full parse of the workspace) | Every time you press Health's one scan (**Check again**), and nightly in the service: about 10 minutes after it starts, then once a day |
| **A workspace's CI** | `sy routing test <workspace> --no-directions`: the router's families alone | On every push, where the workspace's CI has `sy` |

**Both forms read the same files.** That means the workspace's own cases (`02-shared-references/skill-routing-cases.jsonl`) and its accepted exceptions (`02-shared-references/routing-exceptions.jsonl`). An accepted finding counts as neither a failure nor a warning in either form. Both go through one function, `sy_direct::suite::workspace`.

**In Health:**

- **It is part of the one scan** (Sean, 2026-11-21: one button, then the decisions that need you, as CleanMyMac does). **Check again** re-reads the workspace and says so, then runs the suite. If the suite has anything for a person, a second line says how many decisions wait, and they're in Checks.
- Each family with a gate failure after the exceptions is one Health issue (`routing.<family>`, high). It is a decision (`fix_kind: decide`), not an agent's edit. Which skill owns a request is the workspace's call: change a trigger or a chain, or accept it as an exception with a reason. The issue lists the skills by name and no files, so the agent fixer never takes it.
- Warnings stay in the run, not in the issue list.
- `routing_last` answers with the latest run: its status, families, metrics, its first 50 findings (gate failures first), and metric 21.
- The run is kept in memory, so after a restart Health has none until the nightly run.
- Nothing is written.

**Metric 21** ([plan 05](05-measurement.md), routing correctness) passes when all of these hold:

- 0 gate failures.
- Own-trigger recall is 100%.
- 0 skills are unreachable.
- Fewer than 5% of everyday sentences load a skill.
- p95 tokens per answer are within the budget (16,000).

Each run carries the metric, with what fell short in words (`sy_service::routing::metric`).

**Why CI leaves the directions out:**

- A full parse is slow in CI.
- The efficiency family's limit is 50 ms per answer, and that limit is set for a release build. A debug build of Sean's workspace can go over it on one slow answer. That's the router's budget being measured on the wrong build, not a routing fault.
- So CI stays on `--no-directions`, and a CI that builds `sy` itself should build it with `--release`.

**The CI step.** The app's Create writes no CI workflow, so a workspace adds the step itself:

```yaml
- name: Routing suite
  run: sy routing test . --no-directions
```

The command exits 1 on a gate failure (with `--strict`, on a warning too), and exits 2 when it can't run.
