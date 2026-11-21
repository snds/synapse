# Stage L design plan

**Goal:** design every Synapse screen that Stage L builds, in Figma, before engineering starts.
The screens come from the user journeys in [18b-journeys.md](../plan/18b-journeys.md), drawn on the
[FigJam board](https://www.figma.com/board/gS9Ikpr5nT8OE2j6rhC5Jx). Sean asked for this on
2026-11-16: "design the entire app based on the user flows/journeys. If there are gaps in the
design, identify them, plan for them, then design them."

**Status:** drawn 2026-11-16. Every screen in §3 is in [Synapse — Stage L designs](https://www.figma.com/design/jXXqmUoZj53qcoYZEqMdrz) in graphite and stone (67 each), with a design note under each graphite frame. Also drawn: 25 state screens (page `10 States`: empty, loading and error for each desktop place as SY-S01–S07, and phone states SY-S08 scrolled, S09 status-strip sheet, S10 offline, S11 locked), and the flows page (J1–J7, screen by screen). The Unicron fixes F1–F16 are built in the library and wait for Sean to publish. The design QA pass is done (2026-11-16): every screen uses the published fixes, the workarounds are replaced with real parts (Dialog bodies through `Body content`, Badge cells, bent graph edges, steppers, phone status bars and home indicators), each screen was screenshotted and fixed, stone copies were rebuilt, and the flows page was rebuilt from the final frames. Then (same day) a copy sweep applied D271 to 80 screens: explanations of how the product works were removed, keeping what is true and what the person can do; stone copies and the flows page were rebuilt. Sean signed off the set on 2026-11-16 (XD), so engineering has started. **L6.11 (D273), drawn and signed off by Sean 2026-11-20:** SY-89, SY-92 (downloading and ready), SY-93, SY-94 and SY-95 on page `08 Onboarding and import`, graphite and stone, each with a design note. SY-90 and SY-91 were already taken, so the new screens are SY-89 and SY-92 to SY-95. Sean's answers: "Not now" as the default on SY-89 is right; the small-Mac case folds into the Your apps step (SY-93 is SY-81 on that Mac); the Create paths gain a step (1 of 2 becomes 1 of 3); skipping an app is not connecting it, as long as each app is labelled optional; and every screen states what goes where and through which sign-in. It is always the person's own sign-in: there is no account-free Haiku, and Synapse has no account of its own. The new dialog body passed the binding check (`figma-bind-probe`, no violations).

**SY-72 answered (D270):** the relay, reached through a zero-trust tunnel, acts as a beacon the app finds. Linking is seamless: the device's private key signs in in the background and the person sees and does nothing. A QR scan from a trusted device appears only when security requires it. The details are engineering's (L5.11). Settings (SY-90) offers the choice between the paid Synapse relay and a self-hosted one.

## 1. Ground rules

- **A new Figma file of its own.** It is not part of the 2026-11 Unicron refactor file (the
  Synapse page of "Unicron explorations"). That page stays as a record of the redesign
  exploration; this file is the design Stage L builds from.
- **Designed for the user, not by default (D268, Sean, 2026-11-16).** Earlier work is allowed, but nothing is reused just because it exists. That covers the 2026-11 redesign frames, plan 17's places and the other apps' pages. Each screen starts from its journey: what the person is trying to do there, and what they need to see. A prior pattern stays only when it still serves that job better than an alternative. Where a screen keeps or departs from an earlier pattern, its design note says why in a line. The 2026-11 direction stands.
- **macOS window controls at a custom position (D269, Sean, 2026-11-16).** The window uses an overlay title bar with the close, minimise and zoom buttons 20 px in and centred on the 56 px top row (Tauri: `titleBarStyle: Overlay`, `hiddenTitle`, `trafficLightPosition` x 20, y 22). The sidebar's first row is that 56 px title-bar row; full-window screens (onboarding, import) keep the top 56 px clear as the drag area. Anything aligned near the controls centres on y 28. In Figma the buttons are `local/Window Controls`, a layout placeholder for system chrome.
- **The UI shows state and actions, not reasons (D271, Sean, 2026-11-16).** Screens say what is true and what the person can do. They don't explain why the product works the way it does (how sign-in works, why a source is muted by default, what a choice means architecturally). That rationale lives in each screen's design note and, later, a help centre. Short labels that help someone act are fine; paragraphs of justification are not.
- **Unicron is the design system,** used as a published library: real component instances, and
  variables from `Unicron / Theme` (mode `synapse / graphite` and `synapse / stone`),
  `Unicron / Space` and the 23 `Unicron Type/` styles. Nothing is hand-drawn where Unicron has a
  part. Fills, strokes, text, spacing and radius are bound to semantic variables, never primitives.
- **Missing parts are made in Unicron, not in this file** (§4). They are designed on Unicron's
  Components page, bound to its variables, and published. Then this file uses them.
- **The 2026-11 direction holds:**
  - **Look and type:** Industrial Spec, Geist and Geist Mono, square corners, hairline rules, and
    real data on every label.
  - **Colour:** magenta (hue 352) is Synapse's primary and synaptic teal (195) its secondary.
    `needs-you` yellow marks anything waiting on a person.
  - **Icons:** Carbon.
  - **Phone:** floating chrome.
- **Both themes:** each frame is drawn in graphite, then copied to stone by switching the frame's
  mode. Nothing is hard-coded, so the copy needs no edits.
- **Sizes:** desktop frames are 1440 × 900 and phone frames 393 × 852.

## 2. Places and navigation

The sidebar takes plan 17's places and adds Sources and Coordination (D247). It also adds Devices,
because sync is now built up front (D254).

| # | Place | Holds |
|---|---|---|
| 1 | **Overview** | Needs-you items, findings by area, notices, recent activity |
| 2 | **Sources** | Connected sources, overlaps, the listener's inbox |
| 3 | **Workspace** | Structure by kind (skills, knowledge, frameworks, tools), projects, directions |
| 4 | **Harnesses** | The catalog, each harness's diagram, the last run |
| 5 | **Checks** | Findings, proposals, the clean-up scan, session rules, verdicts |
| 6 | **Coordination** | Live sessions, claims, collisions, handoffs |
| 7 | **Devices** | Devices, sync, the home server, pairing, the recovery kit |
| 8 | **Personas & access** | Stage 4's module, unchanged; one placeholder screen here |
| — | **Search** (⌘K), **Settings**, the **chat panel** (on every screen) | |

## 2a. The tray, redesigned (Sean, 2026-11-16)

Sean asked for a more visual tray than the standard macOS menu. Today's tray (`crates/sy-service/src/main.rs`) is a system menu with eight text rows: workspace, checks, needs you, next action, run checks, open, lock, quit. The redesign is a popover window that opens from the menu-bar icon. It is closer in spirit to CleanMyMac's menu, but drawn in Unicron's Industrial Spec look: no gradients, no glass. The richness comes from structure, type and real data.

| Part | Shows | Action |
|---|---|---|
| Header | App lockup, the workspace's name, one status word in large type ("Healthy", "2 need you", "1 check failing") | Opens Overview |
| Needs-you block | The one yellow block (Unicron's rule: never more than one): what waits on the person, such as "2 proposals to review" | Review |
| Four tiles | **Checks** (errors and warnings), **Sources** (updates waiting, overlaps), **Coordination** (live sessions, paused writes), **Sync** (devices, last sync) | Each opens its place |
| Live sessions | Up to three rows: app, machine, what it has claimed, time left on the lease | Opens the session |
| Today's suggestion | One growth-loop proposal, such as "Make release notes a skill: same steps 4 times this month" | Review, or dismiss |
| Footer | Open Synapse · Ask (the chat, scoped to the workspace) · Run checks · Settings | |

**Menu-bar icon (SY-14):** a mark with one small status dot. Yellow means something needs you, teal means sessions are live, red means a check is failing, and no dot means idle. The tooltip says the same in words, so the dot is never the only signal. A lock glyph shows while locked, and then the popover shows nothing but "Locked" (T3).

**Build:** the popover is a small Tauri window anchored to the tray icon, rendered from the same app code and Unicron components as the main window. It replaces the `tray_icon` menu, which stays as a fallback where popovers aren't supported (some Linux desktops).

## 3. Screen inventory

Each screen has a permanent ID. Engineering items in [STAGE-L.md](STAGE-L.md) name the screens they
build. The status page links each screen as `#sy-20`. **J** lists the journeys that use the screen.

### Shell and spine

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-01 | Desktop shell: sidebar, top bar, chat panel closed | all | The frame every other desktop screen sits in |
| SY-02 | Chat panel open, scoped to an item ("Chat about: figma-use skill") | J2–J7 | Docked right; collapses to a rail |
| SY-03 | Chat drafting: a skill or note drafted from local knowledge | J2, J4 | Shows the sources it used |
| SY-04 | Proposal review: diff, review context, change record (guess, test, window) | all | The one place where writes are approved |
| SY-05 | Confirm a destructive action | J3, J6 | Names exactly what goes, and that it is archived |
| SY-10 | Overview | J7 | Needs you, findings by area, notices, activity |
| SY-11 | Notice: a course correction as the next agent sees it, and its record | J7 | Includes the session-start card preview |
| SY-12 | Search and command palette | all | |
| SY-13 | Tray popover (redesigned; §2a) | J5, J7 | A visual popover, not the system menu: health, the needs-you block, four status tiles, live sessions, today's suggestion |
| SY-14 | Menu-bar icon states | J5 | Idle, needs you, live sessions, a failing check, locked |

### Sources

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-20 | Sources list | J3 | Kind, licence, items on, muted, updates, drift |
| SY-21 | Connect a source | J3 | Paste a URL or pick an index; sources start muted |
| SY-22 | Source detail: tree of items with switches, licences, token cost, lock and drift | J3 | |
| SY-23 | Order of preference | J3 | Per kind; drag to reorder |
| SY-24 | Overlaps: a cluster ranked by your order, with evidence and a recommendation; the combine draft | J3, J6 | |
| SY-25 | Listener inbox: changes in muted sources | J7 | |
| SY-26 | Adopt gate: every file, scans, hook and MCP consent, licence, where it lands | J3 | |

### Workspace

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-30 | Structure by kind | J2 | Skills, knowledge, frameworks, tools; filter by source |
| SY-31 | Item detail: L0 and L1 summaries, directions, source, validity, contradicts links | J2, J3 | |
| SY-32 | A folder's summaries file and its freshness | J2 | |
| SY-33 | Projects: context checks and asks for each project | J2, J7 | Synapse reads projects; it doesn't do their work |

### Harnesses

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-40 | Catalog: what each harness controls, gates and supports | J4 | |
| SY-41 | Diagram, design view, with the node side panel | J4 | |
| SY-42 | Diagram, last-run view: ticks, skipped branches, replay | J4 | |
| SY-43 | A gate that blocked: why, the evidence, fix or override | J4 | |
| SY-44 | Make a harness: chat-led draft with supply gaps | J4 | |

### Checks and growth

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-50 | Findings by area, each with a fix | J7 | Live versus digest is marked (D267) |
| SY-51 | Course corrections log: each with its notice and the rule it served | J7 | |
| SY-52 | Proposals, including "make this a skill" | J7 | |
| SY-53 | Clean-up scan: dead or safe to remove, removed in one step (D264) | J6, J7 | |
| SY-54 | Session rules: budget, scope, end date, verdict | J7 | |
| SY-55 | Weekly digest | J7 | |

### Coordination

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-60 | Live sessions by app and machine, each marked enforced or advised | J5 | |
| SY-61 | Claims and leases with time left; contested items | J5 | |
| SY-62 | Collision: two sessions, their scores, which pauses and why | J5 | |
| SY-63 | Handoff: baton, notice, ready prompt | J5 | |
| SY-64 | Session family tree | J5 | |

### Devices and sync

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-70 | Devices: each with last sync and its keys; remove | J1, J5 | |
| SY-71 | Sync and transport: LAN, iroh, relay; hosted or home server | J1 | |
| SY-72 | Home server: link by QR or address; apps it updates (Warpcore) | — | |
| SY-73 | Pair a phone: QR, then the safety phrase | J1 | |
| SY-74 | Recovery kit: print, save, keep a copy in a password manager | J1 | Everyone gets one (D259) |

### Onboarding and import

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-80 | Welcome: three ways in (interview, starter persona, blank), plus import | J1, J2, J6 | D263 |
| SY-81 | Detect agent apps and choose which to wire | J1 | |
| SY-82 | The interview: progress, script with follow-ups, time left | J1 | |
| SY-83 | Research my public work: given links, results to keep or reject | J1 | D265 |
| SY-84 | The tailored setup: what the interview built, and why | J1 | No persona pick (D263) |
| SY-85 | Starter personas (skip path) | J1 | Nine cards (D261) |
| SY-86 | Blank workspace: what the skeleton holds | J2 | |
| SY-87 | Preview: every file it will write, with licences | J1, J2 | |
| SY-88 | Done: apps wired, recovery kit, pair a phone | J1 | |
| SY-89 | Writing-model offer, asked once before the first question (default no) | J1 | D273, L6.11 |
| SY-92 | Interview while the writing model downloads; the ready state | J1 | D273, L6.11 |
| SY-93 | Your apps on a small Mac: SY-81 with a Connect per app; connected apps write suggestions | J1 | D273, L6.11; replaces SY-81 when the writing model is not offered |
| SY-94 | Set up your agents: step 1 of the Create paths when nothing is imported | J1, J2 | D273, L6.11 |
| SY-95 | Writing model removed: one-line notice on Overview | J1 | D273, L6.11 |
| SY-90 | Settings | — | Restyled from today's |
| SY-96 | Connect Claude Code: sign in, finish in the browser, check, connected (4 steps) | J1, J2, J5 | D274, L6.13 |
| SY-97 | Connect Codex: the same four steps (ChatGPT plan or OpenAI API key) | J1, J2, J5 | D274, L6.13 |
| SY-98 | Connect Cursor's CLI: the same four steps (Cursor account) | J1, J2, J5 | D274, L6.13 |
| SY-99 | Connect Gemini CLI: the same four steps (Google account or Gemini API key) | J1, J2, J5 | D274, L6.13 |
| SY-105 | Connect Copilot CLI: the same four steps, with a one-time GitHub code in step 2 | J1, J2, J5 | D274, L6.13 |
| SY-106 | Connect: the app isn't installed (install command, then check again) | J1, J2, J5 | D274, L6.13 |
| SY-107 | Connect: sign-in didn't finish (nothing saved; try again) | J1, J2, J5 | D274, L6.13 |
| SY-91 | Connect an agent app (wire a surface) | J1, J5 | |
| SY-100 | Import: pick a folder or repo; originals never touched | J6 | |
| SY-101 | Import scan: estimate and progress | J6 | |
| SY-102 | Holding area: live or dead, with evidence | J6 | |
| SY-103 | Promote in batches | J6 | |
| SY-104 | Map the layout to kinds | J6 | |

### Phone (web app)

| ID | Screen | J | Notes |
|---|---|---|---|
| SY-P1 | Pairing landing after scanning the QR | J1 | |
| SY-P2 | Safety phrase match, then save a passkey | J1 | |
| SY-P3 | Home: needs you, live sessions, sync state | J5 | |
| SY-P4 | Sessions | J5 | |
| SY-P5 | Approval detail | J5 | Never approved by swipe |
| SY-P6 | Notifications | J5, J7 | |
| SY-P7 | Devices | J1 | |
| SY-P8 | Restore from the recovery kit | J1 | |
| SY-P9 | Fallback sign-in: single sign-on, a paired device's QR, or the kit | J1 | D260 |

### States

Each place also gets an **empty**, a **loading** and an **error** state, as SY-S01 to SY-S07 (one row per place), plus the phone's scrolled and sheet states. That is 64 desktop screens, 9
phone screens and 8 state boards, each in graphite and stone.

## 4. Component gaps (to design in Unicron first)

Unicron has 27 components and 59 icons today (read from the file on 2026-11-16). These are the parts
Synapse needs that Unicron lacks:

| ID | Component | Variants | Used by |
|---|---|---|---|
| G1 | **Dialog**: header, body, footer actions | Size M/L; Tone Default/Critical | SY-04, SY-05, SY-21, SY-26 |
| G2 | **Badge**: read-only tag | Tone Neutral/Live/Needs you/Critical/Positive; Style Fill/Outline | Licences, enforced/advised, live/dead |
| G3 | **Tree Row**: expand, indent, switch, meta | Level 0–3; State Default/Selected; Switch On/Off | SY-22, SY-30 |
| G4 | **Diff Block**: added and removed lines | Kind Added/Removed/Context | SY-04, SY-24, SY-25 |
| G5 | **Code Block**: file preview | Theme follows mode | SY-26, SY-87 |
| G6 | **Stepper**: numbered steps | State Done/Current/Next | SY-80 to SY-88, SY-100 to SY-104 |
| G7 | **Graph Node**: read, step, gate, tool, with typed ports | Kind ×4; State Idle/Ran/Skipped/Blocked/Selected | SY-41 to SY-43, SY-64 |
| G8 | **Graph Edge**: context, tool call, check | Kind ×3; State Idle/Ran/Pulse | SY-41, SY-42 |
| G9 | **Minimap** | — | SY-41, SY-42 |
| G10 | **QR Block** with expiry | State Live/Expired | SY-72, SY-73, SY-P9 |
| G11 | **Safety Phrase**: three or four words | — | SY-73, SY-P2 |
| G12 | **Candidate Card**: rank, source, evidence, pick | State Default/Recommended | SY-24 |
| G13 | **Scope Header**: what the chat is about, with a clear button | — | SY-02, SY-03 |
| G14 | **Table**: header and rows | Density Default/Compact | SY-22, SY-51, SY-54, SY-61 |
| G15 | **Segmented Control** | 2–4 options | Design/last-run, live/digest |
| G16 | **Checkbox** | On/Off/Mixed | SY-83, SY-87, SY-103 |
| G17 | **Progress Bar** | Determinate/Indeterminate | SY-82, SY-101 |
| G18 | **Menu**: rows with icon and shortcut | — | Overflow menus, SY-13 |
| — | **Built 2026-11-16** in the personal library "Unicron — Theme Studies v0.2" (`nmLJwY8cugquuZqs8xyZr9`, Components page, below y=3000): G1–G18 and G19's 16 icons; Button gains `Kind=Critical`; theme gains `secondary/soft`, `qr/plate`, `qr/module`; Space gains `size/check`, `size/index`, `size/track`. Bind probe: R1, R2, R3, R5 hug-slot and R7 pass. Three R5 flags ask for `control-height/*` names, which Unicron doesn't use (its sizes are `size/*`), so Unicron's names stand. | — | — |
| G19 | **Icons** (Carbon, 20 and 16): `qr-code`, `security`, `mobile`, `laptop`, `connect`, `merge`, `undo`, `play`, `package`, `scan`, `tree-view`, `rule`, `catalog`, `upgrade`, `chart--network`, `deploy` | — | Throughout |

**Plan for the gaps:**
1. Design each one on Unicron's Components page, with its variables bound.
2. Check each with the bind probe.
3. Publish once, then use the parts in the Synapse file.

Parts that only Synapse needs today (Graph Node, Graph Edge, Minimap, Candidate Card) still go in
Unicron, because Warpcore's task views and Lockdown's device pairing will reuse them. That makes
it **18 new components and 16 icons.**

## 4a. Unicron fixes found while drawing (backlog)

Seven design agents drew the screens and reported these gaps. None was faked on screen; each was worked around with real parts.

| # | Part | Fix |
|---|---|---|
| F1 | **Dialog** | A body slot (instance-swap or slot property), so content goes in without detaching |
| F2 | **Button `Kind=Critical`** | Its label text isn't wired to the Label property (it shows "Review diff") |
| F3 | **Table Cell** | A Badge cell variant, a Selected state, and wrapping text |
| F4 | **Progress Bar** | A value property; the bar's width doesn't follow a resize |
| F5 | **Step / Stepper** | The number as a property; a Stepper with 2–6 steps |
| F6 | **Tree Row** | Optional meta and switch; a collapsed chevron; a file icon at leaf level |
| F7 | **Diff Block** | Any number of lines (it holds five) |
| F8 | **Safety Phrase** | Fills its width (phone) |
| F9 | **QR Block** | A small size for phone sign-in |
| F10 | **Candidate Card** | An optional badge on the default variant |
| F11 | **Graph Edge / Node** | Bent and vertical edges; a collapsed-group node; longer kind labels |
| F12 | **Menu Item** | An icon property; a compact palette row (title, source and kind on one line) |
| F13 | **Segmented Control** | Three or four segments |
| F14 | **Icons** | `notification` (bell) and a drag handle |
| F15 | **Phone chrome** | An iOS status bar and home indicator; the scroll-edge fade from the 2026-11 direction §5 |
| F16 | **Theme** | A row-selected tint for tables |
| F17 | **Button** | A disabled variant (the offline phone's Review button can't show it) |
| F18 | **Table Cell `Kind=Badge`** | Expose the Badge's Tone on the cell (set on the nested Badge today) |
| F19 | **List Row** | A trailing action slot (button or badge), so the row's hairline runs under it (SY-93, SY-94). Built in the library 2026-11-20 (`Show status`, `Show badge`, `Show action`; message rows put the action beside the body); published 2026-11-20, and SY-93 and SY-94 now use it. The code already matched; [snds/unicron#105](https://github.com/snds/unicron/pull/105) pins the order |
| F20 | **Icons** | `information` for Banner `Tone=Info` Built 2026-11-20 from the code's own Carbon paths and set as Banner `Tone=Info`'s icon, with a new `size/icon` (20) that all 77 Carbon icons now bind to; published 2026-11-20, and SY-95 uses it. The code already used `information` |

Fixed after the QA pass, waiting for one more publish: Table Cell `State=Selected` and Tree Row `Expanded=false` now follow their text properties; Progress Bar `Value` now steps by 10 (0–100, plus 25, 60 and 75).

F1–F16 were built on 2026-11-16 in the library (unpublished at the time). The new properties: Dialog `Body content`; Table Cell `Kind=Badge`, `State`; Progress Bar `Value`; Step `Number`; Stepper `Steps`; Tree Row `Show meta`, `Show switch`, `Expanded`; Diff Block `Lines`, `Path`; Safety Phrase `Layout`; QR Block `Size`; Candidate Card `Show badge`; Graph Edge `Direction`; Graph Node `Kind=Group`; Menu Item `Icon`, `Layout=Palette`; Segmented Control `Segments`; icons `notification`, `draggable`, `chevron--right`; Status Bar, Home Indicator, Scroll Edge Fade; `surface/selected`.

## 5. Journeys to screens

| Journey | Screens, in order |
|---|---|
| J1 First workspace | SY-80 → SY-81 (SY-93 on a small Mac) → SY-89 → SY-82 (SY-92 while the model downloads) → SY-83 → SY-84 (or SY-85) → SY-87 → SY-88 → SY-73 → SY-P1 → SY-P2 → SY-74 |
| J2 Blank workspace | SY-80 → SY-94 → SY-86 → SY-87 → SY-30 → SY-31 → SY-02 → SY-03 → SY-50 |
| J3 Connect a skills repo | SY-20 → SY-21 → SY-22 → SY-23 → SY-26 → SY-24 → SY-04 |
| J4 Make a harness | SY-02 → SY-44 → SY-41 → SY-42 → SY-43 → SY-04 |
| J5 A multi-agent day | SY-60 → SY-61 → SY-62 → SY-63 → SY-64 → SY-P3 → SY-P5 |
| J6 Import a seasoned workspace | SY-80 → SY-100 → SY-101 → SY-102 → SY-103 → SY-104 → SY-24 → SY-53 |
| J7 Keeping it healthy | SY-10 → SY-50 → SY-11 → SY-51 → SY-52 → SY-54 → SY-25 → SY-55 |

The Figma file gets one page per place, and one page that lays out the J1–J7 flows as frames in
order with arrows. That flows page is how the full set gets reviewed.

## 6. Review

- **Each place** gets a screenshot pass against the 2026-11 test plan's four dimensions (aesthetic,
  density, structure, signal), plus an APCA check on every text pair (body Lc 90, secondary 75,
  labels 60).
- **Sean signs off** on the flows page (XD). Engineering starts after that.
