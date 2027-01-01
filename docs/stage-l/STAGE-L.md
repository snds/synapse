# Stage L: the four layers

**Goal:** build [plan 18](../plan/18-workspace-layers.md). Synapse becomes a manager for anyone's
workspace, made of four layers (Sources, Workspace, Coordination, Onboarding) with an agent spine
running through all of them. That includes full cross-device sync and a phone surface.

**Status:** **started 2026-11-16.** Sean signed off the Stage L designs on 2026-11-16 (XD), so L0 is under way. Sean approved plan 18 in full on 2026-11-16
(D232–D267). Before any engineering starts, every screen is designed in Figma ([DESIGN-L.md](DESIGN-L.md),
Sean, 2026-11-16: "I want to see a full set of Figma designs before we move into engineering").
Progress is tracked on the [Synapse status page](https://claude.ai/artifact/Hi7e7nZvP19sL2DwW94JBp#stage-l).

**Why a lettered stage:** Stage L runs across the numbered stages. It pulls Stage 5's agent bridge
forward into L1 and Stage 4's Fleet pieces into L5 (D251, D254). Its phase IDs (L0–L7) come from
plan 18 §11.

**TL;DR:**

- **Eight phases, L0 to L7.**
  - L0, the model and contract, comes first.
  - L1, the spine, comes next: the scoped chat, Synapse's harness, the MCP tools and proposals.
  - L2 (Sources) and L3 (Directions) then run side by side (D255).
  - L4 (Harnesses) needs L3. L5 (Coordination and sync) needs L2 and L3. L6 (Onboarding) needs L2
    and L5.
  - L7 (Growth) needs L3 and can start early.
- **Each phase has numbered items** (`L2.4`) and exit tests (`X5`). Each item names its crate or
  folder, what it depends on, and its size in focused days. The status page links each one as
  `#l2-4` or `#test-x5`.
- **Design comes first.** Design track D1–D9 (in [DESIGN-L.md](DESIGN-L.md)) has to be signed off
  before L1's first app item starts. Engine items in L0 that have no screen may start once Sean says
  go.
- **About 40 to 46 focused weeks in all,** with two agent lanes from L2 onward. This replaces
  plan 18 §11's rough per-phase figures with item sums.

## What earlier stages already give

| Piece | Where | Used by |
|---|---|---|
| The index, frontmatter in two dialects, and the router with load chains | `sy-index`, `sy-route` (Stage 1) | L0.3, L3.2, L3.4 |
| The checks, their ids and fixes; the tool runner | `sy-check` (Stages 1–2) | L3.6, L6.8, L7.2 |
| Proposals: review, accept, undo; review context (plan 12) | `sy-write`, `sy-service` | L1.5, L2.4, L3.7 |
| The change evaluator: guess, test, window, verdict (plan 16) | `sy-check`, `sy changes` | L1.5, L2.5, L3.8, L7.1 |
| The harness model, resolver, gate and compiler (Stage H, plans 09–10) | `sy-harness`, `harnesses/` | L1.4, L4.* |
| The session registry, claims and collision scoring (plan 13, W0–W2) | `sy-session` | L5.1, L5.4–L5.7 |
| The Surface installer: marked blocks, records, byte-exact uninstall | `sy-surface` (Stage 3) | L0.5, L5.2, L6.1 |
| Create, Import, scorecards; corpus T1–T4 | `sy-plan`, `templates/create`, `corpus/` (Stage 3) | L6.* |
| The app shell, tray and updater | `app/`, `app/src-tauri/` (Stage 2) | every screen item |
| The Unicron design system and Synapse's 2026-11 look | Unicron, plan 17 | Design track, every screen item |

## Exit tests

These come from plan 18 §11 and were approved with it. The status page lists each as `#test-x1` and
so on.

| # | Test | Phase |
|---|---|---|
| X1 | Sean's workspace and the ten T2 workspaces parse under the dialect layer, losing nothing against today's index · passed 2026-11-16 ([dialects.md](../model/dialects.md#parity-exit-test-x1-item-l04)) | L0 |
| X2 | The generated contract section adds at most 300 tokens to session start · passed 2026-11-16 ([session-start.md](../model/session-start.md#the-budget-exit-test-x2)) | L0 |
| X3 | On 20 planted requests, every write arrives as a proposal with review context and an evaluator record · passed 2026-11-16 | L1 |
| X4 | A destructive tool never runs without asking · passed 2026-11-16 | L1 |
| X5 | On three planted, overlapping skill repos, overlap finds at least 90% of planted duplicates, with no more than 10% false clusters · passed 2026-11-16 | L2 |
| X6 | Adopting an item and then reverting it restores the exact bytes · passed 2026-11-16 ([adopt.md](../model/adopt.md#exact-revert-x6), item L2.4); whole tree, folders too, and one revert among several, 2026-11-16 ([provenance.md](../model/provenance.md#exact-revert-x6), item L2.6) | L2 |
| X7 | A skill with hidden Unicode is stopped at the adopt gate · passed 2026-11-16 ([adopt.md](../model/adopt.md#hidden-text-ls4-x7), item L2.4) | L2 |
| X8 | After a file moves, every stale direction fails its check within one parse · passed 2026-11-16 | L3 |
| X9 | The routing suite passes on directions in both dialects · passed 2026-11-16 | L3 |
| X10 | A cold agent reaches the right file from `directions` in fewer tokens than from today's route files · passed 2026-11-16 | L3 |
| X11 | Every harness in Sean's workspace draws with no hand layout · passed 2026-11-16 | L4 |
| X12 | A planted PreToolUse block shows at the right gate in the last-run view · passed 2026-11-16 ([last-run.md](../model/last-run.md#exit-test-x12), item L4.4) | L4 |
| X13 | Two live sessions on different apps, about to edit one skill: the lower-scored one is paused (enforced) or warned (advised), as its app allows · passed 2026-11-16 | L5 |
| X14 | A killed session's lease expires on time · passed 2026-11-16 | L5 |
| X15 | With the relay down, claims survive through git · passed 2026-11-16 | L5 |
| X15a | A phone pairs and shows live sessions in 10 steps or fewer, with no server and no password manager; later opens take one biometric touch · built; needs Sean's device check | L5d |
| X15b | A replayed or expired pairing QR is refused; a removed device's leases are refused by epoch · passed 2026-11-16 | L5 |
| X15c | Nothing on plan 18 §6.5's "never in the clear" list crosses the relay unencrypted (checked by capturing relay traffic) · passed 2026-11-16 | L5 |
| X15d | A novice installs the home-server container from the Unraid or TrueNAS template and links it from the desktop without editing a config file · passed 2026-11-18 on Unraid, after fixes the check found: the relay's port is 18787 (Readarr uses 8787, #218), Devices in the sidebar (#219), linking by itself and the home server in Devices (#220), the Local Network permission (#222, #223, #226). The template was saved from Unraid's terminal; Community Apps needs a public repo, and TrueNAS is untried | L5 |
| X15e | **Re-scoped 2026-11-20** (Sean's rule: each self-hosted product updates itself through its own service app). The shared engine (snds/app-updates `server-engine`) updates Warpcore to a new signed release through Warpcore's service app (`warpcore-server`), downloaded ahead of time, by hand and automatically, rolls it back, refuses bad releases and pulls only by digest; Synapse's Home server view shows Warpcore's status from it. Offline: engine `tests/x15e.rs`, `tests/ahead.rs`; relay `tests/x15e_views.rs`. The real-server run follows | L5 |
| X15f | A wiped phone and laptop get the workspace back from the printed recovery kit alone · built; needs Sean's device check | L5d |
| X16 | A first-time run reaches the baseline in 15 minutes or less of the user's time · built; needs Sean's device check | L6 |
| X17 | Importing T1c promotes only live items; dead ones stay archived with provenance · passed 2026-11-16 on a fixture in T1c's shape ([holding-area.md](../model/holding-area.md#exit-test-x17), item L6.9) | L6 |
| X18 | Every generated workspace passes all checks, including `seed.provenance`, and no bundled item lacks a licence that allows use · passed 2026-11-17 for all nine personas (L6.8) | L6 |
| X19 | Over two weeks of real use, at least one "make this a skill" proposal is accepted and holds · built; needs two weeks of real use (L7.5) | L7 |
| X20 | After the hub crate is split, the coordination crate builds and runs on its own, and X13, X14 and X15 still pass unchanged | L8 |
| X21 | Warpcore's server reads scoped context with line citations through brain API v2, signed with its device key; an unsigned or wrong-scope call is refused | L8 |
| X22 | A proposal made through the API shows its diff, applies, and undoes back to the exact bytes | L8 |
| X23 | An event subscriber that disconnects resumes from its cursor with no missed and no repeated event | L8 |
| X24 | With Synapse.app closed the service still answers Warpcore; while it is locked, Warpcore's unlock request asks the person once, naming the device that asked | L8 |
| X25 | 05-measurement names a critical journey, release blockers, and permission and accessibility checks, and the doc-pack gate's testing checks pass · passed 2026-11-22 ([05-measurement.md](../plan/05-measurement.md#critical-journey), item L8.12): the testing debt is paid and the gate has no testing WARN; its G4 line lists the seven blockers as open, which is correct until a release | L8 |
| XD | Every screen in [DESIGN-L.md](DESIGN-L.md) has a signed-off design in both themes before its build item starts · signed off 2026-11-16 | Design |

## Work items

Sizes are focused days with agent help. "Design" names the screens in [DESIGN-L.md](DESIGN-L.md)
that an item builds.

### L0 · Model and contract

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L0.1 | **Stage start:** this plan, the threat review (`security-review.md`), the tracker | docs | — | — | 1 |
| L0.2 | **Schemas:** `source`, `lock-entry`, `overlap`, `summary`, `direction`, `notice`, `session-rule`, `lease`, `dialect`; the `origin` field on `change-effect` | `schemas/v1`, `docs/model` | L0.1 | — | 3 |
| L0.3 | **Dialect layer:** an adapter trait in the index. Ships three dialects: layered (context, projects, knowledge), PARA and Zettelkasten, plus a neutral fallback | `sy-index`, `sy-model` | L0.2 | — | 6 |
| L0.4 | **Parity:** the T1c and T2 corpus through the dialect layer against today's index (X1) | `scripts/`, CI | L0.3 | — | 2 |
| L0.5 | **The contract section and notice block:** a generated, marked `AGENTS.md` section and a session-start block, kept within its token budget (X2) | `sy-surface`, `sy-write` | L0.2 | SY-11 | 3 |
| L0.6 | **`sources.lock`:** its format, reader and writer, plus a migration from today's settings | `sy-model`, `sy-write` | L0.2 | — | 2 |

### L1 · The spine

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L1.1 | **The MCP tool surface v2:** 12 tools or fewer, each tagged read-only, creates or destructive (D249) | `sy-service` (MCP), `rmcp` | L0.2 | — | 4 |
| L1.2 | **The agent bridge:** connect Claude Code headless, the Agent SDK, Codex CLI, Ollama and any MCP client, each on its own account (moved from Stage 5) | `sy-service`, `app/src-tauri` | L1.1 | SY-90, SY-91 | 6 |
| L1.3 | **Chat scoped to an item:** the context packer (the item plus its directions) and the chat panel on every screen | `app/`, `sy-service` | L1.2, L3.4 (stub first) | SY-02, SY-03 | 6 |
| L1.4 | **Synapse's own harness:** what it reads before acting, the tighten-only policy chain, the six gates | `harnesses/synapse`, `sy-harness` | L1.1 | — | 4 |
| L1.5 | **Every write as a proposal:** with review context and an evaluator record (X3) | `sy-write`, `sy-check` | L1.4 | SY-04 | 3 |
| L1.6 | **The destructive-tool guard** (X4) | `sy-service` | L1.1 | SY-05 | 1 |
| L1.7 | **"Gather what I already know":** local research that drafts a note or skill through the compiler | `sy-harness` (compiler), `sy-service` | L1.3 | SY-03 | 3 |

### L2 · Sources (side by side with L3)

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L2.1 | **Connectors:** git repo, skills.sh, Claude plugin marketplace, `apm.yml`, the MCP registry, a local folder | `sy-source` (new) | L0.6 | SY-21 | 8 |
| L2.2 | **Switches as tags; order of preference** per kind and per cluster | `sy-source`, `sy-index` | L2.1 | SY-22, SY-23 | 4 |
| L2.3 | **Mute and listener:** a schedule, change detection by commit, hash and diff; the inbox | `sy-source`, `sy-service` | L2.1 | SY-25 | 4 |
| L2.4 | **The adopt gate:** preview, hidden-Unicode and skill scans, hook and MCP consent, licence check, placement, pin, ledger (X7) | `sy-source`, `sy-write` | L2.1, L1.5 | SY-26 | 6 |
| L2.5 | **Lockfile and drift audit:** rebuild in a scratch folder, diff, send to the evaluator | `sy-source`, `sy-check` | L2.4 | SY-22 | 3 |
| L2.6 | **Provenance stamps and exact revert** (X6) | `sy-write` | L2.4 | SY-26 | 2 |
| L2.7 | **The overlap detector:** five signals, clustering, ranking, four recommendations, conflicting rules; the planted corpus (X5) | `sy-overlap` (new), `corpus/overlap` | L2.2 | SY-24 | 8 |
| L2.8 | **Combine through chat:** a merged draft that quotes what it took from each source | `sy-overlap`, L1.3 | L2.7 | SY-24 | 3 |
| L2.9 | **The Sources place** (D247) | `app/` | L2.1–L2.8 | SY-20 to SY-26 | 6 |

### L3 · Directions and organising (side by side with L2)

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L3.1 | **The watcher:** re-parse only what changed | `sy-service`, `sy-index` | L0.3 | — | 4 |
| L3.2 | **One index over every source,** tagged with source, switch state and rank | `sy-index` | L3.1, L2.2 | SY-30 | 4 |
| L3.3 | **Summaries:** L0 lines and L1 overviews, one generated file per folder (D250), with a hash check | `sy-direct` (new) | L3.2, L1.2 | SY-32 | 5 |
| L3.4 | **`directions(item)` and the route files,** with a hash per step (X8) | `sy-direct`, `sy-route` | L3.3 | SY-31 | 4 |
| L3.5 | **Routing suite across dialects** (X9) and the token test (X10) | `sy routing`, `scripts/` | L3.4 | — | 3 |
| L3.6 | **Organising checks on projects:** baton size, wrong layer, dead link, missing next action | `sy-check` | L3.2 | SY-33, SY-50 | 3 |
| L3.7 | **Course corrections:** a fix, a notice, updated directions, and the name of the rule it serves (D245) | `sy-write`, `sy-direct` | L3.6, L1.5 | SY-11, SY-51 | 4 |
| L3.8 | **Session rules** with budget, scope and end date; retired by the evaluator | `sy-surface`, `sy-check` | L0.5 | SY-54 | 3 |
| L3.9 | **Owner-only decisions go to asks** | `sy-plan` | L3.6 | SY-33 | 1 |
| L3.10 | **The Workspace place:** structure by kind, items, projects | `app/` | L3.2–L3.9 | SY-30 to SY-33 | 6 |

### L4 · Harnesses

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L4.1 | **The catalog:** what each harness controls, gates and supports, grouped by kind | `app/`, `sy-harness` | L3.2 | SY-40 | 3 |
| L4.2 | **Graph derivation:** nodes, typed ports and edges from the harness model | `sy-harness` | L4.1 | SY-41 | 4 |
| L4.3 | **The diagram:** Svelte Flow with ELK layout, groups and a minimap (X11) | `app/` | L4.2 | SY-41 | 6 |
| L4.4 | **The last-run view:** from the hook event stream, with replay (X12) | `app/`, `sy-hub` | L4.3, L5.8 | SY-42 | 5 |
| L4.5 | **Gates as pause points:** the pulse, the stop, the detail, fix or override | `app/` | L4.4 | SY-43 | 3 |
| L4.6 | **Create, edit and retire** through chat or a form, using the compiler | `app/`, `sy-harness` | L4.1, L1.3 | SY-44 | 4 |
| L4.7 | **The node side panel** with "ask about this" | `app/` | L4.3 | SY-41 | 2 |

### L5 · Coordination and sync

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L5.1 | **`sy-hub`:** the registry from `sy-session`, SQLite live state, the git ledger | `sy-hub` (from `sy-session`) | L0.2 | — | 5 |
| L5.2 | **`sy setup <surface>`** for Claude Code, Codex and Cursor, plus `prime` | `sy-surface`, `sy` | L5.1 | SY-91 | 5 |
| L5.3 | **Log watching** for apps with no hooks: identity, paths and timings only | `sy-hub` | L5.1 | — | 3 |
| L5.4 | **Leases:** durations, margins, a fencing counter, the contested state (X14) | `sy-hub` | L5.1 | SY-61 | 4 |
| L5.5 | **Claims on context items** (D238) | `sy-hub`, `sy-index` | L5.4, L3.2 | SY-61 | 2 |
| L5.6 | **Scoring and pausing:** enforced or advised per app (D266); the pre-commit guard (X13) | `sy-hub`, `sy-surface` | L5.4 | SY-62 | 5 |
| L5.7 | **Handoffs and the family tree** | `sy-hub`, `sy-write` | L5.1 | SY-63, SY-64 | 4 |
| L5.8 | **The event stream:** a signed, per-device log | `sy-hub` | L5.1 | — | 4 |
| L5.9 | **The transport:** LAN or Tailscale, then iroh, then the relay | `sy-hub` | L5.8 | SY-71 | 6 |
| L5.10 | **The relay:** encrypted store-and-forward, Web Push, the git bundle store (D256, D257) | `relay/` (new) | L5.9 | — | 8 |
| L5.11 | **The home-server container:** one image, Unraid and TrueNAS templates, compose. Through a zero-trust tunnel the relay acts as a beacon the app finds; linking is seamless: a background sign-in with the device's private key, with no step for the person; a QR scan from a trusted device appears only when security requires it (D270). Settings chooses the paid relay or a self-hosted one (X15d) | `relay/`, `deploy/` | L5.10 | SY-72 | 5 |
| L5.12 | **The update helper for server apps,** with rollback (U5, X15e). Since 2026-11-20 it updates only Synapse's own server parts; other products' service apps are shown read-only (`relay/updates/views.rs`) | `relay/updates` | L5.11 | SY-72 | 5 |
| L5.13 | **Pairing:** QR, key exchange, safety phrase, scoped keys, typed-code fallback, new-device alert and undo (X15b) | `sy-hub`, `pwa/` | L5.9 | SY-73, SY-P1, SY-P2 | 6 |
| L5.14 | **The phone web app:** sessions, approvals, push, passkey unlock (X15a) | `pwa/` (new) | L5.13 | SY-P3 to SY-P7 | 10 |
| L5.15 | **The recovery kit for everyone,** and restore (D259, X15f) | `sy-hub`, `app/` | L5.13 | SY-74, SY-P8 | 4 |
| L5.16 | **The fallback sign-in page:** single sign-on, QR from a paired device, kit upload (D260) | `pwa/`, `relay/` | L5.14, L5.15 | SY-P9 | 5 |
| L5.17 | **Password-manager hand-offs:** Lockdown over a local channel (keeps the kit, second approval); saving through `op` or `bw` | `app/src-tauri` | L5.15 | SY-74 | 4 |
| L5.18 | **Device removal:** revoke, rotate, re-wrap | `sy-hub` | L5.13 | SY-70 | 3 |
| L5.19 | **The Coordination and Devices places;** the sync security review (X15c) | `app/`, `docs/stage-l/security-review.md` | L5.1–L5.18 | SY-60 to SY-74 | 8 |

### L5d · Device checks

Split out of L5 on 2026-11-21 (Sean: "Split out device checks"). Every L5 item is built and its
other exit tests pass; these two wait only on Sean's devices. L4.4 (needs L5.8) and L6.1 (needs
L5.2) depended on done items, so L4 and L6 running beside L5 was intended. Coordination no longer
waits for these: both test parts that are being dropped, and one check of Warpcore's phone app replaces them
([D298](../plan/decisions.md#d298)).

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L5d.1 | **Phone pairing on a real iPhone:** 10 steps or fewer, no server, no password manager; later opens take one biometric touch (X15a) | Sean's devices | L5.14 | SY-P1 to SY-P7 | — |
| L5d.2 | **The recovery kit on wiped devices:** a phone and a laptop get the workspace back from the printed kit alone (X15f) | Sean's devices | L5.15 | SY-74, SY-P8 | — |

### L6 · Onboarding

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L6.1 | **Detect agent apps and wire them** | `sy-surface` | L5.2 | SY-81 | 2 |
| L6.2 | **The interview engine:** a recommended script with limited expansion, a 15-minute budget, a tailored setup with no persona pick (D263, X16) | `sy-plan`, `app/` | L1.3, L6.4 | SY-82, SY-84 | 8 |
| L6.3 | **Public-work research with safeguards:** given links only, keep or reject each result, cited (D265) | `sy-plan` | L6.2 | SY-83 | 3 |
| L6.4 | **The starter-persona catalog:** nine personas, pre-indexed at build, licences checked (D253, D261) | `catalog/`, `sy-source` | L2.1 | SY-85 | 6 |
| L6.5 | **Synapse's defaults** for the gaps in plan 18a §4, written fresh (D252) | `templates/defaults` | L6.4 | — | 5 |
| L6.6 | **Skip to a persona, or a blank workspace** | `app/`, `sy-plan` | L6.4 | SY-80, SY-85, SY-86 | 2 |
| L6.7 | **Preview and write** | `app/`, `sy-write` | L6.2 | SY-87, SY-88 | 3 |
| L6.8 | **The `seed.provenance` check** (X18) | `sy-check` | L6.5 | — | 2 |
| L6.9 | **Import through the holding area:** live/dead evidence, batch promotion, layout mapping (X17) | `sy-plan`, `sy-source` | L2.4, L0.3 | SY-100 to SY-104 | 8 |
| L6.10 | **The clean-up scan** (D264) | `sy-check`, `app/` | L6.9 | SY-53 | 3 |
| L6.11 | **Designs for local models and agents up front** (D273): the once-asked offer of the writing model; its download and removal notices; the not-enough-resources case offering to set up agent apps instead; and the "set up your agents" step in the first-time run when a workspace isn't imported. Drawn in the Stage L Figma file with Unicron's library parts · signed off by Sean 2026-11-20 | Figma | L6.2 | SY-82, SY-89, SY-92 to SY-95 (new) | 3 |
| L6.12 | **Build the local models** (D273): the bundled matching model in the interview and for overlap; the opt-in writing model through llama.cpp, pinned by SHA-256, removed by itself; the writer order (local, then a connected agent app with its own sign-in, then matching only; D274); the agents-up-front step (its connect screens follow L6.13). Tested with the model present and absent on macOS, Windows and Linux | `sy-plan`, `sy-overlap`, `sy-service`, `app/` | L6.11 | SY-82, SY-89, SY-92 to SY-95 | 8 |
| L6.13 | **Designs: the connection path for each agent app that needs a sign-in** (D274): for Claude Code, Codex, Cursor's CLI and the other apps that can write, every step from finding the app to a working connection: the app's own sign-in, the check that it works, what it will be used for, and where answers go. Drawn in the Stage L Figma file with Unicron's parts, for Sean's sign-off, before the connect screens are built | Figma | L6.11 | SY-93, SY-94, SY-96 to SY-99, SY-105 to SY-107 (new; drawn on page `08b Agent sign-in paths` and signed off by Sean 2026-11-20) | 3 |

### L7 · Growth

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L7.1 | **Propose → apply → archive** for rules, skills and harnesses | `sy-write`, `sy-check` | L1.5 | SY-52 | 3 |
| L7.2 | **Scheduled lint; live alerts or a weekly digest** (D267) | `sy-service`, `app/` | L3.6 | SY-50, SY-55 | 3 |
| L7.3 | **"Make this a skill"** from the route log and the change ledger | `sy-check` | L7.1 | SY-52 | 4 |
| L7.4 | **Validity dates and "contradicts" links** | `sy-model`, `sy-overlap` | L2.7 | SY-31 | 2 |
| L7.5 | **The two-week trial** (X19) | — | L7.1–L7.4 | — | — |

### L8 · Brain and coordinator split

Added 2026-11-21 from Warpcore's agent-surfaces teardown and Sean's answers to it
([D277](../plan/decisions.md#d277); Warpcore [D14](https://github.com/snds/warpcore/blob/claude/warpcore-agent-chat-analysis-1219f8/DECISIONS.md#d14), [D15](https://github.com/snds/warpcore/blob/claude/warpcore-agent-chat-analysis-1219f8/DECISIONS.md#d15),
[D16](https://github.com/snds/warpcore/blob/claude/warpcore-agent-chat-analysis-1219f8/DECISIONS.md#d16)). Synapse stays its own product: the brain, its management app and tray
service, its upkeep and health checks. Warpcore takes over coordination. The work here makes the
brain a clean, versioned service Warpcore and other chat apps can call, splits the coordination
code out so Warpcore can own it, and plans the testing debt the doc-pack adoption found. Warpcore's
plan depends on these ids ([IMPLEMENTATION_PLAN.md](https://github.com/snds/warpcore/blob/claude/warpcore-agent-chat-analysis-1219f8/IMPLEMENTATION_PLAN.md)). Threat review
first: [security-review.md](security-review.md#phase-l8-threats-2026-11-21) LS22–LS29. Every
screen changed here is designed in Figma before its build item (Sean's rule, 2026-11-16).

Changed 2026-12-31 ([D298](../plan/decisions.md#d298)): Warpcore takes none of the coordination code, so L8.1 only
separates what Synapse keeps, and X20's "builds and runs on its own" applies to the kept part. L8.8 is dropped with
Warpcore's lock table.

| # | Item | Where | Depends on | Design | Days |
|---|---|---|---|---|---|
| L8.0 | **Phase start:** this table, the exit tests X20–X25, the threat review lines LS22–LS29 | `docs/stage-l/` | — | — | 1 |
| L8.1 | **Separate what Synapse keeps in `sy-hub`** (homes, asks and their copies, order, work, seen marks, the record of check runs) from the coordination code that will be removed, with nothing changing on screen (X20) · built 2026-12-31: what's kept is in `src/kept/` and a test stops it using the rest; making it a package of its own goes with the first removal | `crates/sy-hub` | L8.0 | — | 8 |
| L8.2 | **Brain API v2:** versioned, on the local socket and the remote transport, signed by device keys; `hello` reports the version (X21) | `sy-service` | L8.1 | — | 6 |
| L8.3 | **Scoped context with line citations:** a request names a project, a set of items or none; the answer cites file and line (X21) | `sy-service`, `sy-route` | L8.2 | — | 4 |
| L8.4 | **Stable project-home ids** that Warpcore projects can root on | `sy-hub` (brain), `sy-model` | L8.1 | — | 2 |
| L8.5 | **Proposals over the API:** create, show the diff, apply, undo (X22) | `sy-service`, `sy-write` | L8.2 | — | 3 |
| L8.6 | **Events with a cursor:** baton changed, proposal applied, notice raised; resume from a cursor (X23) | `sy-service` | L8.2 | — | 3 |
| L8.7 | **The service runs without the window,** and Warpcore can ask it to unlock; the guard accepts Warpcore's shell as a caller (X24) | `sy-service`, `sy-os` | L8.2 | SY-10 | 3 |
| L8.8 | Dropped 2026-12-31 (D298). **Naming context items for claims:** a stable id per skill, baton, decision and rule that Warpcore's lock table uses (Warpcore D16) | `sy-index`, `sy-service` | L8.2 | — | 2 |
| L8.9 | **Project links and per-project memory scope** in the project homes: link types, what crosses, default or project-only memory | `sy-model`, `sy-service` | L8.4 | SY-20 | 4 |
| L8.10 | **Retire the Coordination and Devices places** once Warpcore passes each part's check in [the plan](https://claude.ai/artifact/DWgH5shH32sbsu2ZXrLbi7) (D298); the brain screens stay | `app/` | L8.1 | SY-60 to SY-74 | 3 |
| L8.11 | **sy-access registration that survives rebuilds,** and a Linear app token next to the personal one, for Warpcore's Linear mirror | `sy-access` | — | — | 3 |
| L8.12 | **Warpcore's Linear mirror route:** five named calls (`ensure_issue`, `open_session`, `activity`, `plan`, `status`) made by the access process with the app token, only on issues the mirror filed; carried by `sy linear-mirror`, the service's `linear.*` methods and, when turned on, `POST /v1/linear/<call>` ([linear-app-token.md](linear-app-token.md#the-mirror-route-l812)) | `sy-access`, `sy`, `sy-service` | L8.11 | — | 2 |
| L8.12 | **Testing debt, planned not built:** 05-measurement gains a critical journey, release blockers, and permission and accessibility checks (X25) | `docs/plan/05-measurement.md` | L8.0 | — | 2 |
| L8.13 | **Shared words:** Synapse.app's screens use the same user words as Warpcore (Project, Ask, Waiting on you, Done) where they mean the same thing | `app/`, glossary | L8.0 | SY-01 | 2 |
| L8.14 | **Obsidian side by side:** an allow-list of read-mostly Obsidian CLI commands; Copilot Agent Mode either retired or pointed at Synapse's MCP | `sy-surface` | L8.0 | — | 2 |

### Design track

| # | Item | Depends on | Days |
|---|---|---|---|
| D1 | **Unicron published as a library** so the new design file uses its real components (needs Sean) | — | — |
| D2 | **The design plan:** screen inventory, journeys mapped to screens, component gaps ([DESIGN-L.md](DESIGN-L.md)) | — | 1 |
| D3 | **Component gaps designed** in Unicron and republished (DESIGN-L §4) | D1, D2 | 4 |
| D4 | **The desktop shell, chat panel and proposal review** (SY-01 to SY-05, SY-10, SY-11) | D3 | 2 |
| D5 | **Sources, Workspace, Harnesses** (SY-20 to SY-44) | D4 | 4 |
| D6 | **Checks and growth, Coordination, Devices** (SY-50 to SY-74) | D4 | 4 |
| D7 | **Onboarding and import** (SY-80 to SY-104) | D4 | 3 |
| D8 | **The phone web app** (SY-P1 to SY-P9) | D3 | 2 |
| D9 | **Both themes, every state, a design QA pass, Sean's sign-off** (XD) · done 2026-11-16 | D4–D8 | 2 |

## Threats

Plan 18 §12 lists T1 to T12. This stage adds four that come from building it:

| # | Threat | What we do |
|---|---|---|
| T13 | **L5 is the long pole** (about 11 weeks). Sync, the relay and the phone could hold up everything else | L5.10–L5.17 run as their own lane after L5.9. L6 needs only L5.2 |
| T14 | **Designs drift from the build** | Each item names its screens. A screen changes in Figma first, then in code. XD is checked again at each phase's end |
| T15 | **A component gap gets built in the app, not in Unicron** | D3 puts every gap in Unicron first (DESIGN-L §4). App code imports, never forks |
| T16 | **The agent bridge (L1.2) depends on each vendor's CLI flags** | One adapter per agent app, each with fixture tests, as in plan 18 T8 |
