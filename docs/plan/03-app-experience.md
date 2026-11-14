---
title: Synapse — App experience
type: plan
project: 26-synapse
status: draft
updated: 2026-10-19
---

# App experience

**TL;DR:** The tray tells you when something needs attention. The window lets you see and manage the whole workspace: notes, the graph, domains and skills, health, projects, personas, integrations and agents. Creating and importing workspaces are guided flows. Anything an agent proposes comes back for your OK.

**2026-11:** a redesign of the window is proposed in [plan 17](17-redesign-2026-11.md): new places, a sidebar in place of the top bar, and a phone layout. It waits for Sean (decision rows [D216](decisions.md#d216) to D231). Until then this page describes the app as planned and built before it.

## Where things are

```mermaid
flowchart TB
  TRAY["Tray or menu bar: status, issues, quick actions"] --> WIN["App window"]
  WIN --> HOME["Home"]
  WIN --> LIB["Library"]
  WIN --> GRAPH["Graph: 2D and 3D"]
  WIN --> DSK["Domains & skills"]
  WIN --> HEALTH["Health"]
  WIN --> PROJ["Projects"]
  WIN --> PER["Personas & access"]
  WIN --> INT["Integrations"]
  WIN --> APPS["Agent apps"]
  WIN --> AGT["Agents"]
  WIN --> CRE["Create"]
  WIN --> IMP["Import"]
  WIN --> PLG["Plugins"]
  WIN --> SET["Settings"]
```

_Legend: each box is a place in the app. Arrows show where you can go from where._

## The tray

- **Icon states:**
  - **Green:** all good.
  - **Amber:** warnings.
  - **Red:** something critical, such as a wall breach attempt or a broken audit chain.
  - **Grey:** locked.
  - **Outline:** the service isn't running.
- **Menu:**
  - the workspace and persona in focus
  - issue count
  - the last session's next action
  - Run checks now
  - Lock
  - Open
- **Notifications carry one action each,** such as "Review fix," "Reconnect," "Open baton" or "Allow once."

## Screens

| Screen | What's on it |
|---|---|
| **Home** | The session card as a page: last session, pending items, every project's next action, health summary, recent agent jobs |
| **Library** | A file tree in your layout. A markdown editor with live preview (CodeMirror 6, as in Obsidian). Frontmatter shown as a form bound to the schema, with plain-text editing always available. Backlinks, outline, wikilink autocomplete. A conformance badge per file. A **where-is-this-used** panel for any fact. |
| **Graph** | 2D and 3D views of the same model. Domains are regions and areas are clusters, with spokes around their hub. Filters by type, domain, persona, freshness and issues. Edge colours by kind (hard load, soft link, lens, typed relation). Click any node to open it. A list view shows the same data for anyone who can't or doesn't want to use the graph. |
| **Domains & skills** | Domains → areas → hubs → spokes, plus foundations, lenses and frameworks. A skill page shows the rendered document beside its **contract**: triggers, edges, what governs it, check status. A **load simulator**: type a request and see the ordered load set, suggestions, after-work lenses and token cost. |
| **Health** | One issue list by severity, each with the check that found it, the nodes affected and a fix. Buttons for doctor, harness, nightly rebuild, optimize, and optimize with an agent when one is connected. History and trends. Generator and importer scorecards. |
| **Projects** | A board of projects with their batons: focus, next action, open decisions, blocked on. Pending items. Session history. |
| **Personas & access** | Personas, accounts, app installs, walls and limits. Specified in [access/03-how-it-works](access/03-how-it-works.md#the-app). |
| **Integrations** | Per persona: each MCP server, CLI and API connection, its account and its status. **Externals** (D108): add one from an npm name or a git URL, update it in place, roll it back or remove it with a reason, each as a reviewed plan from the workspace's `externals.py` |
| **Agent apps** | Every detected agent app and install, the persona each belongs to, what's connected (rules, skills, tools), test results, drift alerts, and guided steps for apps without files |
| **Agents** | Connected agents, the job queue, job history with inputs, outputs and cost, and each agent's permissions |
| **Create** | The guided generator. See journey 4. |
| **Import** | The guided importer. See journey 3. |
| **Plugins** | Installed plugins, their permissions, on/off, updates waiting for review |
| **Settings** | Redesigned 2026-10-27 around the person: [plan 13](13-settings.md) (D149–D153 proposed). Workspaces, devices, schedules, notifications, appearance, updates. **Security:** unlock with Touch ID or Windows Hello, lock timeouts for the app, secret classes and sealed notes, linked devices, recovery. **Region and formats:** detected from the OS on first run, without prompts, and changeable per device or persona. |

## Links to every item

Every item the app shows has a link that opens that item, not just its screen (D107). The same item has a link for the computer and a link for the phone.

- **On the Mac and the Windows PC,** a link is the item's place in the app. From another app, such as a chat, an email or a status page, it opens through the `sy-app://` scheme. The installer registers it on both systems.
- **On an iPhone,** a link is the same item on the web: a published status page at the item's `#id`, or the file on GitHub at the item's anchor.
- **Copy link** sits on every item's sheet, on a project and each of its baton fields, and on a file in the Library. A list's row opens its sheet. **⌘⇧C** (and "Copy a link to this" in the palette) copies the link to what's on screen: the open item, or the place as it is. It copies the app link and the web link together, labelled.
- **Arriving on an item** scrolls to it, selects it and highlights it for a moment. The highlight respects reduced motion.
- **Links only show.** Opening one never applies a fix, approves a proposal or runs a job; those still take a click in the app. A link's parameters are checked like any route's, and an unknown item shows "not found" with a way back.
- **Ids are permanent.** Text can change; an id never does, and a removed item's id isn't reused.

| Item | In the app | On the web |
|---|---|---|
| A status page's stage, step, exit test, ask, built or open item | Projects → the project, which says the item is on its status page and opens it there at its anchor: `sy-app://projects?project=<baton>&item=test-c8` | the published page: `…/artifact/<id>#test-c8`. Its address is the `data-status-page` on the project's `roadmap.html`. |
| An issue | `sy-app://health?issue=<id>` (the route exists) | the file it's about, on GitHub. The issue itself is computed on the machine. |
| A fix or a proposal | `sy-app://health?tab=fixes&fix=<id>`; a merge: `sy-app://merge?id=<id>` | the file it would change, on GitHub |
| A scan's finding | `sy-app://import?id=<scan>&finding=<f-id>` (the route exists) | none: raw findings stay on the Mac. The scan's counts-only summary, where one is published. |
| A decision | the decision log in the Library, at its row: `sy-app://library?file=docs/plan/decisions.md&item=d107` | `…/blob/main/docs/plan/decisions.md#d107` |
| A baton field | `sy-app://projects?project=<baton>&item=next-action` | the baton on GitHub at the field's line, pinned to a commit so the line can't move: `…/blob/<commit>/…/SESSION-STATE.md?plain=1#L15` |
| A history entry | the month file in the Library, at its heading: `sy-app://library?file=…/history/2026-10.md&item=<heading>` | the month file on GitHub, at the heading |
| A skill, a file, a node | `sy-app://skills?skill=…`, `sy-app://library?file=…`, `sy-app://graph?node=…` (the routes exist) | the file on GitHub |

**Built (2026-10-19):** the `sy-app://` scheme, registered by the Mac bundle and the Windows installer (a development build registers itself on Windows); every place's links, checked against what it shows; `item` on Projects and in the Library; Copy link; the ring on arrival; the web form from the workspace's GitHub remote (`web_base`); a project's status page from its `roadmap.html`. **Not yet:** the scheme on a Mac without the bundle (`npm run tauri dev` can't register it; the built app can). Opening `sy-app://` on the Mac waits for the bundle in Applications.

## Key journeys

### 1. The daily check

```mermaid
flowchart LR
  subgraph YOU["You"]
    A1(["See the tray turn amber"]) --> A2["Open the issue list"]
    A4{"Accept the fix?"}
  end
  subgraph APPL["App"]
    B1["Lists the issues, such as a stale knowledge entry and two skills pointing at a missing hub"]
    B2["Shows each fix as a diff"]
    B3["Writes the fix, then checks again"]
  end
  A2 --> B1 --> B2 --> A4
  A4 -->|yes| B3 --> E1(["Tray turns green"])
  A4 -->|no| E2(["The issue stays listed"])
```

_Legend: each box around a group is one actor's lane. Rounded boxes start or end the flow. The diamond is a decision._

### 2. An edit made in Obsidian

You change a skill in Obsidian and forget its hub. The app notices within a second, checks the file and notifies you: "lead-foo is missing its hub. Add `hub: lead-ui-designer`?" You accept or ignore it. The full flow is in the [workspace model](01-workspace-model.md#outside-edits-and-conformance).

### 3. Importing your workspace

```mermaid
flowchart TB
  subgraph YOU["You"]
    Y1(["Choose Import and pick a workspace"])
    Y2["Pick an agent and a budget"]
    Y3["Review the proposals"]
  end
  subgraph APPL["App"]
    P1["Copies it to a sandbox at a fixed commit"]
    P2["Inventories every file"]
    P4["Maps everything to the model and groups proposals"]
    P5["Writes the new workspace and scores it"]
  end
  subgraph AGENT["Agent job"]
    G1["Follows every path and link and records findings"]
  end
  Y1 --> P1 --> P2 --> Y2 --> G1 --> P4 --> Y3
  Y3 -->|"done reviewing"| P5 --> E(["A scorecard and a new workspace, beside the original"])
```

_Legend: lanes are You, the App and the Agent job. Nothing is written into the original workspace._

### 4. Creating a workspace

1. **Devices and apps:** what you use and where. The app detects installed agent apps.
2. **Personas:** work and personal by default, or your own. Choose how each is walled: by app or by separate installs.
3. **Domains and expertise:** what you work on, and how deep you are in each. Skills are written at that level, a key idea carried over from `wsx`.
4. **Integrations and accounts:** per persona.
5. **Preferences:** tone, plain language, ask or proceed.
6. **Lifecycle:** session cards, batons, schedules, automation level.
7. **Review:** the full plan as a list and a diff, then create, then score.

Without an agent, the steps use forms and templates. With one, the agent can interview you and write the skills.

### 5. "What will this request load?"

In Domains & skills, you type "dark-mode palette for this dashboard." The simulator shows:

1. `design-foundations`
2. `lead-ui-designer`
3. `uid-color-for-ui`

It also shows the suggestions (`ds-advisor`, `uid-surface-depth`), the lenses that run after the work, and the token cost. This is the worked example in your `AGENTS.md`, made visible.

### 6. Changing a fact everywhere

You rename a project in its own file. The impact review lists:

- the views and slots that will update
- the plain mentions it found, as proposals
- the history entries it will leave alone
- the wikilinks it will repoint

You accept, and it's done. This morning's two-dozen-file rename becomes one reviewed step. The flow is in the [workspace model](01-workspace-model.md#facts-one-source-many-places).

### 7. Connecting your agent apps

1. **On first run,** Synapse finds your agent apps.
2. **It shows one screen:** what it found, what it will place in each, and which persona each copy belongs to.
3. **You click Connect all.**
4. **It does the work:** writes the files, runs a quick test where it can, and lists anything that needs a guided step, such as claude.ai's preferences.

From then on, it keeps them current. The details are in the [architecture](02-architecture.md#9-surface-installer).

### 8. Adding a device

1. **Install Synapse on the new desktop.** It shows a QR code and a short code.
2. **On a device that's already linked,** scan or type the code.
3. **Check the safety phrase.** Both screens show the same one. Confirm with Touch ID or Windows Hello.
4. **The new device joins.** It then walks you through signing in to each account it's allowed. Each is a quick browser approval.

The details are in [Accounts, linking and encryption](06-security.md#accounts-linking-and-encryption).

## Design and accessibility

- **Visual system:** Unicron, the shared design system for Synapse, Mailbird and Lockdown (D89, D90): shadcn/ui on Base UI, Tailwind v4, Material Symbols Rounded, Inter, and Unicron's three-tier tokens. Synapse adds only its own roles (statuses, and later graph node kinds, tray surfaces and persona wall colours) in its app-extension layer. The Emphasis Engine theme (D82) is retired for Synapse.
- **Feel (D84):** a tool you work in, not a dashboard. Calm, dense and keyboard-first.
  - Fontface's layout: places, then a list or tree, then the main view, then an inspector.
  - Home is the session card as a page.
  - One issue system everywhere.
  - The graph is one view among many, always with a list version.
  - Agent proposals always look the same: a diff with Accept and Reject.
  - Status always has a word or an icon, never color alone.
- **Keyboard first:** every action reachable without a mouse, with a command palette.
- **Screen readers:** every graph has a list equivalent with the same information.
- **Reduced motion:** the 3D graph falls back to 2D, and animations stop.
- **Light and dark themes,** contrast checked.
- **Plain language** in every label and message, the same rule your workspace follows.
