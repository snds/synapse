---
title: Synapse — Measurement
type: plan
project: 26-synapse
status: draft
updated: 2026-10-14
---

# Measurement

**TL;DR:** Every run of Create, Import or the scanner produces a scorecard. Release gates are numbers, not impressions. The test set starts with a pinned snapshot of your workspace, the north star. It also includes generated workspaces, deliberately broken copies with an answer key, and workspaces in other formats. The gates below are starting points. Stage 0's first scan sets the real baselines.

## What we measure

| # | Metric | The question it answers | How it's measured | Starting gate |
|---|---|---|---|---|
| 1 | **Coverage** | Did every file land somewhere? | Files mapped, or excluded with a written reason, ÷ all files | 100% accounted for; at least 99% mapped for your workspace |
| 2 | **Edge fidelity** | Were the relationships kept? | Precision and recall of edges (frontmatter edges, wikilinks, load chains), source against output | Recall: at least 99% for hard edges, 97% for soft |
| 3 | **Structural validity** | Does the output pass every check? | All model checks plus your existing validators | 0 errors |
| 4 | **Routing equivalence** | Does the same request load the same skills? | A fixed set of requests: every trigger phrase, requests mined from your session logs, and hand-written edge cases. Ordered load sets compared. | At least 95% exact. Foundations-first holds 100% of the time. |
| 5 | **Close-out equivalence** | Do the same lenses run after work? | Lens sets per request, compared | At least 95% |
| 6 | **Token cost** | Is it cheaper or the same? | Session floor, median and 95th-percentile load set, worst case, against your current budgets | No regression above 5% |
| 7 | **Determinism** | Same input, same output? | Run twice and compare, ignoring timestamps | 100% identical |
| 8 | **Idempotence** | Is the output already clean? | Import the output again and count new proposals | 0 |
| 9 | **Scanner recall and precision** | Does the scan find real problems and avoid false ones? | Seeded broken copies with an answer key | Recall at least 90%, precision at least 80% |
| 10 | **Scan stability** | Does the scan give the same answer twice? | Overlap of findings across two runs on the same snapshot | At least 90% |
| 11 | **Agent dependence** | Are plain rules catching more over time? | Share of findings caught by deterministic checks | Rises every release |
| 12 | **Task equivalence** | Can the output do the same work? | A fixed set of real tasks run by an agent against source and output, graded by a rubric with your spot checks | Equal or better on at least 90% of tasks. Run per release, not per commit. |
| 13 | **Review load** | How much does a person have to check? | Proposals per 100 files and the share you accept | Tracked; acceptance should rise |
| 14 | **Fact consistency** | After a change, is anything live still stale? | Views and slots that disagree with their source after the impact review is applied | 0 |
| 15 | **Drift detection** | Does the check find hand-copied values that went stale? | Seeded stale copies with an answer key | Recall at least 90%, precision at least 80% |
| 16 | **Identity survival** | Do renames and moves outside the app keep identity? | Files moved in Finder, Obsidian or git, checked against their IDs | 100% |
| 17 | **Value round trip** | Do formats lose or change data? | Format a standard value for each supported locale, parse it back, compare. Also check that changing only a device's region changes no files. | 100% match; 0 file changes |
| 18 | **Surface reach** | Does every connected app actually load the rules? | The test signal for each app and install | 100% of file-based apps. Guided ones are tracked. |
| 19 | **Install safety** | Does connecting or removing harm your own config? | Each app's config compared before install and after uninstall; your own lines checked for changes | Identical after uninstall. 0 of your lines changed. |
| 20 | **Scan cost** | What does a deep scan cost? | Agent tokens and wall-clock minutes per 1,000 files. Baseline (first scan, 2026-10-14): about 6.1 million agent tokens and 35 minutes for 730 files across 11 parallel passes, which is about 8.4 million tokens per 1,000 files. | Falls each release as rules replace agent work (metric 11) |
| 21 | **Routing correctness** | Does each request reach the skill that owns it, in order, without loading what it didn't ask for? | `sy routing test` ([plan 11](11-routing-suite.md)): every trigger bare and in carriers, quoted description phrases, chains, reach, everyday sentences, architecture lints, the workspace's cases, tokens and time per answer | 0 gate failures; own-trigger recall 100%; 0 unreachable; everyday sentences under 5%; p95 under 16,000 tokens. Hub depth (`sy routing hubs`) is tracked, not gated |
| 22 | **Change yield** | Do a workspace's changes do what they said? | Closed ledger changes that hold ÷ all closed changes (`sy changes stats`, plan 16, D189) | Tracked, not gated, until a baseline exists |
| 23 | **Dead-rule share** | How much of a workspace never fires? | Dead verdicts, plus imported rules put on probation as never fired, ÷ all changes (`sy changes stats`, D189) | Tracked, not gated, until a baseline exists |

## Test workspaces (the corpus)

| Set | What it is | Where it runs |
|---|---|---|
| **T1: Your workspace** | A snapshot at a pinned commit, in a sandbox folder. Employer project notes stay inside it and never enter any shared corpus. | Your Mac only, on demand and before each release |
| **T2: Generated workspaces** | About 10 profiles, including `wsx`'s "Priya Nair" persona, a work-only engineer, a personal-only hobbyist, and a mixed user with three personas | CI on every change |
| **T3: Seeded breakage** | Copies of T1 and T2 with scripted damage: a hub edge removed, a knowledge entry orphaned, a skill duplicated, a wrong tier, a stale date, employer text in a personal area, a load-chain cycle, a missing tool manifest, stale copies of a status or name, a file renamed outside the app, a date written in a local format. Each carries an answer key. | CI. T1-based copies stay local. |
| **T4: Other formats** | A plain Obsidian vault, a repo with only `AGENTS.md`, a Cursor rules repo, a Claude Code skills folder, an old flat `wsx` workspace | CI |

## The scorecard

- **Saved as JSON per run,** plus a readable page.
- **Shown in the app** under Health → Create and import, with trends across runs.
- **Every failed gate links to its evidence:** the files, edges or requests that differed.

```text
sy score <source> <output>        compare an import or generation with its source
sy score --corpus T2,T3,T4        run the CI corpus
sy score --corpus T1              your snapshot, local only
```

## What we reuse

| Existing piece | Used for |
|---|---|
| `evaluate-skill-routing.py` | Routing equivalence, metric 4 |
| `evaluate-surface-trajectories.py` | Per-app behaviour checks |
| `test-validators.py` | Proving each check catches what it should |
| `workspace-harness.py` token lane | Token cost, metric 6 |
| `wsx` `VALIDATION.md` contracts | The first T2 profiles and their expected results |

## Rules for the gates

- **Gates only go up** after a baseline is set. Lowering one needs a written decision in the [decision log](decisions.md).
- **A release can't ship** with a failed gate on T2, T3 or T4. T1 failures block until you have reviewed them.
- **Every miss becomes a test.** A scanner miss found later is added to T3 with its answer.
