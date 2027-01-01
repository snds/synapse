# Project context digest

<!-- Step zero (gate C0). `design-harness.py context <project>` fills "Sources found" and leaves
the rest for the agent. Every claim below ends with its source in brackets, such as
[README.md#L12] or [workspace 07-projects/foo/SESSION-STATE.md]. A claim with no source fails
C0-DIGEST. Write "none found" rather than guess. -->

## Purpose

- Synapse is a desktop app and tray service for Mac and Windows that makes an AI workspace visible and manageable [README.md#synapse].
- It keeps the workspace in the right shape for agents: it shows it, runs health checks with no agent needed, offers the best path to skills, tools and context, and generates harnesses and tools [PROJECT.md#problem--audience].
- Since D277 it is the workspace's manager; coordination moves to Warpcore [docs/plan/decisions.md#d277].

## Users and roles

- Three personas, from the most common: P1 newcomer, P2 practitioner (Sean today), P3 expert [docs/personas.md].
- The first view is for P1 and P2; P3's detail sits one step away [docs/personas.md#how-to-use-this].
- Roles in the model: ROLE-newcomer, ROLE-practitioner, ROLE-expert [design/model/roles.yaml].

## Jobs

- Seven journeys, J1 to J7: first workspace, blank workspace, connect a skills repo, make a harness, a multi-agent day, import a seasoned workspace, keeping it healthy [docs/plan/18b-journeys.md].
- The people in the journeys are types of user, never real people; the journeys are synthetic [docs/plan/18b-journeys.md].
- Adopted as JOB-01 to JOB-06; J5 (multi-agent day) is Warpcore's job since D277 [design/model/jobs.yaml].
- JOB-07 (see and make your own skills) was added on 2027-01-01 from J2 and J7; Sean hasn't confirmed it [design/model/jobs.yaml].

## Constraints

- Plain files are the store; agents, editors and Obsidian read the same files [README.md#synapse].
- Accessibility gate: WCAG 2.2 A and AA, with APCA Bronze for text contrast [app/scripts/a11y.mjs].
- Sean's workspace snapshot is never stored in this repo [README.md#where-things-are].

## Decisions

- D277: Synapse stays a management app and tray service; coordination, devices and pairing move to Warpcore after Stage L's device checks [docs/plan/decisions.md#d277].
- D278: personas were dropped; their page stays reachable while workspaces take over in Settings [app/src/shell/nav.ts].

## In flight

- Stage 2 (app and tray) is built except signing and hardware-dependent parts [README.md#synapse].
- Phase L8 splits brain and coordinator [PROJECT.md#knowns--unknowns].

## Conflicts

- The sidebar still shows Devices, and Coordination and History sit under Projects, though D277 moves coordination and devices to Warpcore [app/src/shell/nav.ts; docs/plan/decisions.md#d277].
- README.md says "Personas. It keeps each persona's accounts and tools apart", while D278 dropped personas [README.md#synapse; app/src/shell/nav.ts].

## Sources found

### Repo docs

- `README.md`: _Codename. The public name will change after a trademark check (decisions D37 and D43)._
- `docs/remote-context.md`: Remote context
- `docs/updates.md`: Updates and releases
- `docs/personas.md`: title: Synapse — Who it's for
- `docs/stage-h/STAGE-H.md`: Stage H: Harnesses
- `docs/stage-h/ci-recipe.md`: The harness gate in CI
- `docs/stage-h/security-review.md`: Stage H security review (H2 and H3: the gate and its surfaces)
- `docs/stage-4/secure-storage-mac.md`: Secure storage on the Mac: the first run
- `docs/stage-4/STAGE-4.md`: Stage 4: Personas and access
- `docs/stage-4/security-review.md`: Stage 4 security review (stage start)
- `docs/model/pairing.md`: Pairing
- `docs/model/hub.md`: The hub: live state and the git ledger
- `docs/model/starter-defaults.md`: The starter defaults
- `docs/model/node-panel.md`: The diagram's side column
- `docs/model/recovery-kit.md`: The recovery kit
- `docs/model/logwatch.md`: Log watching
- `docs/model/handoffs.md`: Handoffs and the family tree
- `docs/model/holding-area.md`: Import through the holding area
- `docs/model/cleanup.md`: The clean-up scan
- `docs/model/starter-pick.md`: Skip to a persona, or a blank workspace
- `docs/model/README.md`: Workspace model
- `docs/model/session-rules.md`: Session rules over their life
- `docs/model/preview-write.md`: Preview and write
- `docs/model/events.md`: The event stream
- `docs/model/relay.md`: The relay
- `docs/model/dialects.md`: The dialect layer
- `docs/model/summaries.md`: Summaries
- `docs/model/claims.md`: Claims on context items
- `docs/model/watcher.md`: The watcher
- `docs/model/phone.md`: The phone
- `docs/model/model-v1.md`: Workspace model v1
- `docs/model/connectors.md`: Connectors
- `docs/model/combine.md`: Combine
- `docs/model/transport.md`: The transport
- `docs/model/sign-in.md`: The fallback sign-in page
- `docs/model/interview.md`: The interview
- `docs/model/adopt.md`: The adopt gate
- `docs/model/server-updates.md`: The update helper for server apps
- `docs/model/device-removal.md`: Device removal
- `docs/model/listener.md`: Mute and the listener
- `docs/model/app-setup.md`: Wiring agent apps: `sy setup <app>` and `sy prime`
- `docs/model/overlap.md`: Overlap
- `docs/model/directions.md`: Directions
- `docs/model/password-managers.md`: Password managers
- `docs/model/leases.md`: Leases
- `docs/model/starter-catalog.md`: The starter-persona catalog
- `docs/model/routing-directions.md`: The routing suite on directions
- `docs/model/sources-lock.md`: sources.lock
- `docs/model/switches.md`: Switches and the order of preference
- `docs/model/scoring.md`: Scoring and pausing
- `docs/model/provenance.md`: Provenance and revert
- `docs/model/detect-and-wire.md`: Detecting agent apps and wiring them: `sy setup detected`
- `docs/model/last-run.md`: The last-run view
- `docs/model/seed-provenance.md`: Seed provenance
- `docs/model/one-index.md`: One index over every source
- `docs/model/drift.md`: The drift audit
- `docs/model/research.md`: Research my public work
- `docs/model/harness-catalog.md`: The harness catalog
- `docs/model/validity.md`: Validity dates and "contradicts" links
- `docs/model/harness-graph.md`: The harness graph

### Agent-stored context

- `AGENTS.md`: AGENTS.md — Synapse
- `corpus/import/t1c-shape/workspace/07-projects/01-demo/SESSION-STATE.md`: Demo project
- `corpus/t3/seeded/07-projects/01-demo/SESSION-STATE.md`: Demo
- `corpus/t4/wsx-flat/projects/blog/SESSION-STATE.md`: SESSION-STATE — Blog

### Design sources

- `design/assumptions.yaml`: Named guesses (UR-03, UR-04, UR-14 to UR-16). Rows 3-5 of PROJECT.md's Knowns & unknowns, plus the
- `design/figma-kit/README.md`: Synapse Stage L — Figma screen kit and brief
- `design/figma-kit/kit.js`: // Synapse Stage L Figma kit — paste this prelude at the top of every use_figma call on the design f
- `design/flows/FLOW-01.yaml`: J1 First workspace (docs/plan/18b-journeys.md#j1-first-workspace), the steps inside Synapse.
- `design/flows/FLOW-02.yaml`: J3 Connect a skills repo (docs/plan/18b-journeys.md#j3-connect-a-skills-repo).
- `design/flows/FLOW-03.yaml`: J4 Make a harness (docs/plan/18b-journeys.md#j4-make-a-harness).
- `design/flows/FLOW-04.yaml`: J7 Keeping it healthy (docs/plan/18b-journeys.md#j7-keeping-it-healthy), steps 1 and 3.
- `design/insights/INS-0001.md`: id: INS-0001
- `design/insights/INS-0002.md`: id: INS-0002
- `design/insights/INS-0003.md`: id: INS-0003
- `design/insights/INS-0004.md`: id: INS-0004
- `design/intent.yaml`: What Synapse is for (gate PI, checks INT-01 and INT-02). The design harness measures the project
- `design/model/jobs.yaml`: Jobs (P2, G0), one per journey in docs/plan/18b-journeys.md. Each serves an intent item (INT-02).
- `design/model/objects.yaml`: Object model (IA-01). Adopted from docs/plan/18-workspace-layers.md areas and the sidebar.
- `design/model/roles.yaml`: Role matrix (IA-11). From docs/personas.md (Sean, 2026-10-28).
- `design/model/sitemap.yaml`: Sitemap (IA-02, IA-10). Adopted 2026-12-10 from app/src/router.tsx and app/src/shell/nav.ts (PLACES,
- `design/model/vocabulary.yaml`: Controlled vocabulary (CD-01, CD-13). Drafted 2026-12-10 from app/src/shell/nav.ts and docs/personas

### Existing gate runners

- G2: app:ds:ratchet
- G4: app:shots
- G5: app:a11y, app:contrast

### Workspace context

- `07-projects/26-synapse/SESSION-STATE.md`
- `07-projects/28-lockdown/SESSION-STATE.md`
- `07-projects/29-unicron/SESSION-STATE.md`
- `07-projects/32-warpcore/SESSION-STATE.md`
- `07-projects/33-session-monitor/SESSION-STATE.md`

### Code history

- Branch `claude/design-harness-pilot`, 9 uncommitted files
- `46c2c2c Tools: list the workspace's MCP servers and scripts (#307)`

### Live visual state

- Rendering runs in phase 2; the project's own screenshot runner is listed under G4 above. List any screenshots or Figma links by hand until then.
