# Stage 2: App and tray

**Goal:** see and manage the workspace without asking an agent. The goal comes from the [roadmap](../plan/07-roadmap.md#stage-2-app-and-tray). Size: 8–10 focused weeks in the roadmap; this plan sizes it at about 12, because Sean chose a separate service process and the key-guarding unlock now (D91, D93).

**Status:** planned 2026-10-16, on Sean's go. Sean decided D91–D97 the same day: a separate service process, `unsafe` code in one crate, the key-guarding unlock, signing later, Watch in Stage 4, the local API and what the key guards. Everything is built except the parts that need signing: those are tied in once Sean has an Apple team and a Windows signing route. **What's left, as a checklist:** in Sean's workspace, beside this project's baton; the [README](../../README.md) links it.

- **Item 1, in progress:** the Stage 1 carry-overs, the [Stage 2 security review](security-review.md) (ten threats, three closed, the rest with their items) and Unicron 0.2 are done (2026-10-16). Sean's UI feedback is next.
- **Item 2, the library is done (2026-10-16):** the watcher, live index and scheduler in `sy-service`. The service program (item 3) runs it. Details under item 2.
- **Item 4, built on Mac, Linux and Windows (2026-10-16):** the local API and the app as its client; on Windows, a named pipe in `sy-os`. Details under item 4.
- **Item 5, the service side is done (2026-10-16):** fixes drafted when files change, the proposal methods, and the guard against fighting other writers. Notifications wait for packaging. Details under item 5.
- **Item 13, detection is done (2026-10-16):** `sy-surface`, `sy surfaces` and the `agent_apps` method. The screen comes with the other screens. Details under item 13.
- **Item 12, detection and formats are done (2026-10-16):** the region from the system's settings, a per-device override, and display formats that read back exactly. Details under item 12.
- **Item 14, everything but the signed providers is done (2026-10-16):** sealed proposals, the lock and its API. Touch ID and Hello are tied in once signing is sorted out. Details under item 14.
- **S10's automated half runs (2026-10-16, APCA added 2026-10-17):** axe-core on all 14 screens in light and dark, in CI too, with text contrast gated on APCA Bronze (APCA primary, WCAG fallback). 0 serious findings after fixing 14 structural ones and 365 elements under APCA's minimum. The keyboard walk-through waits for a person. Details under item 17.
- **Item 17, the scorecard runs (2026-10-16):** `scripts/scorecard.py --stage 2`. On T1b: 9 of 13 pass, 4 wait for something outside the code (Obsidian on Sean's Mac, an accessibility checker, the Windows PC, packaging). Details under item 17.
- **Item 10, the graph is built (2026-10-16; in 3D on three.js since the UI review, F8):** Sigma.js over every typed file, laid out by domain, area and hub; filters; edge kinds by color and pattern, in words for the selection; and a list version. Live: 1,914 nodes and 5,050 edges, read in 12 ms and laid out in 13 ms. Details under item 10.
- **Item 11, the impact review is built (2026-10-16):** a fact's new value, what updates with it, the mentions to check and the history left alone; Accept applies it as one proposal, with undo. S5 passes: no drift after applying. Details under item 11.
- **Item 9, the Library is built (2026-10-16):** the file tree, a CodeMirror 6 editor with live preview, saving through the writer with a three-way merge, frontmatter as a form, outline, links and checks. S3 passes: 14 of 14 edge cases and 23,237 live files unchanged. Details under item 9.
- **Item 13's screen and Settings, done (2026-10-16):** Agent apps from the service's detection; Settings with region and formats, starting at login, and security. Details under item 13.
- **Items 6–8, done in the interface too (2026-10-16):** Home and Projects from the batons, Health with waiting fixes and its trend, and Domains & skills with the load simulator. Item 11's engine side is done; its screen comes with the Library. Details under item 6.
- **Item 3, the program runs (2026-10-16):** `sy-service`, with the menu-bar icon, one copy, autostart and shared settings. The Mac helper-app bundle comes with packaging (item 16). Details under item 3.

**TL;DR:**

- **A service that is always on:** its own program, with the tray or menu-bar icon. It watches the workspace, checks each change, and offers fixes as diffs you accept or reject (D91).
- **The app is its window:** it talks to the service through a local API that only you can reach (D96).
- **Six screens:** Home, Projects, Health, Domains & skills (with the load simulator), Library (with an editor), and the 2D graph.
- **Plus:** the impact review, region and formats, a read-only Agent apps screen, and an unlock with Touch ID or Windows Hello that guards a real key (D93).
- **Done when:**
  - you check status in the app for two weeks instead of asking an agent;
  - Obsidian edits round-trip with no corruption;
  - Windows matches the Mac.

## What Stage 1 and the shell already give

| Piece | Where | Used by |
|---|---|---|
| The index, checks, router, facts engine and writer, with E1–E8 passing | `crates/`, [Stage 1 scorecard](../stage-1/scorecard.md) | Every item |
| Targeted index updates (`update_paths`), as a file watcher needs | `sy-index` | 2 |
| Mechanical fixes as proposals, saved, applied whole and undone | `sy-check/fixes`, `sy-write` | 5, 7 |
| Impact review for a fact, with a proposal for a new value | `sy-check/fixes::fact_update` | 9, 11 |
| The app shell: Tauri 2, routes, one engine command (`overview`), live Home and Health, the title bar, generated types | `app/` ([app/README.md](../../app/README.md)) | 4–14 |
| Unicron 0.1.0, the shared design system, and the `dsa` ratchet in CI (D89, D90) | `app/` | 6–14 |
| The surface catalog: 39 agent apps, 11 verified on macOS | `catalog/surfaces.json` | 13 |
| The editor and watch-guard spikes' rules (byte safety, quiet period, compare and swap, Linter-clean output) | `spikes/` | 5, 9 |
| `age` encryption (D73) and the unlock design (D72) | [06-security.md](../plan/06-security.md#unlocking-on-desktops) | 14 |
| The Stage 1 security review's three carry-overs | [security-review.md](../stage-1/security-review.md) | 1, 2 |

## Exit tests

The stage is done when these pass on Sean's Mac and on Windows.

| # | Test | Measure | Target |
|---|---|---|---|
| S1 | **Daily use** | Working days, over two weeks, on which Sean checks status in the app rather than asking an agent | 10 of 10 (Sean's own tally) |
| S2 | **Obsidian round trip** | Files changed outside the intended edit while Obsidian, its Linter and the app all write to watched files (the watch-guard spike's scenarios, replayed with the real service) | 0 files, and the app stops and asks rather than fight a plugin |
| S3 | **Editor round trip** | The app's editor opening and saving every T1b text file, and the edge-case corpus, with no change | 0 bytes changed |
| S4 | **Notice time** | From a file saved to the index updated and the issue shown | under 1 s |
| S5 | **Fact consistency** (metric 14) | Views and slots that disagree with their home after an impact review is applied in the app | 0 |
| S6 | **Identity survival** (metric 16) | Files moved in Finder, Obsidian or git that keep their ID in the index | 100% |
| S7 | **Value round trip** (metric 17) | Standard values shown in each supported region and read back; files changed by changing the region | 100% identical; 0 files |
| S8 | **Agent apps detection** | The catalog's verified apps found on Sean's Mac and the Windows PC; files written | all verified found; 0 writes |
| S9 | **Resident cost** | The service with no window open: memory, and CPU while idle | under 100 MB; under 1% CPU (starting gates) |
| S10 | **Accessibility** | Every action by keyboard; automated accessibility checks on every screen; a list version of the graph | 0 serious issues |
| S11 | **Windows parity** | Every test above on the Windows PC, plus the whole suite in CI | passes |
| S12 | **Clean uninstall** | After uninstalling: autostart entries and files left outside the app's data folder | 0 |
| S13 | **Only you reach the service** | Connections to the local API from another user, or from another computer | all refused |
| S14 | **Locked means locked** (X8) | After the idle timeout, a screen lock or sleep: saved proposals and undo records readable without Touch ID, Hello or the device password | 0 |

Plus the usual "done means": the security review updated, docs that match the build, and a **signed release**. Sean decides signing at item 16 (D94). The Mac's release, and its unlock, need an Apple team.

## Work items

| # | Item | Where | Depends on | Size (days) |
|---|---|---|---|---|
| 1 | **Stage start:** security review, the Stage 1 carry-overs, Unicron 0.2, Sean's UI feedback | docs, `app/` | — | 2 |
| 2 | **Service core:** watcher, live index, change events, scheduler | `sy-service` (library) | — | 6 |
| 3 | **The service program:** resident from login, tray icon and menu, one copy | `sy-service` (program) | 2 | 5 |
| 4 | **The local API,** and the app as its client | `sy-service`, `sy-os`, `app/` | 3, D96 | 5 |
| 5 | **Conformance and notifications** | `sy-service`, `app/` | 3, 4 | 4 |
| 6 | **Home and Projects** | `app/` | 4 | 3 |
| 7 | **Health:** fixes as diffs, tool runs, history | `app/` | 4 | 2 |
| 8 | **Domains & skills** with the load simulator | `app/` | — | 4 |
| 9 | **Library:** tree, editor, frontmatter form, where-is-this-used | `app/` | 4 | 5 |
| 10 | **The 2D graph,** with its list version | `app/` | — | 3 |
| 11 | **Impact review** | `app/` | 9 | 2 |
| 12 | **Region and formats** | `sy-model`, `app/` | — | 2 |
| 13 | **Agent apps,** read-only | `sy-surface` (new), `app/` | — | 2 |
| 14 | **Unlock and lock:** the device data key, Touch ID and Hello, Settings → Security | `sy-os` (new), `sy-service`, `app/` | 3, 4, D93, D97 | 7 |
| 15 | **Windows parity** on the Windows PC | all | 3–14 | 3 |
| 16 | **Release:** signed builds, updater, uninstall | CI | 3, D94 | 2 |
| 17 | **Stage 2 scorecard** | `scripts/` | 2–14 | 2 |
| | **Total** | | | **59 days, about 12 weeks** |

```mermaid
flowchart LR
  I1["1 Stage start"] --> I2["2 Service core"]
  I2 --> I3["3 Service program"]
  I3 --> I4["4 Local API"]
  I4 --> I5["5 Conformance"]
  I4 --> I6["6 Home, Projects"]
  I4 --> I7["7 Health"]
  I4 --> I9["9 Library"]
  I9 --> I11["11 Impact review"]
  I4 --> I14["14 Unlock"]
  I3 --> I16["16 Release"]
  I8["8 Domains & skills"]
  I10["10 Graph"]
  I12["12 Region"]
  I13["13 Agent apps"]
  I14 --> I15["15 Windows parity"]
  I5 --> I15
  I15 --> I17["17 Scorecard"]
```

_Arrows mean "needs". Items 8, 10, 12 and 13 need only what Stage 1 built, so they can run any time._

### 1. Stage start

- **Security review for Stage 2:**
  - a process that stays resident and starts at login, always as you, never as an administrator;
  - the web view: no remote content, a content security policy, and an allow-list of commands;
  - notifications that could show workspace text on a locked screen;
  - the app lock (scenario X8);
  - the editor's writes;
  - the watcher under event storms and symlink loops;
  - one instance only, so two services never fight over the index;
  - signed updates.
- **The Stage 1 carry-overs:**
  - stop a timed-out tool's whole process tree (a process group on the Mac, a job object on Windows);
  - give scheduled tools a minimal environment;
  - keep the index out of backups.
- **Unicron 0.2.** Another session shipped it. The app is on 0.1.0, which is inside D90's support window. Moving now means the screens are built once.
  - **Done (2026-10-16):** the app is on `@unicron/ui` 0.2.0. Its additions replaced 14 of the 18 class overrides the design-system ratchet counted: icon-only buttons are `IconButton`s, whose label is both the accessible name and the tooltip; muted icons use `tone`; icons take their size from the text around them. The ratchet's baseline is now 4: the command palette's frame and its hidden title, the search button's width, and Health's pressed filter colors.
  - **Unicron 0.5 and tokens 0.3 (2026-10-17):** the three issues filed in Stage 1 shipped. #6: light muted text, both focus rings and the pressed toggle now pass upstream, so the app's overrides for them are gone, and Health's pressed-filter override too (ratchet 4 → 3). #7: every dialog, sheet and the palette pass `TitleBarDragStrip` as `beforeContent`, so the window still moves while one is open, and popups start below the title bar (`--c-dialog-titlebar-inset`). #8: the app already passes its theme to the toaster.
  - **Kept until Unicron 0.7 (below), one override stricter than upstream:** Unicron's dark muted text is now `neutral.300`, which reads Lc 74 on `--muted` and `--accent`, one under Bronze's Lc 75 for text under 16px (Unicron's own contrast doc names that mark). With Unicron's values alone, 20 elements on 14 screens fail, 13 of them Unicron's 12px `Kbd`. The app keeps dark `neutral.200` (Lc 86 or more) until Unicron decides; reported to the Unicron session.
  - **Unicron 0.7 and tokens 0.4 (2026-10-17):** Emphasis Engine's contrast method went into Unicron (snds/unicron#27): every pair a component paints, held to its element kind's floor, APCA first. Unicron's dark muted text is now `neutral.200`, field borders clear 3:1, and destructive and status colors pass. The app's last core-role override is gone; with Unicron's values alone every screen passes APCA Bronze in both themes. The design-system ratchet's baseline is 3.
  - **Unicron 0.8.1 and tokens 0.7 (2026-10-17):** the two core contrast misses Lockdown measured are fixed upstream (snds/unicron#34): destructive text on a selected row, and the light warning fill against the sidebar. No app change; every check holds.
- **Sean's UI feedback,** taken before the screens are rebuilt.
  - **Round 1 (2026-10-17), with what's done about each:**

    | # | Feedback | Response | State |
    |---|---|---|---|
    | F1 | The right panel should be a sheet that opens when you click to view something. Home needs no panel: it shows the highlights and statuses on the page. | The inspector column goes. Selecting a row opens a sheet on the right, non-modal, so another row can be picked while it's open; Escape or × closes it and clears the selection from the address. Home has no sheet. | done: every place but the Library, whose file details sit beside the editor (a sheet would cover the text being edited), shown or hidden and remembered |
    | F2 | Some panels hold very little. Use progressive disclosure, such as expanding sections. | Each sheet leads with what you came for, then collapsible sections with the rest: a skill's contract, document and load chain; an issue's every file, its check and history; a node's edges. | done: issue, fix, skill (its whole contract, what a trigger loads, used by, checks, the document), node and agent-app sheets |
    | F3 | Worst-case content examples for the sheet. | A worst-case sample set (very long names and paths with no spaces, hundreds of files, long baton fields, a long diff), switched on from the command palette in the browser, plus screenshots of each sheet with it. | done: `app/src/mock/worst.ts` lists the cases sheet by sheet; the palette switches them on in the browser ("Use worst-case sample content"), with a header badge. They found three layout faults, fixed: long project titles squeezed beside the buttons, a long recall headline, and a 600-character issue title filling the sheet (titles now clamp to three lines, with the full text in the first section) |
    | F4 | Connect and Plugins belong in Settings. | Settings becomes sectioned: General, Security, Personas & access, Integrations, Agent apps, Agents, Plugins. | done; `/apps` redirects to Settings → Agent apps |
    | F5 | What is Build for? Import could be a control below Settings. | Build held the two guided flows that make a workspace (Create, journey 4; Import, journey 3) and Plugins. Plugins moves to Settings; Create and Import become one "Add a workspace" control below Settings. | done; Create and Import keep their placeholder pages until Stage 3 |
    | F6 | Show the active user profile (not the persona; that's separate, but part of the account). | For personal use there's no account (security plan): you are your devices. The rail's foot shows you as this device knows you (your name from the system, this device), with personas kept separate. A hosted sign-in, when the commercial version adds one, appears here too. | done: the service's `profile` method (open while locked) |
    | F7 | The command palette needs useful offerings before you type: recent projects, common commands. | Before typing: Continue (recent projects, ⌘↵ copies a resume prompt), Needs you (waiting fixes, high issues), Recent files, and common commands (run checks, refresh, "what will this load?"). While typing: files, skills, projects and commands together, and "What would '…' load?" as the last offer. | done, on Unicron's Command (0.12: `size`, an action that takes no focus; 0.11.1: one highlighted item, not all). Before typing: Continue (⌘↵ resumes), Needs you, Opened lately, Do. While typing: commands, places, projects, skills, files and Settings ranked together (`lib/palette.ts`, tested), then "What would '…' load?" |
    | F8 | Graph: a 3D viewer with a movable camera, and a Flatten that projects it to 2D. | A three.js viewer replaces Sigma. The 2D layout stays the floor plan; height comes from the tier (foundations highest). Flatten eases every node to height 0 and the camera to straight down, which is exactly today's 2D map. The list version stays. This pulls the roadmap's 3D view forward from Stage 5. | done: `Graph3D.tsx` on three.js 0.186; Sigma and graphology are gone. Height by tier or last change (`heightOf`, tested); Flatten and Height are in the address; arrows turn, + and − zoom, F flattens, Home resets; labels for what's large enough to read; relations solid, links dashed. The graph loads on demand (145 KB gzipped) |
    | F9 | Projects: a list on the left grouped by persona (by recency when there's one); a project's whole history as a timeline back to its start, joining several context files; resume old work by sending a prompt to an agent, with a "last time on…" recall; the project's connections (GitHub, Bitbucket, Jira) to open, and open tickets as context for the resume. | A list and detail view. The timeline joins the baton's session history, the session log and its archive, and the baton's own git history, newest first. Resume composes a prompt (the recall, the next action, open decisions, chosen tickets) to review, then copy or open in a detected agent app. Connections are read from the project's files and its repos' remotes; open GitHub issues come through your own `gh`, only when you ask. | done: `project_timeline` (history, split history files, session log and archive, the baton's commits, context notes), `project_connections`, `project_tickets` (gh), `resume_launch` (`claude` or `claude --cloud`), `open_url`. 35 history entries and 45 commits on this project's own baton |
    | F10 | Every field and button should share one minimum height. | Unicron's controls all default to 32px; the app had asked for 28px and 24px ones in 29 places. All gone, and a test (`controls.test.ts`) keeps them out. | done |
    | F11 | Tabs show almost no active or hover state; compare with shadcn and remove app overrides. | A Unicron bug, not an app override: its stylesheet lacked shadcn's `data-horizontal` and `data-vertical` variants, so the line tab's marker, separators and scroll bars drew at zero size. Fixed upstream (snds/unicron#38), with a hover preview of the marker. The app had no tab overrides to remove. | done upstream |
    | F12 | Bars across the top of panes must share one height (2026-10-18; the Library's three were about 49, 36 and 38 px). | Every pane bar and toolbar row is one `PaneBar`, 48px (a 32px control with 8px above and below), in the Library, Projects, Health and the graph; a test (`controls.test.ts`) refuses a hand-made bar. Line tabs fill their bar through Unicron's new `TabsList size="fill"` (snds/unicron#47, ui 0.13.0), so labels center with the inputs beside them and the marker sits on the border, with no class override. The graph's toolbar wrapped to two rows at the window's default 1320px: its Types, Region, Changed and With issues filters are now one Filters menu. Measured: all three Library bars start at 52px, are 48px tall and center their labels on one line. | done |
    | F13 | Rotate freely around the whole graph; it stopped at what looked like the horizon (2026-10-18). | The 3D graph turns on a trackball now: over the top and underneath, with no horizon, and "up" turns with the view; the arrow keys turn the same way. Shift-drag still pans, as right-drag does. The key light rides with the camera, so files are lit from whichever side you look. Flat stays a north-up map that pans and zooms. | done |

  - **Round 2 (2026-10-20), a structure and presentation review, checked in WebKit (the Mac app's engine) with sample, worst-case and the real workspace's content:** 101 of the real workspace's 179 baton fields carry Markdown; a typical next action is about 430 characters; 63 of its 70 issues need an edit someone has to write, and only 6 have an automatic fix. The app's type is two sizes, 12 and 14 px (`text-xs` 133 times, `text-sm` 126), with 11 px uppercase labels hand-made 10 times and 13 px headings: nothing reads as a heading. Unicron has no text roles at all.

    | # | Feedback or finding | Response | State |
    |---|---|---|---|
    | F14 | Typography is pervasive: headings, overlines, subheadings and support text don't separate (Sean). | Named text roles, built in the app's extension layer first (Unicron's loop: build locally, then promote): page title, section title, group title, body, strong body, support, meta, overline, code; each a size, line height, weight, tracking and ink. Every screen moves onto them, and a test keeps raw `text-[Npx]` out. Then proposed upstream to Unicron. | in progress: the roles come from Unicron 0.14 (snds/unicron#51) and a test keeps raw pixel sizes out; Home, Health, Domains & skills, Projects and the sheets use them throughout; Library, Import, Settings and Graph still use Tailwind's `text-xs` and `text-sm` and move next. Secondary text sits a level below primary since Unicron 0.14 / tokens 0.8 (snds/unicron#54) |
    | F15 | The copy-link icon showed an "L" in an uppercase label. | Unicron's `Icon` inherits text case and tracking, so "link" became "LINK", which isn't an icon. The icon resets both (app layer now, upstream with F14). | done, upstream: Unicron 0.14 (snds/unicron#51); the app's own copy is gone |
    | F16 | Icons in an open skill's sheet don't line up (Sean's screenshot). | The sheet's × is a small button pinned top right; Copy link sat in the header's flow at a larger size. Sheet actions go in one row beside the ×, the same size and baseline. | done, upstream: Unicron 0.14's SheetHeaderActions (snds/unicron#51); Copy link is an `icon-sm` button 4 px from the ×, both 28 px at 12 px from the top (measured in WebKit) |
    | F17 | Long baton text reads as blobs. | Baton text is rendered as the Markdown it is (bold, code, links, emphasis; safe, no HTML), and an owner's lead (`**Sean:**`, `**Claude:**`) becomes a labelled step. | done for baton fields, Home and an issue's fix (`Rich`, `Lead`) |
    | F18 | Home's last session is two large blobs (Sean). | The project, when and who (agent · surface · machine); what happened as a lead sentence with the rest a click away; the next action split into steps, for you and for Claude, each with its action. | done |
    | F19 | "Your next steps", ranked: drafted fixes waiting for review, then the steps batons give you, then what's blocked, then decisions. Each is a one-line title, where it's from, and one primary action (Review, Open, Decide). | "Your next steps", ranked: what blocks work first, then reviews waiting, then decisions. Each a one-line title, a one-line reason and one primary action (Review fixes, Open the decision, Resume with an agent). | done: drafted fixes to review first (the work is done and waits on your OK), then the steps batons give you, then what's blocked, then decisions; each with its button |
    | F20 | High-level health without a way to act on it (Sean). | Home's health says what's healthy and what isn't in words, and each problem carries its remedy: draft the automatic fixes, ask an agent to draft the rest, or review what's waiting. | done |
    | F21 | Health's issues are grouped by severity only, with no remedy in sight. | Grouped by what fixing takes (automatic, an agent can draft, needs your decision), each group with its bulk action; every row says which. | done: waiting, the app makes, an agent can draft, your decision, the migration; issues sharing a check are one group |
    | F22 | Remediation: fixes proposed, made, reviewed, then OK'd by you (Sean). | Automatic fixes are drafted on request, not only after a change (`draft_fixes`). Agent fixes: an agent with no tools drafts the edit, the cost shown first, the result checked again, and saved as a proposal; nothing is written until you accept (D114). | done ([D114](../plan/decisions.md#d114)): `draft_fixes`, and `agent_fix_estimate` / `agent_fix` / `agent_fix_jobs`; on the real workspace the estimate takes 0.4 s and covers 56 files (about 396k tokens) |
    | F23 | Domains & skills are hard to read; spokes belong inside their hub; foundations deserve their own treatment (Sean). | Per domain: foundations first, set apart; each hub a group that opens to its spokes, with a count; cross-cutting and unassigned skills last. Rows carry the name and a one-line description; structure replaces the tier chips. | done: foundations in their own band; a hub's row opens its sheet and its count opens its spokes (a toggle beside it, never nested); a spoke from another domain says so; on the real workspace about 95 rows show before anything is opened, not 348 |
    | F24 | Projects: better, but long; the overline repeats the whole title in capitals. | "Last time" as the overline (the title is already above); fields as Markdown with a lead and the rest a click away; the text roles from F14. | done |

### 2. Service core (`sy-service`)

A library with no Tauri dependency. The service program (item 3) runs it.

- **The file watcher:** native events through the `notify` crate, gathered over a short window.
  - Each changed path goes to `update_paths`, so only those files are read.
  - It ignores its own writes, and it records moves by ID (S6).
  - Event storms (a `git checkout`, a sync) collapse into one refresh.
  - The quiet period stops the app writing while you're still typing.
- **Change events** go to the app, which refreshes only what changed.
- **The scheduler:** nightly rebuilds and health checks, and the tool runs you schedule (D80).
  - Each run gets a minimal environment, and its whole process tree is stopped at its timeout.
  - When a scheduled tool's file changes, its schedule pauses until you review it (scenario X2).
- **Gate:** S4, notice time under 1 s.

**Done (2026-10-16):**

- **The Stage 1 carry-overs** (item 1):
  - **Process tree:** a timed-out tool now stops with everything it started. On Unix it runs as its own process group; on Windows, `taskkill /T` stops the tree.
    - Before, a child that kept the output open made the runner wait for it.
    - The test's tool starts such a child. The old code hung for 30 s; the fix takes 1.6 s.
  - **Minimal environment:** `Policy.minimal_env` keeps only the path, home, language and temporary-folder variables, so a token in the environment never reaches a scheduled tool.
  - **Backups:** the app's index folder is excluded from Time Machine, once (`tmutil addexclusion`). Checked on this Mac with `tmutil isexcluded`.
- **Targeted updates follow the walk's rules.** A file named by the watcher is read only if a full walk would read it:
  - a plain path;
  - outside `.git` and nested repositories (D86);
  - not ignored, with the ignore rules taken from the walker itself, folder by folder.
  - Before, `update_paths` would have indexed an ignored file, or one inside a nested repository.
- **`sy-service`:**
  - **`watch`:** native events through `notify` 8. Batches close after 100 ms of quiet, or 1 s after their first event. `.git` and the writer's temporary files are left out, and canonical paths are handled (macOS reports `/private/var`).
  - **`live`:** a batch becomes a targeted update. It becomes a full walk when it's over 500 paths, when the system dropped events, or when a path is a folder or unknown (a moved or deleted folder reports only itself). `Change` is the event the app will receive; its TypeScript type is generated.
  - **`schedule`:** due, waiting or paused. Runs are unattended: the person's own workspace, a minimal environment, and writes only when the schedule allows them. Approving fingerprints the manifest and the script; when either changes, the schedule pauses until it's approved again (scenario X2).
  - **`Service::start`** joins the watcher to a shared index.
- **Tests against the real file system:**
  - **S4:** a saved file is indexed 124 ms after the save on this Mac.
  - **S6:** a renamed file keeps its ID.
  - A burst of 600 new files is indexed, and a deleted folder's files are removed.
  - A changed tool pauses its schedule, and approving it again resumes it.

### 3. The service program

The always-on part, as [architecture §2](../plan/02-architecture.md#2-tray-service-sy-service) describes (D91).

- **Its own program,** running as you from login, never as an administrator:
  - **Mac:** a helper app inside the app's bundle, with its own bundle ID and no Dock icon, started by a launch agent.
  - **Windows:** a program started by a logon task.
  - Autostart is on by default, and Settings turns it off.
- **It owns the tray or menu-bar icon** ([app plan](../plan/03-app-experience.md#the-tray)), through the `tray-icon` and `muda` crates that Tauri itself uses:
  - Icon states: green, amber, red, grey when locked, and outline when it can't reach the workspace.
  - Menu: the workspace in focus, the issue count, the last session's next action, Run checks now, Lock and Open.
- **It runs item 2's watcher, scheduler and tool runner.** It holds the index; the window doesn't.
- **One copy.** The local API's socket or pipe doubles as the lock: a second copy finds the first one and exits.
- **Clean uninstall (S12).** The autostart entry goes with the app. The data folder is a cache you can delete.
- **Gate:** S9, resident cost.

**Done (2026-10-16):**

- **The program, `sy-service`:** it opens and refreshes the index, starts item 2's watcher, and re-runs the checks after each change. Requests that arrive together become one run, on a thread of its own.
- **The menu-bar icon** (`tray-icon` 0.25 and `tao` 0.37, the versions Tauri already uses):
  - On the Mac it has no Dock icon.
  - The icon is drawn in code: a dot in Unicron's status hue, with a white glyph per level (a tick, a bar, "!", a padlock, or only an outline). Each level differs in shape as well as color, and every dot holds 3:1 against both light and dark menu bars.
  - The tooltip and the menu say the counts in words.
  - Menu: the workspace, the issue counts, the newest baton's next action, Run checks now, Open, Lock (disabled until item 14) and Quit.
- **One copy:** the first copy holds a lock on a file in the data folder. A second one says it's already running and exits.
- **Autostart:** `sy-service --autostart on|off|status`. A launch agent on the Mac (it restarts after a crash, not after Quit), a logon task on Windows, and an XDG entry on Linux.
- **`sy-service --once`** checks once and prints the status, with no tray, for scripts and tests.
- **Shared settings:** the app and the service read the same `settings.json` through `sy_service::settings`.
- **On this Mac, with the live workspace:**
  - `--once` reports "Critical: 52 high, 1 medium, 1 low" (the 52 are D53's long descriptions) and the next action, in 1.5 s.
  - **S9:** the running service uses 82 MB of memory and 0% CPU while idle.
  - A second copy exits at once.
- **Not yet:** on the Mac, the service is a plain program until packaging (item 16) makes it a helper app inside the app's bundle. Notifications need that bundle identity (item 5). Opening the app works once the app is installed.

### 4. The local API, and the app as its client

How the app, and later the CLI and the agent bridge, talk to the service (D96).

- **Only you can reach it:**
  - **Mac:** a Unix socket in the app's data folder, which only you can open. Each connection's peer credentials must be your own user.
  - **Windows:** a named pipe whose access list names only you, and which refuses connections from other computers. Each client process must run as you; that check lives in `sy-os` (D92).
- **Messages:** one JSON message per line, in JSON-RPC 2.0's shape. A versioned `hello` comes first.
  - Requests and answers: overview, route, check, fixes, proposals, apply, undo.
  - Events the service pushes: changes (`Change`, from item 2), issues and lock state.
- **The app becomes a client.** Its Tauri commands forward to the API. If the service isn't running, the app starts it. Closing the window leaves the service alone.
- **Gate:** S13, only you reach the service.

**Done on Mac and Linux (2026-10-16):**

- **`api`:** JSON-RPC 2.0, one message per line. `hello` first, with version 1 (anything else before it is refused). Then `status`, `overview`, `route` and `subscribe`. Events: `change` and `status`.
- **`server`:** a Unix socket at `<data>/run/service.sock`. The folder is 0700 and the socket 0600, and each connection's peer credentials must be your user (`getpeereid` on the Mac, `SO_PEERCRED` on Linux, through `nix`). A connection that fails the check is closed before anything is read.
  - Each connection has one writer, fed by a channel, so answers and events never interleave.
  - `Client` connects, says hello, calls methods, and follows events.
- **The service serves it.** After each change it updates the last report, drops the cached router, and pushes `change`. After each check run it keeps the report and pushes `status`.
- **The app is a client.** Its `overview` command forwards to the service. When the service isn't running, the app starts it from beside its own executable. A thread relays the service's events to the window as `sy:event`, and the screens refresh on them. The app no longer opens the index or depends on the engine crates.
- **Measured on this Mac, with the live workspace and the real service:**
  - The socket is 0600, in a 0700 folder.
  - A request before `hello` is refused.
  - `overview` answers in about 1.5 ms (it was 626 ms before the checks' report was kept).
  - `route` answers in 0.5 ms once the router is loaded (14 ms for the first load, 560 ms before caching). It gives the same load set as `sy route`.
- **Tests:** the protocol (hello first, errors, notifications get no answer); `overview`'s coverage and issue order; and over a real socket the folder and socket modes, calls, refused methods, and an event reaching a subscriber.
- **Windows (2026-10-16, `sy-os`, D92):** a named pipe whose access list names only you. Remote clients are refused, the first copy claims the name, and each client process's token is checked against your user. The pipe's name comes from the data folder. A synchronous pipe can't read and write at once, so every connection now answers each request before reading the next, and a subscribed connection only receives events. The API test runs on every system in CI.

**S2, scripted (2026-10-19):** `python3 scripts/s2-live.py <test vault>` drives Obsidian through its command-line tool (Settings → General → Command line interface) while the service runs on the test vault: it types into Obsidian's own editor, saves through Obsidian's save command so the Linter runs, and renames through Obsidian, then checks the disk, the editor and the service. Five steps (typing while a fix waits, saving with a fix waiting, an edit in the app while the note is open, a fight set aside, a rename keeping its ID) and the comparison. First full run: 6 of 6. Found on the way:

- **A waiting fix that goes stale stays stuck.** Typing while a fix waits is safe: the fix refuses to write over a note that changed (compare and swap), and every typed word is kept. But the stale fix then stays waiting, and a waiting fix stops the service drafting a fresh one for that note, so the note is never fixed. **Fixed the same day:** when a changed file has moved past a waiting fix, `conform::supersede` marks that fix `superseded` (announced as an event; the app shows it as Replaced) and drafts a fresh one from the file as it is now, for every file the old fix covered. Tested: `a_fix_that_goes_stale_gives_way_to_a_fresh_one`.
- **Obsidian's Properties panel quotes a bare `yes` itself.** In Live Preview it rewrites the frontmatter, so `frontmatter.portable`'s case rarely comes from Obsidian; a hand edit to the frontmatter sticks only in Source mode. The script uses Source mode.
- **The test vault had none of the Linter's code:** the vault copy kept `.obsidian`'s settings but not the plugins. The Linter (Sean's, version 1.31.2, lint on save) was copied in from the workspace for the run.

### 5. Conformance and notifications

The flow in the [workspace model](../plan/01-workspace-model.md#outside-edits-and-conformance):

- **A changed model file is checked at once.** If a mechanical fix exists, the service drafts it as a proposal.
- **Notifications come from the service,** with the app's identity. Each carries one action, such as "Review fix," which opens the diff in the app with Accept and Reject.
- **It never fights another writer.** When the service and a plugin keep changing the same file back and forth, it stops and asks.
- **Settings → Notifications:** which events notify. Hiding the details on a locked screen is on by default.
- **Gate:** S2.

**Done on the service side (2026-10-16):**

- **`conform`:** after a check run that followed changes, the issues in the changed files that have a mechanical fix are drafted as one proposal. It's saved in the same folder the `sy` CLI uses and announced as a `proposal` event. Nothing is written until it's accepted.
  - A file that a waiting proposal already changes isn't drafted again.
  - **The fight guard:** a file changed back to how it was before one of its fixes, twice within a minute, is set aside. It gets a `contested` event and no more drafts until it's released. Your own undo through the service doesn't count.
- **API methods:** `proposals`, `proposal` (with its diff), `apply` (compare and swap, the quiet period), `undo`, `dismiss`, and `release` for a file that was set aside. A dismissed proposal stays dismissed: the store has a new `dismissed` state.
- **Tested end to end:** a changed file with `draft: yes` gives one proposal, not two. Applying it quotes the value, and undoing it puts every byte back. A plugin that undoes the fix twice gets the file set aside, and releasing it lets fixes be drafted again.
- **Found and fixed while testing:** your own undo was counted as another writer undoing the fix, so it moved the file toward being set aside.
- **Not yet:** native notifications. On the Mac they need the service inside the app's bundle (item 16); until then the app hears `proposal` and `contested` as events.
- **Native notifications built (2026-10-19)** with signing: see item 14.

### 6. Home and Projects

- **Home is the session card as a page** (D84): the last session, pending items, every project's next action, and a health summary.
- **Projects is a board of batons:** focus, next action, open decisions and blocked on.
  - They're read from each project's Live handoff through the facts engine.
  - Pending items and session history sit beside them.
- **Everything marked "Sample" today becomes real.**

**The engine side for items 6–8 and 11 (2026-10-16):**

- **`projects`:** every baton, newest first. Each comes with its project's title (its README's, else the baton's first heading) and its Live handoff fields. Live workspace: 15 batons in 8 ms.
- **`skills`:** each skill's name, description, tier, hub, domain and trigger count, read at the top level (today's form) or under `metadata` (model v1). Live: 348 skills in 7 ms.
- **`simulate`:** the load simulator's route, with each loaded file's token estimate and the total. It uses `workspace-harness.py`'s estimate (bytes ÷ 4, halves rounded to even, as Python does). Live: "dark-mode palette for this dashboard" loads 4 skills for 9,251 tokens, exactly the harness's figure. 22 ms.
- **`history`:** each check run's counts by severity, kept in a table of their own (history, not cache: kept when the index is rebuilt), the latest thousand. The service records a run after each check.
- **`impact {fact, value?}`:** a fact's impact review; with a new value, also a saved proposal (the facts engine's `fact_update`).

**The screens (2026-10-16):**

- **One door to the service:** the app's `api` command forwards a call to the local API only for methods on its allow-list (threat T2; 27 methods since the Library); anything else is refused, and that's tested. In a plain browser, the same calls answer from sample data, marked "Sample".
- **Home:**
  - "Last session" is the newest baton's last action and next action.
  - "Needs you" gathers waiting fixes, blockers and open decisions from every baton.
  - The project list is every baton, newest first.
  - Only "Recent agent jobs" is still sample (Stage 5).
- **Projects:** a board of batons. Each card shows the focus and the next action. A baton not updated for 14 days says so, in words as well as color.
- **Health:**
  - Two tabs: Issues, and Waiting fixes.
  - A waiting fix shows its diff with Accept (written through the service, compare and swap) and Reject (dismissed for good). An applied fix offers Undo.
  - Beside the tabs, a small line shows critical and high issues over the recent runs, with the same numbers in its label.
- **Domains & skills:** skills grouped by domain, foundations first, each with its tier. Above them is the load simulator: type a request to see the ordered load set, each file's token estimate and the total, the suggestions and the lenses after the work. The request and the selected skill live in the address.
- **The screens refresh on the service's events** (`change`, `status`, `proposal`, `contested`).
- **Checked in the browser, on sample data:** every screen renders with no console errors. The design-system ratchet went down from 23 class overrides to 18, and the baseline is now 18.

### 7. Health

- **One issue list,** with each fix shown as a diff, then Accept or Reject. Fixes go through the writer, so `sy undo` and the app's own undo both work.
- **Buttons for the workspace's own tools** (doctor, harness, nightly rebuild), through the tool runner, with their results as issues. **Done (2026-10-18):** Health's Tools tab lists each with its last run; Run starts it in the background (`tool_run`), its end arrives as a `tool` event, and a failed run's issues join the Issues tab. The rebuild, which writes, asks first. The vault gained `nightly.tool.json` and `workspace-doctor.tool.json`; a shell tool whose first line names bash runs under bash.
- **History and trends:** issue counts per run, kept in the index.

### 8. Domains & skills

- **Domains, then areas, hubs and spokes,** plus foundations, lenses and frameworks.
- **A skill page shows the document beside its contract:** triggers, edges, what governs it and its check status. **Done (2026-10-18):** `#/skill?path=…`, opened from a skill's sheet (Open the page). The document, read-only in the Library's live preview, beside the contract: triggers, hub, prerequisites, lenses, related, what the first trigger loads, what uses it, and its checks, with a status in the bar. A link in the document opens that skill's page, or the file in the Library. Loaded lazily with CodeMirror.
- **The load simulator:** type a request and see the ordered load set, the suggestions, the lenses that run after the work, and the token cost. It's the router behind `sy route`, which matches `skill-loadset.py` exactly (E2).

### 9. Library

- **A file tree in the workspace's own layout.**
- **An editor (CodeMirror 6, which Obsidian uses), with live preview.** It follows the editor spike's five rules:
  - each file's own line ending;
  - save with the document's exact text;
  - no lossy decoding;
  - no silent normalizing;
  - skip saves that change nothing.
- **Saving goes through the writer,** with compare and swap. If the file changed on disk meanwhile, the app shows a three-way merge.
- **Frontmatter as a form** built from the node's schema, with plain-text editing always one click away.
- **Backlinks, an outline, wikilink completion,** and a conformance badge per file.
- **A where-is-this-used panel for any fact:** its home, slots, views and plain-text mentions.
- **Gate:** S3, editor round trip.

**Built (2026-10-16):**

- **The engine (`sy-write`):**
  - `editor`: open and save by the five rules. Saving goes through `apply`, compare and swap against the hash the editor opened. A save that changes nothing writes nothing. A file changed meanwhile comes back with its current text and a merge, never overwritten. A file another app changed a moment ago is "busy", and the editor tries again.
  - `merge`: a three-way merge by lines, each line keeping its own ending. A region one side changed takes that side; both sides' same change is taken once; different changes are a conflict to choose.
  - `frontmatter::set_in` and `remove_in`: a nested key such as `metadata.tier` changes on its own line. Set then remove gives the original bytes back.
- **The model (`sy-model`):** `schema::form` builds a form from a node type's schema: text, long text, a choice, a list, comma-separated text, a date. Flags, numbers and nested objects stay plain text.
- **The service:** `files`, `file` (the text or why it's read-only, the node, its issues and its form), `save`, `frontmatter` (one key changed in the editor's text, or the text's values) and `backlinks`. All are refused while locked. A file whose last change was the Library's own save needs no quiet period before the next one.
- **The screen:**
  - A file tree in the workspace's layout, with a filter, and a dot on files with issues.
  - The editor: live preview (markup hidden except on the lines being edited), wikilinks that ⌘-click open, and `[[` completion. Frontmatter and code have their own styles. A file with mixed line endings shows a quiet notice.
  - Saving: after a pause in typing and on ⌘S. The status says what happened. A file changed on disk opens the merge: keep yours, the disk's or both, per place.
  - The inspector: Properties (the form, other fields as text, and "Where it's used" for a fact: its home, slots, views and mentions), Outline, Links (linked from, and links out with any not found) and Checks (issues and any waiting fix).
  - CodeMirror loads when the Library first opens, so the app's first load stays at 675 KB.
- **S3, editor round trip:**
  - The service: the 14 decodable edge cases open and save with no byte changed; the invalid file opens read-only.
  - The editor: the same edge cases through `docState` and `readBack`, plus an edit and its undo. Over the live workspace, 23,237 text files: 0 changed.
  - Run it: `npm test` in `app`, and with `S3_ROOT=<folder>` for a whole folder (counts only).
- **Checked in the browser on sample data:** a form change rewrote only the `tier` line and saved; the merge kept the disk's wording and saved; `[[lead` completed and closed the link; the outline skipped a `#` inside code.
- **Facts in the text too:** the inspector lists the file's `sy:fact` slots ("Facts in this file"), each with where it's used and a way into the impact review (item 11).

### 10. The 2D graph

- **Sigma.js with Graphology** (WebGL), as the architecture settled.
- **Layout:** domains are regions and areas are clusters, with spokes around their hub. Filters by type, domain, freshness and issues.
- **Edge colors by kind,** always with a label or pattern as well, never color alone.
- **Every graph has a list version** with the same information (S10).

**Built (2026-10-16):**

- **The engine:** `graph`, typed files as nodes (label, type, tier, domain, area, hub, when changed, issues) and the links and frontmatter relations between them. Each target is resolved to a file by the names a link can use: path, base name, skill folder or ID, or a relative path. Targets that name no typed file are counted, not drawn (dangling links are the checks' business).
- **Sigma 3, not 4:** npm now serves Sigma 4, whose style system is new and state-based. The graph uses Sigma 3, the mature API (reducers, arrow and line programs). The graph is one component, so moving to 4 later is a contained change.
- **Layout (`app/src/lib/graph.ts`, tested in Node):** each region (the domain, or else the top folder) is a disc; each area is a cluster inside it; each hub sits with its spokes in a ring, a chain of hubs sharing the root's ring; the rest share a sunflower. Discs are packed without overlap, largest first. The same input always gives the same picture.
- **Filters:** types, region, changed within a week, a month or 90 days, and only files with issues. Filters and the selection change what's drawn, never the layout. Find selects the first match; in the list it filters.
- **Edges never rest on color alone:** relations are arrows and links are plain thin lines; a selected node's relations carry their kind as a label; the legend shows each kind's color, pattern and words; the inspector and the list say every edge in words. Colors come from Unicron's hue angles, converted from OKLCH for WebGL.
- **Selecting a node** highlights it and its neighbors, fades the rest, moves the camera there, and shows its type, region, hub, issues, and each edge in words; each is a way to move along it, and one button opens the file in the Library.
- **The list version (S10):** the same nodes with type, region, links out and in, and issues, with the same filters, by keyboard. The canvas tells screen readers the list has the same information.
- **Live numbers:** 1,914 nodes, 5,050 edges (397 targets unresolved), 33 regions; read in 12 ms; laid out in 13 ms. The layout first missed 8 nodes in hub chains and cycles; fixed and tested.
- **Loaded on demand (D81):** the graph is a 182 KB chunk that loads when it first opens.
- **Checked in the browser on sample data:** dark and light themes, selecting by find, the highlighted neighborhood with relation labels, and the list.

### 11. Impact review

- **The review as a screen:** a fact's new value, then the slots and views that update, the mentions found, and the history entries left alone. Accept applies it as one proposal.
- **Gate:** S5, fact consistency.

**Built (2026-10-16):**

- **History is left alone (model §7.3):** the review now lists mentions in history apart from the live ones: session and archive nodes, decision memories, `## History` sections and `sy:pinned` regions. Fact changes never touch them. `sy facts impact` prints them too. (Markers don't nest, so a slot can't sit inside `sy:pinned`; history is the plain text there.)
- **The screen:** a sheet, opened from the Library wherever a fact shows: a form field's "Where it's used", or the "Facts in this file" list read from the text's slots. It shows the current value and its reach, then the new value's review: the diff, what updates (home, slots, views), the mentions to check by hand, and the history left alone. Accept applies it as one proposal through the writer, with Undo in the notice; Back or closing dismisses the saved proposal.
- **Live preview shows fact slots as their value,** marked as a fact, with the markers back on the line being edited.
- **S5, fact consistency:** through the service's API, a JSON home with its slot, and a baton home with its slot and a view, are each reviewed, saved and applied. Afterwards the checks find no slot or view that disagrees with its home: 0.
- **Checked in the browser on sample data:** the reach, the review and Accept.

### 12. Region and formats

- **Detected from the OS's own settings on first run,** with no prompts and no location lookups (W11).
- **Changeable per device.** Files keep the standard forms; only the display changes.
- **Gate:** S7, value round trip.

**Detection and formats done (2026-10-16):**

- **`sy_service::region`:** the locale and time zone come from the system's own settings: the Mac's `AppleLocale` (a separately chosen region, such as US English with UK formats, wins), Windows' `LocaleName`, or the locale variables elsewhere. The time zone comes from `TZ` or `/etc/localtime`. There are no prompts and no location lookups.
  - `region` in `settings.json` overrides it per device, if it's a well-formed BCP 47 tag. Otherwise the system's, else `en-US`.
  - The API's `region` method says which it is and where it came from. This Mac: `en-US`, America/Los_Angeles, from the system.
- **`app/src/lib/format.ts`:** dates, date-times and plain decimals shown in the locale and read back. Date-times are read by walking the locale's own pattern, so the zone is found wherever it sits (Chinese puts it between the date and the time). Numbers keep every digit: no rounding through floats. Every locale gets the Gregorian calendar in its own digits and order; Persian and Saudi Arabic default to other calendars, which are out of scope for now.
- **S7, value round trip** (`npm test`, in CI): 12 locales, among them Arabic and Persian digits; 4 dates, 3 date-times in 4 time zones (same instant back), and 8 numbers (same digits back). All pass. Changing the region changes no file by construction: the region only reaches the display.

### 13. Agent apps, read-only

- **Detection from the surface catalog,** on Mac and Windows: what's installed, what each app reads, and what's missing.
- **Nothing is written.** Writes are the Surface installer's job in Stage 3.
- **Gate:** S8.

**Detection done (2026-10-16):**

- **`sy-surface`** ports `scripts/surface-probe.py` rule for rule:
  - app bundles in `/Applications`, with their version from `Info.plist`;
  - commands on PATH (Windows' `PATHEXT` included);
  - paths with `~`, `$NAME`, `${NAME}` and, on Windows, `%NAME%` expanded;
  - editor extensions in VS Code, VS Code Insiders, Cursor and Windsurf;
  - localhost endpoints, only when asked.
- **Each place an app reads is checked for existence, size or entry count, and its size limit.** Files are never opened. Project locations are per workspace, so they're left to the Agent apps screen.
- **`sy surfaces [--endpoints] [--json]`** and the API's `agent_apps` method. The catalog ships inside the program.
- **The Agent apps screen:** the apps found here, then the rest. Each shows how it's found and every place it reads, with existence, size and any size-limit warning. A button checks local model ports, only when pressed. It says plainly that nothing is changed.
- **Settings:**
  - Region and formats: the effective locale and time zone and where they came from, a preview of today's date and a number in that locale, and an override for this device (a BCP 47 tag, checked).
  - Starting at login: a switch.
  - Security: the lock's state. Until signing, it says the lock is built and waiting, that nothing is locked, and that saved fixes aren't encrypted.
  - New service methods: `settings`, `set_region` and `autostart`. They change only the app's own settings, never the workspace, and they're on the app's allow-list.
- **Found in the browser check:** the preview showed tomorrow's date in the evening, because it took the date in UTC. It now uses the device's date.
- **[`scripts/surface-parity.py`](../../scripts/surface-parity.py) on this Mac:** 39 apps (10 found here), 59 detection rules and 34 read locations compared with the Python probe, 0 differences. It prints counts only, because which apps are installed is a machine detail.

### 14. Unlock and lock

D72's unlock, built now (D93), so Stage 4's access process inherits a tested one.

- **The device data key:** an `age` X25519 identity (D73), held by the system's security hardware where it can be:
  - **Mac:** a data-protection keychain item that requires the current Touch ID set, with the device password as fallback.
  - **Windows:** a Windows Hello passkey with PRF; its output is the key. Its PIN works without a camera or fingerprint reader.
  - The native calls live in `sy-os`, the one crate allowed `unsafe` (D92).
- **What it guards in Stage 2 (D97):** saved proposals and undo records, encrypted to the key. Writing needs only the public half, so the service saves them while locked. Reading them needs an unlock.
- **The service holds the key in memory only while unlocked.** Locking drops it.
- **While locked,** the window shows only the lock. Background work goes on where it needs no key: indexing, checks and notifications without details ([security plan](../plan/06-security.md#unlocking-on-desktops)).
- **Settings → Security:**
  - lock after idle time (15 minutes by default; 1 minute to 8 hours);
  - lock when the screen locks, the computer sleeps or the user switches;
  - hide notification details while locked;
  - Lock now, from the tray menu and with `sy lock`.
- **Blocked in part:**
  - **Mac:** keychain items bound to Touch ID need an App ID entitlement, so the app must be signed with an Apple team. A free development team (signing in to Xcode with an Apple ID) may be enough on Sean's own machines; that's tried first. The membership is still stuck with Apple support.
  - **Windows:** waits for D72's Hello spike on the Windows PC, which compares PRF with the other Hello routes.
- **Gate:** S14 and scenario X8.

**Signed with a free team (2026-10-19):** the Mac app is signed with Sean's free personal team (`scripts/sign-mac.py`, [mac-bundle.md](mac-bundle.md)). Built on it, in `sy-os`'s new `mac` module and the service:

- **Native notifications** (item 5): a drafted fix and a file set aside each post one, with the app's identity, from the service. A click opens the item in the app: the notification's identifier is its `sy-app://` link (D107), so a second one about the same fix replaces the first. The text names the kind of event, never the workspace's text, unless Settings' `notification_details` is on and the service is unlocked (T3). `notifications` turns them off. macOS asks once to allow them. Tested: what each event says and opens (`notices`).
- **The login item:** from the app's bundle, starting at login registers the helper through `SMAppService`, listed with the app's name in System Settings → General → Login Items; a launch agent left from before is removed so two copies never start. A development build still writes the launch agent. Uninstalling unregisters it (S12).
- **The lock's signals:** the screen locking and the Mac going to sleep lock the service. They wait on a key: without a provider the lock is unavailable, so nothing happens yet.
- **Not yet: the Touch ID key.** A data-protection keychain item bound to the current Touch ID set needs the app's identifier entitlement, which only a provisioning profile grants: a team-signed probe gets `-34018`. A free team's profile means registering the app's identifier and the Mac with the team, and free profiles expire after a short time; a paid membership's last a year. Sean decides which.

**Done without signing (2026-10-16):**

- **Sealed proposals (D97, `sy_write::store`):** a sealed store encrypts each proposal's file text with `age` (D73) to the device data key's public half. The ID, title, paths and hashes stay readable, so waiting proposals can be listed while locked. Reading the text needs the key, and the hashes still check it once open. Another key can't open it, and updating an opened proposal seals it again.
- **`sy_service::lock`:**
  - **`KeyProvider`:** the interface the Mac keychain and Windows Hello providers implement: the key's public half, and the key after the system's check.
  - **`Lock`:** locked from the start when there's a provider. It locks on request and after the idle timeout (15 minutes by default, clamped to 1 minute–8 hours). Activity restarts the timer.
  - **Without a provider, the lock is unavailable and nothing is locked.** Nothing pretends to be protected before signing makes the real providers possible.
  - `UncheckedKey` is for tests only: it holds a key in memory with no check.
- **The API:** `lock_state`, `lock`, `unlock` and `activity`.
  - While locked, every other method that shows or changes workspace content is refused with its own error code, and events go out without their data.
  - Sealed proposals open only with the unlocked key, for `proposal`, `apply` and `undo`.
- **Tested end to end:** locked from the start (`overview` refused, `status` answers). Unlocked, a drafted fix is saved with its text sealed on disk and its diff shown. Locked again, the diff is refused and change events lose their details. Unlocked, the fix applies.
- **Found:** `age` 0.12 has a `tag` recipient for P-256 keys in hardware. The Mac's Secure Enclave holds P-256 keys, so a tag recipient may let the device key never leave the enclave. To weigh when the Mac provider is tied in; D73's X25519 is what's built.
- **Waiting on signing:** the Mac provider (a keychain item bound to the current Touch ID set needs an App ID), the Windows provider (D72's Hello spike on the Windows PC), and the system's screen-lock and sleep signals. Then the tray's Lock item, and `sy lock`.
- **To watch:** one Windows CI run hung in `a_saved_file_is_indexed_within_a_second`, blocked on the index lock. The next three Windows runs passed. The test now takes the lock with a deadline and logs each batch, so a repeat fails with a message instead of hanging, and CI jobs time out.

### 15. Windows parity

- **Every exit test on the Windows PC.** Tell Sean before starting.
- **CI builds the Windows app and service,** not only the engine. **Built (2026-10-18):** the `Desktop app (Windows)` job tests `sy-app`, builds the unsigned debug app (`npm run tauri build -- --debug --no-bundle`) and the service, and keeps them for a week as the `sy-windows-unsigned-debug` artifact, to try on the Windows PC.

### 16. Release

- **Signed builds** for both systems. Sean decides how at this item (D94).
- **The Tauri updater** for the app, and the service updated with it, with its signing key kept outside the repo.
- **Uninstall checked** on both systems (S12). **Rehearsal built (2026-10-18):** the unsigned Mac bundle carries the service as a helper app, and `scripts/leftovers.py` is S12's check; see [mac-bundle.md](mac-bundle.md). It already finds the web view's two folders outside the data folder, which the uninstaller must remove.

### 17. Stage 2 scorecard

- **S2's session tools (2026-10-18):** `scripts/s2-roundtrip.py` makes the test vault from T1b (`make`), points the service at it and back (`point`, `restore`), and compares it afterwards (`compare --intended …`); the scorecard reads the result, counts only. The vault is made: `~/Projects/synapse-sandbox/s2-vault`.

- **S2–S14 join `scripts/scorecard.py`.** The automated ones run on every scorecard run; S1 and S11 are recorded from Sean's use and the Windows PC.

**Built (2026-10-16):** `python3 scripts/scorecard.py --stage 2 --snapshot <dir>` runs each automated test and says what the rest wait for. A test that waits isn't counted as a pass or a failure; the run fails only on a failure. First run, on T1b (engine `756b489`):

| # | Result | Measure |
|---|---|---|
| S2 | pass | scripted with Obsidian 1.14 and Sean's Linter (`scripts/s2-live.py`, 2026-10-19): 6 of 6 steps, 0 files changed outside the intended edits |
| S3 | pass | 0 bytes changed: 14 edge cases in the service; 1,980 T1b files and the edge cases in the editor |
| S4 | pass | 121 ms from a save to the index |
| S5 | pass | 0 out of date after applying reviews through the API |
| S6 | pass | 100%: a renamed file keeps its ID |
| S7 | pass | 100% identical over 12 locales and 4 time zones |
| S8 | pass | 0 writes; 39 apps, 10 found here, 0 differences from the Python probe |
| S9 | pass | 82 MB, 0.0% CPU, idle for 20 s |
| S10 | pass | axe-core: 0 serious on 26 screens in 2 themes; Sean's keyboard and VoiceOver walk-through, 2026-10-19: zero issues ([manual-checks.json](manual-checks.json)) |
| S11 | waiting | CI's Windows job passes; the Windows PC waits for PC time |
| S12 | waiting | packaging and the uninstaller (item 16) |
| S13 | pass | hello first, the socket's modes, the peer's user; refused from a second account (`nobody`), 2026-10-19 ([manual-checks.json](manual-checks.json)) |
| S14 | pass | with a test key; Touch ID and Hello wait for signing |

S1 (daily use) is Sean's own tally over two weeks.

**S10's automated half (2026-10-16, axe-core 4.14 with Sean's OK):**

- **`npm run a11y`** (`app/scripts/a11y.mjs`) runs axe-core on 14 screen states in light and dark: every place, a file open in the Library, a node selected and the list in the graph, waiting fixes in Health, and the command palette. It drives the Chrome already on the machine over its DevTools protocol, so no browser is downloaded; GitHub's Linux runner has one, and CI runs it after the build. The gate is WCAG 2.2 A and AA: a serious or critical finding fails.
- **First run: 14 serious findings, two kinds, both fixed:**
  - `nested-interactive` on six screens: lists marked as listboxes whose rows held buttons. A list that drives a detail panel is now a plain list whose selected row's button says `aria-current`.
  - `scrollable-region-focusable` on the Library: the editor's text is in the tab order, and now says so.
- **Also fixed:** the graph used to take the whole page down where WebGL isn't available. It now says so and offers the list. CI draws it with WebGL in software.
- **Now: 0 findings on all 28 screen states,** color contrast included.
- **APCA is primary for contrast, WCAG the fallback (Sean, 2026-10-17):**
  - **How:** `apca-check` (Stack Exchange, MIT) adds APCA rules to axe, on the reference `apca-w3` 0.1.9. The gate is APCA Bronze, APCA's minimum: Lc 75 for text under 16px, 60 from 16px, 45 from 32px. It's at or above the vault's floors everywhere. axe's WCAG ratio still runs and reports as the fallback; APCA Silver+ reports as the target. Neither checks non-text contrast (borders, icons, focus rings), which stays with the visual review.
  - **Licenses:** `apca-w3` (Limited W3 License) and `colorparsley` (AGPL v3) are licensed for checking web content. They're dev-only: bundled into the page under test by `app/scripts/apca-entry.js`, never imported by the app or shipped. An APCA feature inside the app would need a closer look at those terms first.
  - **First run: 365 elements under Bronze on 27 of 28 screen states, while WCAG passed every one.** The causes and fixes, all in the app's extension layer (`app/src/app-extension.css`), measured with the reference code:
    - Dark muted text, Unicron's `neutral.400`: WCAG 7.7:1, but Lc 49-52 at 11-14px. Now `neutral.200`: Lc 86 or more on every surface, with normal text still clearly brighter (Lc 105). `neutral.300` was tried first; it missed by one point on accent surfaces (the shortcut badges, selected rows). This joins the light-mode correction already proposed upstream in snds/unicron#6; the APCA numbers and the `neutral.200` proposal were posted there on 2026-10-17.
    - The app's status colors: text Lc 63-71 on their tinted surfaces. Now Lc 77 or more light and 81 or more dark.
    - Counts dimmed with `opacity-75` in tab labels: no longer dimmed.
  - **Now:** APCA Bronze 0 below, WCAG fallback 0. Silver+ finds 1,198 elements below its table, almost all because Silver allows no text under 14px and asks Lc 100 at 14px. That's the type scale, for Sean's UI review, not a color fix.
  - **Couldn't be measured: 216 elements,** mostly text beside an icon, graph list rows under the sticky header, and one-character numbers. They use the same color pairs as measured ones. `--out` lists each with its reason.
- **Not a pass yet:** automated rules find about a third of real problems. The scorecard keeps S10 waiting until a person has done every action by keyboard and a screen-reader pass.
- **Passed 2026-10-19:** Sean did every action by keyboard and the VoiceOver pass, following the checklist, and found zero issues. The result is in [manual-checks.json](manual-checks.json), which the scorecard reads beside the automated run.
- **A testing trap found on the way:** a query string before the `#` (a cache-buster) is read by the router as part of a route's own parameters. The app never has one; the checks no longer use one.

## Decisions (2026-10-16)

| # | Decision | Why | Alternatives |
|---|---|---|---|
| D91 | **Sean's choice:** the tray service is a separate process from Stage 2, as architecture §2 describes. It's its own program in `sy-service`, running as you from login: a helper app in the app's bundle started by a launch agent on the Mac, a logon task on Windows. It owns the tray icon and menu, the watcher, the scheduler, the tool runner and notifications, and it holds the index. The desktop app is its window, a client of the local API (D96). The access process stays separate again (Stage 4). | The always-on parts stay small and keep running with no window open, and the web view is never resident. The CLI and the agent bridge (Stage 5) will use the same API. | The service inside the app's process, until something outside needs it (proposed first) |
| D92 | **Approved by Sean:** one crate, `sy-os`, may use `unsafe` to call the operating system: Touch ID and Windows Hello, the named pipe's access list and client check, the title bar's double-click setting, and Windows job objects. Each `unsafe` block is small and says why it's sound, and the security review reads every one. Every other crate keeps `unsafe` forbidden. It uses maintained bindings: the `objc2` crates and Microsoft's `windows` crate. | These operating-system features have no safe API. The old rule already blocked the title bar fix. | `unsafe` allowed per crate as needed; or none of these features |
| D93 | **Sean's choice:** Stage 2 builds D72's key-guarding unlock. A device data key, an `age` X25519 identity (D73), is held in a data-protection keychain item that requires the current Touch ID set on the Mac, and behind a Windows Hello passkey with PRF on Windows. The service keeps it in memory only while unlocked. Stage 4's access process builds on the same unlock. | Stage 4 inherits a tested unlock, and the lock guards real data from the start (D97). | A lock on the window only, with no keys until Stage 4 (proposed first) |
| D94 | **Sean: decide later,** at item 16. On the table: Mac Developer ID and notarization, once the Apple Developer membership is sorted; Windows through Microsoft's Artifact Signing (about $9.99 a month, open to individuals in the US, billed from the moment the account exists), or a commercial certificate (about $150–300 a year). The updater's signing key lives outside the repo. | "Done means" requires a signed release. | — |
| D95 | **Approved by Sean 2026-10-16:** the access module's optional Watch phase moves to Stage 4. | Stage 2 is already about 12 weeks. Watch needs the access process's design. | Build Watch in Stage 2, as the roadmap allows |
| D96 | **Approved by Sean 2026-10-16:** the local API is one JSON message per line, in JSON-RPC 2.0's shape, over a Unix socket in the app's data folder on the Mac and a named pipe on Windows. Every connection must come from the same user on the same computer: the socket's peer credentials, and the pipe's access list, client check and refusal of remote clients. A versioned `hello` comes first, and the service pushes change, issue and lock events. | One API for the app, the CLI and the agent bridge. MCP uses JSON-RPC 2.0, so the bridge reuses its shapes. Plain lines are easy to test and inspect. | A local HTTP server (a port any local program can reach); gRPC |
| D97 | **Approved by Sean 2026-10-16:** in Stage 2 the device data key guards saved proposals and undo records, encrypted with `age`. Writing needs only the public half, so the service saves them while locked; reading needs an unlock. The index stays readable while locked, because checks and notifications keep running then (the security plan); it stays user-only and out of backups. | They hold workspace text and are read rarely. Encrypting the index would stop search and checks while locked. | Encrypt the index too (SQLCipher) |

## What you'll be asked for

Step by step, with what counts as a pass: the Stage 2 checklist in Sean's workspace, beside this project's baton (the [README](../../README.md) links it).

- ~~Approve D95–D97.~~ Approved 2026-10-16.
- **Your UI feedback,** before the screens are rebuilt (item 1).
- **An Apple team for the Mac unlock (item 14):** first, try signing in to Xcode with your Apple ID for a free development team. Otherwise the membership, still with Apple support.
- **Windows PC time** for D72's Hello spike (item 14) and item 15. You'll be told before it starts.
- **How to sign releases,** at item 16 (D94).
- **At the end:** two weeks of using the app daily (S1), and say what's missing.
