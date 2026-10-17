# Stage 2: App and tray

**Goal:** see and manage the workspace without asking an agent. The goal comes from the [roadmap](../plan/07-roadmap.md#stage-2-app-and-tray). Size: 8–10 focused weeks; this plan sizes it at about 10.

**Status:** planned 2026-10-16, on Sean's go. Decisions D91–D95 are proposed below. Work starts with the items that hold under any outcome of them.

- **Item 1, in progress:** the Stage 1 carry-overs and the [Stage 2 security review](security-review.md) are done (2026-10-16): nine threats, three closed, the rest with their items. Unicron 0.2 and Sean's UI feedback are next.
- **Item 2, the library is done (2026-10-16):** the watcher, live index and scheduler in `sy-service`. The app wires it in with item 3. Details under item 2.

**TL;DR:**

- **A resident app:** a tray or menu-bar icon that is always on. It watches the workspace, checks each change, and offers fixes as diffs you accept or reject.
- **Six screens:** Home, Projects, Health, Domains & skills (with the load simulator), Library (with an editor), and the 2D graph.
- **Plus:** the impact review, region and formats, a read-only Agent apps screen, and an app lock with Touch ID or Windows Hello.
- **Done when:**
  - you check status in the app for two weeks instead of asking an agent;
  - Obsidian edits round-trip with no corruption;
  - Windows matches the Mac.

## What Stage 1 and the shell already give

| Piece | Where | Used by |
|---|---|---|
| The index, checks, router, facts engine and writer, with E1–E8 passing | `crates/`, [Stage 1 scorecard](../stage-1/scorecard.md) | Every item |
| Targeted index updates (`update_paths`), as a file watcher needs | `sy-index` | 2 |
| Mechanical fixes as proposals, saved, applied whole and undone | `sy-check/fixes`, `sy-write` | 4, 6 |
| Impact review for a fact, with a proposal for a new value | `sy-check/fixes::fact_update` | 8, 10 |
| The app shell: Tauri 2, routes, one engine command (`overview`), live Home and Health, the title bar, generated types | `app/` ([app/README.md](../../app/README.md)) | 3–13 |
| Unicron 0.1.0, the shared design system, and the `dsa` ratchet in CI (D89, D90) | `app/` | 5–13 |
| The surface catalog: 39 agent apps, 11 verified on macOS | `catalog/surfaces.json` | 12 |
| The editor and watch-guard spikes' rules (byte safety, quiet period, compare and swap, Linter-clean output) | `spikes/` | 4, 8 |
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
| S9 | **Resident cost** | The app with its window closed: memory, and CPU while idle | under 100 MB; under 1% CPU (starting gates) |
| S10 | **Accessibility** | Every action by keyboard; automated accessibility checks on every screen; a list version of the graph | 0 serious issues |
| S11 | **Windows parity** | Every test above on the Windows PC, plus the whole suite in CI | passes |
| S12 | **Clean uninstall** | After uninstalling: autostart entries and files left outside the app's data folder | 0 |

Plus the usual "done means": the security review updated, docs that match the build, and a **signed release**. Signing waits on D94 and, for the Mac, on the Apple Developer membership.

## Work items

| # | Item | Where | Depends on | Size (days) |
|---|---|---|---|---|
| 1 | **Stage start:** security review, the Stage 1 carry-overs, Unicron 0.2, Sean's UI feedback | docs, `app/` | — | 2 |
| 2 | **Service core:** watcher, live index, change events, scheduler | `sy-service` (new) | — | 6 |
| 3 | **The resident app:** tray, window lifecycle, autostart, one instance | `app/src-tauri` | 2, D91 | 4 |
| 4 | **Conformance and notifications** | `sy-service`, `app/` | 2, 3 | 4 |
| 5 | **Home and Projects** | `app/` | 2 | 3 |
| 6 | **Health:** fixes as diffs, tool runs, history | `app/` | 2 | 2 |
| 7 | **Domains & skills** with the load simulator | `app/` | — | 4 |
| 8 | **Library:** tree, editor, frontmatter form, where-is-this-used | `app/` | 2 | 5 |
| 9 | **The 2D graph,** with its list version | `app/` | — | 3 |
| 10 | **Impact review** | `app/` | 8 | 2 |
| 11 | **Region and formats** | `sy-model`, `app/` | — | 2 |
| 12 | **Agent apps,** read-only | `sy-surface` (new), `app/` | — | 2 |
| 13 | **App lock** and Settings → Security | `sy-os` (new), `app/` | 3, D92, D93 | 3 |
| 14 | **Windows parity** on the Windows PC | all | 3–13 | 3 |
| 15 | **Release:** signed builds, updater, uninstall | CI | 3, D94 | 2 |
| 16 | **Stage 2 scorecard** | `scripts/` | 2–13 | 2 |
| | **Total** | | | **49 days, about 10 weeks** |

```mermaid
flowchart LR
  I1["1 Stage start"] --> I2["2 Service core"]
  I2 --> I3["3 Resident app"]
  I2 --> I5["5 Home, Projects"]
  I2 --> I6["6 Health"]
  I2 --> I8["8 Library"]
  I3 --> I4["4 Conformance"]
  I2 --> I4
  I8 --> I10["10 Impact review"]
  I3 --> I13["13 App lock"]
  I3 --> I15["15 Release"]
  I7["7 Domains & skills"]
  I9["9 Graph"]
  I11["11 Region"]
  I12["12 Agent apps"]
  I13 --> I14["14 Windows parity"]
  I4 --> I14
  I14 --> I16["16 Scorecard"]
```

_Arrows mean "needs". Items 7, 9, 11 and 12 need only what Stage 1 built, so they can run any time._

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
- **Sean's UI feedback,** taken before the screens are rebuilt.

### 2. Service core (`sy-service`)

A library with no Tauri dependency, so it can run inside the app (D91) or, later, as its own process.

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

### 3. The resident app

- **Tray or menu-bar icon,** following the [app plan](../plan/03-app-experience.md#the-tray):
  - Icon states: green, amber, red, grey when locked, and outline when the service isn't running.
  - Menu: the workspace in focus, the issue count, the last session's next action, Run checks now, Lock and Open.
- **Closing the window keeps the service running** and releases the web view (D91).
- **Starts at login,** as you: a launch agent on the Mac, a logon task on Windows. It's on by default, and Settings turns it off.
- **One instance.** A second launch brings the first one forward.
- **Clean uninstall (S12).** The autostart entry goes with the app. The data folder is a cache you can delete.
- **Gate:** S9, resident cost.

### 4. Conformance and notifications

The flow in the [workspace model](../plan/01-workspace-model.md#outside-edits-and-conformance):

- A changed model file is checked at once.
- If a mechanical fix exists, it's drafted as a proposal.
- **A notification carries one action,** such as "Review fix," which opens the diff with Accept and Reject.
- **The app never fights another writer.** When it and a plugin keep changing the same file back and forth, it stops and asks.
- **Settings → Notifications:** which events notify. Hiding the details on a locked screen is on by default.
- **Gate:** S2.

### 5. Home and Projects

- **Home is the session card as a page** (D84): the last session, pending items, every project's next action, and a health summary.
- **Projects is a board of batons:** focus, next action, open decisions and blocked on.
  - They're read from each project's Live handoff through the facts engine.
  - Pending items and session history sit beside them.
- **Everything marked "Sample" today becomes real.**

### 6. Health

- **One issue list,** with each fix shown as a diff, then Accept or Reject. Fixes go through the writer, so `sy undo` and the app's own undo both work.
- **Buttons for the workspace's own tools** (doctor, harness, nightly rebuild), through the tool runner, with their results as issues.
- **History and trends:** issue counts per run, kept in the index.

### 7. Domains & skills

- **Domains, then areas, hubs and spokes,** plus foundations, lenses and frameworks.
- **A skill page shows the document beside its contract:** triggers, edges, what governs it and its check status.
- **The load simulator:** type a request and see the ordered load set, the suggestions, the lenses that run after the work, and the token cost. It's the router behind `sy route`, which matches `skill-loadset.py` exactly (E2).

### 8. Library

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

### 9. The 2D graph

- **Sigma.js with Graphology** (WebGL), as the architecture settled.
- **Layout:** domains are regions and areas are clusters, with spokes around their hub. Filters by type, domain, freshness and issues.
- **Edge colors by kind,** always with a label or pattern as well, never color alone.
- **Every graph has a list version** with the same information (S10).

### 10. Impact review

- **The review as a screen:** a fact's new value, then the slots and views that update, the mentions found, and the history entries left alone. Accept applies it as one proposal.
- **Gate:** S5, fact consistency.

### 11. Region and formats

- **Detected from the OS's own settings on first run,** with no prompts and no location lookups (W11).
- **Changeable per device.** Files keep the standard forms; only the display changes.
- **Gate:** S7, value round trip.

### 12. Agent apps, read-only

- **Detection from the surface catalog,** on Mac and Windows: what's installed, what each app reads, and what's missing.
- **Nothing is written.** Writes are the Surface installer's job in Stage 3.
- **Gate:** S8.

### 13. App lock and Settings → Security

- **A lock on the window (D93):** Touch ID or the Mac's password, and Windows Hello or its PIN.
- **Settings → Security:**
  - lock after idle time (15 minutes by default; 1 minute to 8 hours);
  - lock when the screen locks or the computer sleeps;
  - hide notification details.
- **The native calls live in `sy-os`,** the one crate allowed `unsafe` (D92).
- **Gate:** scenario X8.

### 14. Windows parity

- **Every exit test on the Windows PC.** Tell Sean before starting.
- **CI builds the Windows app,** not only the engine.

### 15. Release

- **Signed builds** for both systems (D94).
- **The Tauri updater,** with its signing key kept outside the repo.
- **Uninstall checked** on both systems (S12).

### 16. Stage 2 scorecard

- **S2–S12 join `scripts/scorecard.py`.** The automated ones run on every scorecard run; S1 and S11 are recorded from Sean's use and the Windows PC.

## Decisions (proposed 2026-10-16)

| # | Proposal | Why | Alternatives |
|---|---|---|---|
| D91 | **The tray service runs inside the app's process in Stage 2.** One program stays resident in the menu bar or system tray. Closing the window keeps the tray, watcher and scheduler running and releases the web view. The service's code is its own crate (`sy-service`) with no Tauri dependency, so it can move into a separate process later. That happens when something outside the app needs a running service: the agent bridge (Stage 5) or the CLI. The access process stays separate (Stage 4). | Architecture §2's separate process needs a local API with caller checks, two programs to sign, and a launch agent of its own. In Stage 2 nothing outside the app talks to the service. On the Mac, notifications must come from an app bundle. The secrets boundary, the reason for a separate process, arrives with the access process. | A separate service process now, as architecture §2 describes |
| D92 | **One crate, `sy-os`, may use `unsafe`** to call the operating system: Touch ID and Windows Hello, the title bar's double-click setting, and Windows job objects. Each `unsafe` block is small and says why it's sound, and the security review reads every one. Every other crate keeps `unsafe` forbidden. It uses maintained bindings: the `objc2` crates and Microsoft's `windows` crate. | Stage 2's operating-system features have no safe API. The current rule already blocked the title bar fix. | `unsafe` allowed per crate as needed; or no Touch ID or Hello until a safe crate exists |
| D93 | **Stage 2's app lock is a lock on the window.** Touch ID (with the password as fallback) through LocalAuthentication on the Mac; Windows Hello through `UserConsentVerifier` on Windows. It guards no keys yet, because nothing secret exists until Stage 4. D72's keychain items and Hello passkeys arrive with the access process. | Scenario X8 needs a lock now. Building key protection before there are keys is premature. | Build D72's key-guarding unlock in Stage 2 |
| D94 | **Releases are signed on both systems.** Mac: Developer ID and notarization, which waits for the Apple Developer membership (blocked). Windows: Microsoft's Artifact Signing: about $9.99 a month, open to individuals in the US and Canada, and billed from the moment the account exists. Check its current terms before signing up. Until both exist, builds are marked unsigned and stay on Sean's machines. The updater's own signing key lives outside the repo, in Sean's secret store. | "Done means" requires a signed release. Artifact Signing is the cheapest trusted route on Windows. | A commercial OV certificate for Windows (about $150–300 a year) |
| D95 | **The access module's optional Watch phase moves to Stage 4.** | Stage 2 is already about 10 weeks. Watch needs the access process's design. | Build Watch in Stage 2, as the roadmap allows |

## What you'll be asked for

- **Approve D91–D95.** Items 2, 5–12 and 16 don't wait for them.
- **Your UI feedback,** before the screens are rebuilt (item 1).
- **Windows PC time** for item 14. You'll be told before it starts.
- **The Apple Developer membership,** for a signed Mac release (D94).
- **At the end:** two weeks of using the app daily (S1), and say what's missing.
