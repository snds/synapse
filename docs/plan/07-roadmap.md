---
title: Synapse — Roadmap
type: plan
project: 26-synapse
status: draft
updated: 2026-10-14
---

# Roadmap

**TL;DR:** Seven stages, plus tracks that run throughout.

- **Stage 0** defines the workspace model and scans your workspace, before any app code exists.
- **Stages 1–3** build the engine, then the app you use daily, then create, import and measurement.
- **Stages 4–6** add personas and access, agents and plugins, and multi-device sync.
- **Stage 7** happens only if you decide to sell it.

Each stage ships something you use, on Mac and Windows.

## Order of work

```mermaid
flowchart LR
  S0["Stage 0: Model and map"] --> S1["Stage 1: Core engine and CLI"]
  S1 --> S2["Stage 2: App and tray"]
  S2 --> S3["Stage 3: Import, create, measure"]
  S2 --> S4["Stage 4: Personas and access"]
  S3 --> S5["Stage 5: Agents, plugins, 3D"]
  S4 --> S6["Stage 6: Fleet"]
  S2 --> SH["Stage H: Harnesses (H0–H3 beside Stage 4)"]
  SH -.->|"H4 judges"| S5
  S5 --> G{"Commercial go?"}
  S6 --> G
  G -->|yes| S7["Stage 7: Product readiness"]
  V["Track: Vaultwarden"] -.-> S4
  M["Track: Measurement, from Stage 0 on"] -.-> S3
```

_Legend: solid arrows mean "needs the earlier stage." Dotted arrows show a track feeding a stage. The diamond is your decision._

**Stages 3 and 4 can run in either order.** The model and the generator come first because you named them as the biggest part. If login trouble gets worse, Stage 4's first two phases (Watch, then Broker) can move ahead of Stage 3. They don't depend on the importer.

## Effort

Sizes are in **focused weeks**: full-time-equivalent weeks of building with agent help. Calendar time depends on the hours you give it. Each stage includes about 30% for Windows.

| Stage | Size |
|---|---|
| 0 Model and map | 3–5 |
| 1 Core engine and CLI | 6–8 |
| 2 App and tray | 8–10 |
| 3 Import, create, measure | 8–12 |
| 4 Personas and access | 10–15 |
| 5 Agents, plugins, 3D | 8–10 |
| 6 Fleet | 3–4 |
| **Through Stage 6** | **About 46–64** |
| 7 Product readiness | 8–12 or more, only after a go decision |

This is a long project. That is why every stage has to be useful on its own. Stage 0 will tighten these numbers.

## Done means (every stage)

- It works on macOS and Windows.
- The [security](06-security.md) review is updated, and the stage's test scenarios pass.
- The [measurement](05-measurement.md) gates that apply are met.
- It can be uninstalled cleanly.
- The docs match the build.
- It ships as a signed release.

---

## Stage 0: Model and map

**Goal:** settle exactly what a workspace is, and see your workspace through that lens, before writing app code.

**Deliverables:**

- **Workspace model v1:** the spec plus JSON Schemas for every node type, including Domain, Area, Persona, Tool, Surface instances, Fact and View.
- **Facts model:** permanent IDs, fact homes, views, slots and tracked mentions, and live versus pinned.
- **Values model:** standard storage forms and the region-detection order.
- **Agent Skills check:** confirm whether `metadata` may hold lists, then settle the skill frontmatter migration.
- **Surface catalog schema:** merge `surfaces.json` and `wsx scan`'s detection into one shared catalog, verified for each app on Mac and Windows.
- **Unlock and recovery spikes:** Touch ID and Windows Hello unlock from the Tauri app, native passkey PRF on Mac and Windows with a platform passkey and a YubiKey (D70, D71), the domain file passkeys need, and the `age` format for sealed notes.
- **Standards check:** current Agent Skills, `AGENTS.md` and MCP specs, and the frontmatter placement decision.
- **A sandbox snapshot** of your workspace at a pinned commit.
- **The first deep scan.** An agent session follows a written scan protocol, the manual version of the future scan job, on that snapshot. It produces a findings report, a coverage ledger and a **proposed domain and area map** for your review.
- **Measurement v0:** coverage, edge fidelity and routing equivalence, using today's CLIs. Baseline numbers.
- **Refined diagrams** of Create and Import, updated with what the scan teaches.
- **Spikes:**
  - CodeMirror editing your files without changing a byte
  - index speed
  - the 3D graph on the Windows PC
  - the file watcher alongside Obsidian Linter
  - `tool.json` written for five existing tools
- **The repo:** `~/Projects/synapse` with remote `snds/synapse`. These plans move to its `docs/`.
- **Name ledger as the first fact:** the codename's home in a brand file, every place it appears tracked, and neutral `sy` internal identifiers. A check fails on any appearance it doesn't know about. See decisions D37 and D43.

**Exit:**

- You approve model v1 and the domain map.
- Baselines are recorded.
- The spikes are answered.

---

## Stage 1: Core engine and CLI

**Goal:** an engine that understands your workspace as well as today's scripts do, then better. The work breakdown is in [Stage 1 plan](../stage-1/STAGE-1.md).

**Deliverables:**

- Parser and index, with permanent IDs.
- The facts engine: impact review, view and slot updates, the drift check.
- Checks: the core validators ported, the rest wrapped through `tool.json`.
- A router that matches `skill-loadset.py`.
- The tool runner.
- The writer, with proposals.
- The `sy` CLI.

**Exit:**

- On your snapshot, the engine finds every issue today's validators find.
- Load sets match 100% on the request set.
- A full index takes under 3 seconds.

---

## Stage 2: App and tray

**Goal:** see and manage the workspace without asking an agent.

**Deliverables:**

- The tray service and desktop app on Mac and Windows.
- Screens: Home, Library, Domains & skills with the load simulator, Health, Projects, and the 2D graph.
- The file watcher with conformance proposals.
- Notifications.
- The impact review screen, the where-is-this-used panel, and Region and formats settings.
- The Surface installer's detection and a read-only Agent apps screen: what's installed, what each app reads, what's missing.
- App lock with Touch ID and Windows Hello, plus Settings → Security: idle timeout, lock on screen lock and sleep, hidden notification details.
- Optional: the access module's read-only Watch phase, since the tray now exists.

**Exit:**

- Two weeks where you check status in the app rather than asking an agent.
- Obsidian edits round-trip with no corruption.
- Windows parity.

---

## Stage 3: Import, create, measure

**Goal:** bring workspaces in and create new ones, with proof.

**Deliverables:**

- The import pipeline, with the deep scan as an agent job.
- Create (the generator, version 2), with forms and an agent interview.
- Scorecards, with corpus T1–T4 running in CI.
- The Surface installer's writes: one review, then automatic placement, install records, tests and a clean uninstall.
- The fix-back flow to your workspace.

**Exit:**

- Round-tripping your workspace meets every starting gate.
- Each T2 profile produces a workspace that passes all checks and task equivalence.
- `wsx` parity is reached, and project 18 is archived with provenance. **Done 2026-12-30** ([D293](decisions.md#d293)).

---

## Stage 4: Personas and access

**Goal:** the right login and the right tools for each persona, everywhere.

**Deliverables:**

- The access module's phases: Watch → Broker → Gateway ([access/06-phases](access/06-phases.md)).
- Personas and app instances in the model, including duplicate installs.
- Persona-aware placement: each app install gets only its persona's rules and tools.
- Sealed facts (D64): the encrypted persona store, sealed slots and the write guard.
- The Integrations screen.

**Exit:** as in the access phases, plus a duplicate-install setup (two Claude desktop apps, one per persona) routed correctly.

**Plan:** [STAGE-4.md](../stage-4/STAGE-4.md), a draft from 2026-10-19 waiting for Sean's go: 19 items, exit tests A1–A12, decisions D109–D113 proposed. It sizes the stage at about 19 weeks, because personas, sealed facts and the Integrations screen join the access phases.

---

## Stage 5: Agents, plugins, 3D

**Goal:** the agent-enhanced half, and room to extend.

**Deliverables:**

- Agent bridge version 2.
- Sealed notes, opened through the bridge with a named prompt and Touch ID or Hello.
- Agent jobs beyond scanning: optimize with judgment, skill drafting, overlap reconciliation, all on schedules.
- Plugin system version 1.
- The 3D graph.

**Exit:**

- A nightly agent job runs for two weeks with every output arriving as a proposal.
- One plugin of each kind is built.
- The 3D graph meets its performance targets.

---

## Stage 6: Fleet

**Goal:** devices stay in step.

**Deliverables:**

- The access module's fleet phase: hub, linking by QR or short code with a safety phrase, removal, the recovery passkey, the printed recovery key, the optional passphrase backup.
- Optional encrypted sync for workspace files.
- Per-device workspace settings.

**Exit:** as in the access phases.

---

## Stage 7: Product readiness

Only after the go decision. Adds hosted sign-in (SSO and passkeys) for commercial accounts, never tied to unlocking data, and offline license files. See [Commercial path](08-commercial-path.md).

---

## Tracks that run throughout

| Track | What | When |
|---|---|---|
| Measurement | Corpus, scorecards, gates | From Stage 0. Gates tighten each stage. |
| Harnesses ([Stage H](../stage-h/STAGE-H.md)) | Portable definitions of good work: the reading before, the gate after (D115–D123) | H0–H3 beside Stage 4; H4 with Stage 5; H5 with Create and Import. H0 built 2026-10-22. |
| Change evaluator ([plan 16](16-change-evaluator.md)) | Every change to a workspace records a guess and a test; a verdict follows when its window ends (D182–D190) | The workspace's ledger first (built 2026-11-05); the model node with Create and Import; task replay with Stage 5 |
| Security | Threat review and scenarios | Start of every stage |
| Vaultwarden | Deploy, back up, trial, cut over ([access/05-vaultwarden](access/05-vaultwarden.md)) | Any time. Independent of code. |
| Sensitive-data cleanup (D65) | Generalize the files that hold employer or private specifics (56 found by the first scan), move the specifics into the persona store as sealed facts, then decide on history rewriting and repo visibility | **After Stage 3,** once the round trip shows a stable, idempotent workspace. Sean's decision, 2026-10-14. |
| Fix-back | Scanner findings proposed to your workspace. First candidates: make `project-context.md` Active Projects and the project registry generated views of the batons. | From Stage 0's first scan |

## What you'll be asked for

| Stage | Your part |
|---|---|
| 0 | Review the model and the domain map. Decide the frontmatter placement and the name. |
| 2 | Use it daily and say what's missing |
| 3 | Review import proposals for your workspace. Pick the T2 test profiles. |
| 4 | Sign in to accounts and set walls and limits |
| 7 | The commercial go or no-go |

## First steps

1. **You:** read the [big picture](00-big-picture.md) and mark anything that's off.
2. **On your go:** start Stage 0.
   - Create the repo and move the plans.
   - Take the sandbox snapshot.
   - Draft model v1.
   - Run the first deep scan for you to review.
