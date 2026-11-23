---
title: Synapse — Measurement
type: plan
project: 26-synapse
status: draft
updated: 2026-11-22
---

# Measurement

**TL;DR:** Every run of Create, Import or the scanner produces a scorecard. Release gates are numbers, not impressions. The test set starts with a pinned snapshot of your workspace, the north star. It also includes generated workspaces, deliberately broken copies with an answer key, and workspaces in other formats. The gates below are starting points. Stage 0's first scan sets the real baselines.

## Testing goal

Synapse is safe to release when three things hold. A person can get from install to a working, checked workspace in one sitting. Agent apps load that workspace's rules and nothing a person didn't approve. No secret, no employer content and no unapproved write leaves the place it belongs. The metrics below measure the first two. The release blockers and the permission checks prove the third. Added 2026-11-22 as Stage L item L8.12, from the gaps the doc-pack adoption found ([DOC-PACK.md](../../DOC-PACK.md)). These are planned, not yet built: each row names the test that exists today or the item that will build it.

## Critical journey

The one path that must always work, end to end, on a clean Mac and a clean Windows PC. A release that breaks any step doesn't ship.

| Step | What the person does | What proves it today |
|---|---|---|
| CJ1 | Installs Synapse and opens it. The tray service starts with it and keeps running when the window closes | `scripts/rebuild-mac.sh` reaches "is running"; X24 (L8.7) adds the window-closed case |
| CJ2 | Creates a workspace through the interview, or imports an existing one | X16 (time to baseline, 15 minutes or less); T2 and T4 scorecards in CI |
| CJ3 | Connects an agent app (Claude Code first). The app loads the rules on its next session | Metric 18 (surface reach) and its test signal; metric 19 (install safety) |
| CJ4 | Runs the checks. Health lists real problems and no false ones | Metric 9 on T3; metric 10 |
| CJ5 | Applies a proposed fix, then undoes it. The files come back byte for byte | X3, X6, X22 (L8.5) |
| CJ6 | Signs in to a service (Linear first) through the access process. The agent app uses it and never sees the token | LS rows for sy-access; `sy-access` `mcp_oauth_tests` |
| CJ7 | Rebuilds or updates the app. Every agent app's `*-sy` entry still works without a pasted command | D272; the rebuild script's last step (L8.11) |

## Release blockers

Each one must be ticked, with evidence, before a release. A blocker can't be deferred.

- [ ] RB1 Every gate in [What we measure](#what-we-measure) passes on T2, T3 and T4, and T1 failures are reviewed (the existing gate rule below)
- [ ] RB2 The critical journey CJ1–CJ7 passes on a clean Mac and a clean Windows PC, run by a person, with the date and build recorded
- [ ] RB3 Every LS threat row in [security-review.md](../stage-l/security-review.md) for shipped items is "Built" with its named test passing
- [ ] RB4 Every permission check below (P1–P6) passes
- [ ] RB5 The accessibility checks below (A1–A5) pass on both themes, on the Mac and on Windows
- [ ] RB6 The release is signed, the updater refuses an unsigned or older build, and rolling back works (X15e's engine, applied to Synapse)
- [ ] RB7 `cargo test`, clippy and fmt are clean on main, and the nightly Windows build is green

## Failure, permission, device and accessibility checks

The metrics above cover the happy path and seeded breakage. These cover the rest.

### Failure checks

| # | Check | Test |
|---|---|---|
| F1 | The service is killed mid-write. No file is left half-written, and the next start reports what was pending | Planned with L8.6 (events with a cursor) |
| F2 | The workspace is a git checkout with a conflict or a detached head. Checks still run and say so; no proposal applies until it is fixed | Planned; seeded into T3 |
| F3 | The relay or home server is down. Claims and asks survive through git | X15 |
| F4 | A source's upstream is force-pushed. The adopted copy is untouched and one proposal is raised | LS5 tests (`sy-source` `tests/listen.rs`) |
| F5 | Disk full or a read-only folder. A write fails with a plain message and nothing is lost | Planned |

### Permission checks

| # | Check | Test |
|---|---|---|
| P1 | An unregistered or changed program is refused by the access process, with a reason it can show | `sy-access` daemon tests; Watch reports it |
| P2 | An agent can't answer a destructive-tool ask from its own channel | X4 (`sy-service` `mcp::guard_tests::x4_*`) |
| P3 | A service with no route for the current repo (for example Linear inside an employer repo) is refused | `sy-access` `policy_tests` |
| P4 | No token appears in any log, audit line, agent app config, Warpcore's database or environment | Canary token search; Warpcore TX16 covers its side; LS29 with L8.11 |
| P5 | An unsigned, wrong-device or wrong-scope call to brain API v2 is refused | X21 (L8.2, L8.3) |
| P6 | Employer content never enters a personal area or a shared corpus | T3's planted employer text |

### Device checks

| # | Check | Test |
|---|---|---|
| V1 | Mac (Apple silicon) and Windows 11 x64 run the critical journey | RB2 |
| V2 | The phone web app pairs and shows live sessions | X15a (Sean's device check) |
| V3 | A wiped phone and laptop recover from the printed kit | X15f (Sean's device check) |
| V4 | The home-server container installs from its template | X15d (passed on Unraid; TrueNAS untried) |

### Accessibility checks

| # | Check | Test |
|---|---|---|
| A1 | Keyboard only: every action is reachable, focus is always visible, and the order follows the screen | Planned: a keyboard walk per screen in DESIGN-L.md |
| A2 | VoiceOver (Mac) and Narrator (Windows) name every control and announce state changes | Planned: a screen-reader pass per release |
| A3 | Text and controls meet WCAG 2.2 AA contrast in both themes | Unicron's token contrast checks; a per-screen check for app-only colours |
| A4 | Reduced motion is honoured, and nothing relies on colour alone | Planned |
| A5 | Text scales to 200% without lost content or overlap | Planned |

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
