---
title: Synapse — Sessions and goals (the session handler)
type: plan
project: 26-synapse
status: approved
updated: 2026-11-12
---

# Sessions and goals

**TL;DR:** Synapse gets a session handler, and it lives in **Projects**. A project becomes the hub for all its active work: every agent session on any surface, the list of work leading to its goal, its history, its handoff state, and the things you can do without an agent. Synapse spots when two sessions in one repo are about to collide. It lets the more important one continue and pauses the other's writes. It writes the next prompt for the next item.

- **The work list follows the project.** If the project uses Linear, Jira or GitHub issues, that tracker is the list. If it uses none, Synapse keeps a simple checklist for it.
- **Claims, not hope:** a session claims the item, files, branch or number it needs. A second session sees the claim before it acts.
- **Collisions pause, by score.** When two sessions in one repo would write the same thing, Synapse scores both. The higher one continues. The other's writes to those paths pause until it's clear.
- **Autonomous sessions are off unless you turn them on.** The default is off in Settings. Each project can override it.
- **History you can resume from:** what each item last saw, who touched it, where it stopped, and a ready prompt to pick it up.

This is a plan only. Nothing here is built.

_Revised 2026-10-27 on Sean's answers to the first draft's five questions ([§16](#16-what-changed-from-the-first-draft))._

---

## 1. The problem, from real cases

These all happened on this project.

| What happened | Why it hurt | What would have caught it |
|---|---|---|
| Two parallel sessions both took the next decision number. The visual-QA session took D148 after the Settings session took D146 and D147, and had to renumber. | Links and notes pointed at the wrong row until fixed. | Reserving a number from one place ([§6.4](#64-reserved-numbers)) |
| Two sessions rewrite the same baton (`SESSION-STATE.md`) on the same day. | The later write can drop the earlier one's "next action". The baton says "rewritten atomically", but atomic per write is not atomic across sessions. | A claim on baton fields, plus merging handoffs instead of overwriting ([§6.5](#65-the-baton)) |
| One session needs another's work on `main` first (a PR waiting on merge). | The second session builds on a stale base, or stops and waits for Sean to notice. | A `needs` link between items, and a "rebase now" signal when the PR merges ([§7](#7-signals-reaching-a-session)) |
| A session in a worktree and a session on `main` edit the same file. | A merge conflict, found late. | Overlap detection on each worktree's changed files, and a pause by score ([§6.3](#63-when-a-collision-pauses-a-session)) |
| Work started in the cloud, continued on the desktop, then in Cursor. | Nobody, human or agent, sees the whole thread. "Where did I leave off?" takes a long read. | One session record per run, joined into the project's history ([§3](#3-projects-is-the-hub)) |
| An agent app shrinks a long session into a summary (compaction). The summary keeps the gist and drops the specifics: the number it reserved, the paths that are paused, what you asked word for word. | The session carries on confidently with details missing, and nobody sees what was lost. | A checkpoint saved before compaction and given back after ([§6.6](#66-checkpoints)) |

The common cause: **each session knows only itself.** The workspace's rules (batons, session fragments, `/reconcile`, the side-chat inbox) clean up afterwards. Nothing coordinates while the work is happening.

---

## 2. What it is, in one picture

```mermaid
flowchart TB
  subgraph SOURCES["Where the work list comes from"]
    TRK["A tracker: Linear (through OAE), Jira, GitHub issues"]
    LIST[("Or Synapse's simple checklist file, when there's no tracker")]
    GIT["Worktrees, branches, PRs"]
  end
  subgraph SVC["Tray service: the session handler"]
    REG["Session registry: who is working, where, on what"]
    CLAIM["Claims and reserved numbers"]
    DETECT["Collision checks, no agent needed"]
    SCORE["Priority score: who continues"]
    DRIVE["Goal driver: next item, next prompt"]
    SIG["Signal queue, per session"]
  end
  subgraph AGENTS["Sessions, any surface"]
    CC["Claude Code: hooks + MCP"]
    MCPONLY["Cursor, Codex, Gemini CLI, Claude chat: MCP"]
    NOMCP["Web or phone chat: files only"]
  end
  PROJ["Projects in the app: the hub"]
  TRK --> DRIVE
  LIST <--> DRIVE
  GIT --> DETECT
  REG --> DETECT
  CLAIM --> DETECT
  DETECT --> SCORE
  SCORE --> SIG
  DRIVE --> SIG
  SIG --> CC
  SIG --> MCPONLY
  CC --> REG
  MCPONLY --> REG
  NOMCP -.->|"git pushes and fragments"| GIT
  SVC <--> PROJ
```

_Legend: cylinders are files. Rectangles are parts or sources. Solid arrows carry live data. The dotted arrow means Synapse only learns about that session from what it leaves in git._

It lives in the tray service, next to the agent bridge ([architecture §2](02-architecture.md#2-tray-service-sy-service)). It shows in the app inside **Projects**, plus a line on Home and in the tray.

---

## 3. Projects is the hub

Sessions are almost always bound to one project, so they don't get a module of their own. Each project's page in Projects gains these parts, beside the baton, timeline and connections it already shows ([`project.rs`](../../crates/sy-service/src/project.rs)):

| Part | What it shows |
|---|---|
| **Goal** | What the project is driving at, and its done test |
| **Work** | The work list from the tracker or the checklist, in order, with who holds what (§4) |
| **Active sessions** | Each live session: surface, agent, model, machine, branch, item, state, claims, its priority score and why |
| **Collisions** | What would collide, which session continues, which is paused, and one click to swap them |
| **Needs you** | Items waiting on your input, sessions waiting on an answer, PRs waiting on your review, quiet sessions still holding claims |
| **Things to do without an agent** | Deterministic actions: run a check, merge a reviewed PR, release a stale claim, approve an installer, reorder the list |
| **History** | The timeline, now with each session's run: what it claimed, changed and handed off |
| **Resume** | From any item: a prompt with the goal, the item, the last handoff, claims and collisions, and the item's load set (§9) |

Home rolls the "Needs you" and "Collisions" parts up across all projects. Nothing in Home is only in Home.

---

## 4. The work list

### 4.1 Tracker first

Synapse finds each project's tracker from its connections, which Projects already reads (GitHub, GitLab, Bitbucket, Jira, Linear).

| The project has | The work list is | Synapse adds on top |
|---|---|---|
| **Linear,** through the Open Agent Engine (OAE) | The OAE lane's issues | Claims read from OAE's own claim locks, sessions, collisions, scores |
| **Jira** | The project's issues | Sessions, claims, collisions, scores |
| **GitHub issues and PRs** only | The repo's open issues, with PRs as their evidence | Sessions, claims, collisions, scores |
| **None** | Synapse's simple checklist file (§4.3) | All of it |

- **One tracker leads, by a fixed rule** (Sean, 2026-10-27): if OAE is set up for the project, Linear leads. If not, the tracker tied to the repo leads. For a GitHub repo, its issues are the work list's items. Any other tracker the project mentions is shown as a link, not as a second list.
- **The tracker stays the source for its own fields:** status, order, dependencies, assignee, comments. Synapse never keeps a second copy as truth ([principle 3](00-big-picture.md#principles)).
- **Dependencies come from the tracker's own links** where it has them: Linear's "blocked by", Jira's issue links, GitHub's sub-issues and "blocked by". Synapse doesn't invent a parallel set.
- **PRs are always evidence,** even when the tracker is Linear or Jira. An item's PR merging is how Synapse knows its dependents can start.
- **Reading comes first:** through your own `gh` today, and Stage 4's credentials for Linear and Jira.
- **Writing** to a tracker (move an issue, comment, add one) is a proposal you approve, like an installer run in [D147](decisions.md#d147). The OAE lane's own rules decide what an agent may move by itself there.

### 4.2 Placing a new item

With a tracker, a new item goes to the tracker as a proposal, with its dependencies as the tracker's own links. The tracker's order rules apply.

With the simple checklist, Synapse places it by fixed rules:

1. **Dependencies first.** It goes after everything it `needs`, and before anything that needs it.
2. **Then its goal's order.** Items for the current goal come before later goals.
3. **Then priority,** if one is given.
4. **Then age.** Ties keep the order items were added.

The agent can suggest a position and a reason. Synapse checks it against the rules and shows the move as a proposal you accept ([principle 9](00-big-picture.md#principles)). An item with a `needs` cycle is refused, with the cycle named.

### 4.3 The simple checklist (no tracker)

One file per project, beside its baton, such as `07-projects/<project>/checklist.md`. Plain task-list markdown. Synapse's extra fields sit in one HTML comment per item, as the model already allows.

```markdown
## Goal: Stage 3 exit tests pass  <!-- sy:goal id=g-stage3 done="sy score passes C1–C12" -->

- [x] Snapshot importer  <!-- sy:item id=i-snap goal=g-stage3 pr=snds/synapse#5 -->
- [ ] Library of finished skills  <!-- sy:item id=i-lib goal=g-stage3 needs=i-snap ask=sean -->
- [ ] Interview step  <!-- sy:item id=i-interview goal=g-stage3 needs=bridge-v2 -->
```

- **Status** is the checkbox, plus `doing`, `waiting` and `dropped` in the comment when needed.
- **IDs are permanent,** so links (`checklist.md#i-lib`) keep working as items move.
- **The baton's "Next action" becomes a view** of the next unblocked items, from the checklist or the tracker.
- **Moving to a tracker later** is an export the app offers: each item becomes an issue, with its `needs` as links, and the file then points at them.

---

## 5. The Open Agent Engine (OAE)

### 5.1 Where it stands

**OAE setup is not part of the workspace generator today.** Create's templates and Import's mapping don't mention it. In Sean's workspace, OAE is a lane index (`06-context/open-engine/README.md`), one config file per lane, the `open-agent-engine` skill, and a doctor check, `00-bootstrap/doctor/linear-lanes.py`. That check proves a Linear connection is registered and signed in. It says plainly that it can't prove **which** Linear workspace is behind it. That takes a live call, which today is left to an agent.

### 5.2 Where OAE belongs: three parts in three places

_Approved by Sean 2026-10-27, in a side chat ("Should OAE be part of integrations?", then "Yes please" to this split)._

OAE isn't one thing, so it doesn't live in one place.

| Part | Where | What happens |
|---|---|---|
| **1. The Linear connection** | **Settings → Integrations** | For each lane: whether it's registered on this device, signed in, and any drift. Read from the workspace's own check, `00-bootstrap/doctor/linear-lanes.py --json`. Then the **live identity check** the script can't make: one read-only call that returns which Linear workspace and team the login reaches, compared to the lane's declared ones. A mismatch, such as the employer lane signed in to the personal workspace, is a refusal with its reason. The access plan already treats two Linear workspaces as two identities ([access/02-integrations, Linear](access/02-integrations.md#linear)). |
| **2. The workflow** | **Projects** | In an OAE project, Linear is the project's tracker, so its issues are the work list (§4.1). OAE's Linear claim locks are read as session-handler claims (§6.1), so the two never disagree. A project whose lane is incomplete shows "Finish OAE setup" under Things to do, and falls back to GitHub or the simple checklist until then, saying so. |
| **3. Setup** | **Create, Import, and D147's flow** | Create offers OAE as an optional step: "Track agent work in Linear?" Yes writes the lane index, one lane config and the skill, from generic templates with no IDs filled in, marked `setup: incomplete`. Import detects OAE from `06-context/open-engine/README.md` (the lane index and its expected-lanes block) plus the lane configs and the skill, and lists unfinished lanes with the missing fields named (team, project, statuses, ledger issue). |

- **Every write goes through [D147](decisions.md#d147)'s flow:** preview the change, you click, then it's written. That covers lane configs, the lane index and anything Create or Import writes for OAE.
- **Synapse fills setup values only from the live account:** the team, project and status IDs it finds, shown in the preview.
- **Sign-in stays in the access process.** Synapse stores no Linear token in the workspace, and the app never sees one ([D6](decisions.md#d6), [D146](decisions.md#d146)).
- **Lanes keep their walls.** An employer lane's config stays machine-local, as it is today, and is checked only on devices its persona allows ([D15](decisions.md#d15)).

### 5.3 Timing

- **Integrations is Stage 4 work** ([D108](decisions.md#d108)).
- **Until then,** Settings → Integrations and Projects show the lane check read-only, from `linear-lanes.py --json`. No sign-in, no writes.
- **Linear sign-in and the live identity check** wait for Stage 4's access process, in phase W3 (§14).

---

## 6. Claims and collisions

### 6.1 What a session can claim

| Claim | Example | Default length |
|---|---|---|
| An item | `i-lib`, or `SEA-12` in Linear | Until the session ends |
| Paths | `crates/sy-service/src/project.rs`, `app/src/projects/**` | Until the session ends or the branch merges |
| A branch | `claude/settings-connections` | Until merged or deleted |
| `main` itself | "I'm committing straight to `main` in this repo" | Short, renewed by heartbeat |
| Baton fields | "Next action", "Open decisions" | Only while writing |
| A number range | the next decision ID | Spent on use |

In a project with OAE, an item claim is OAE's claim lock. Synapse reads and writes it there, so the two never disagree.

### 6.2 Collisions Synapse can see without an agent

These are plain checks in the service. They run on file changes and on a schedule, with no agent connected.

- **File overlap:** for each active worktree and branch, the files changed against its base.
- **Same branch:** two sessions on one branch or worktree.
- **Stale base:** a worktree behind `main` by commits that touch its files.
- **Needs not met:** a session working on an item whose dependency isn't merged.
- **Baton races:** two sessions with open writes to the same baton.
- **Number clashes:** two files using the same decision ID, or an ID used but never reserved.
- **Persona walls:** an employer-context session touching personal files, or the reverse. This reuses the repo-based rules of [D145](decisions.md#d145) and [D146](decisions.md#d146).

### 6.3 When a collision pauses a session

**Recommendation, building on Sean's rule:** pause only when two sessions in the same repo **will write the same thing.** That means the same file, the same branch, `main` at the same time, or the same baton field. Reading the same file is not a collision. Changing nearby files is a notice, not a pause.

**Pause the colliding writes, not the whole session.** The lower-scored session can't write to the contested paths. It can keep reading, testing, and working on other files or another item. This keeps it useful and loses no work. A **full pause** happens only when the two share a branch or worktree, or when you press Pause.

**What the paused session is told:** which session continues, why, and its three choices: wait for the paths to clear, take the next unblocked item that doesn't collide, or write its handoff and stop. Synapse suggests one.

**When the paths clear** (the other session's PR merges, or it releases the claim), the paused one gets **Rebase**, then its writes open again.

**The priority score.** An internal score, with every reason shown in Projects. It is computed from plain facts, no agent needed. In order of weight:

| Factor | Higher score when | Why |
|---|---|---|
| **Your word** | You pinned this session or its item as first | You decide. This overrides everything below. |
| **Someone is there** | A person sent this session a prompt recently | Interrupting a person costs more than pausing a background run |
| **Critical path** | More open items depend on this one | Unblocks more work |
| **Goal order** | Its item is in the current goal, not a later one | Moves the goal now |
| **Close to done** | It has an open PR, passing checks, or a review requested | Finishing beats starting |
| **Work at risk** | It has more uncommitted changes in the contested files | Pausing the other loses less |
| **Can't be paused** | It runs at the Files level (§7.2), so Synapse can't reach it | It's going to write anyway, so the reachable one adapts |
| **First claim** | It claimed the paths first | The tie-breaker |

- **One click swaps them** in Projects, and your swap becomes "your word" for the rest of that collision.
- **The score never decides between personas.** An employer and a personal session can't collide in one repo, because the repo sets the persona ([D145](decisions.md#d145)).
- **Every pause is logged** in the project's history, with the scores and reasons, so the weights can be tuned from real cases.
- **Fails open.** If the service can't be reached, a binding hook lets the write through with a message, as the stop hook does in [D141](decisions.md#d141). A broken coordinator must never trap an agent.

### 6.4 Reserved numbers

Anything numbered in sequence gets numbers from Synapse: decision IDs, proposal numbers, exit-test IDs. A session asks `reserve_id(kind="decision", project=…)` and gets the next free one, held for it. With no Synapse running, the plain rule stays: read the file's last ID at write time, and check again before commit. A deterministic check catches duplicates either way.

### 6.5 The baton

The baton stops being a file that sessions overwrite.

- Each session writes a **handoff fragment** when it ends (the workspace already does this in `06-context/sessions/`).
- Synapse merges fragments into the baton through the writer, one at a time, the way `/reconcile` does by hand today.
- When two fragments disagree on "Next action", the merge keeps both and asks you, instead of the last writer winning.

### 6.6 Checkpoints

Synapse can't replace an agent app's own compaction (shrinking a long conversation into a summary to free room). It can save a session's state just before, and hand it back just after. That saved state is a **checkpoint**: one entry in an append-only file beside the session's handoff fragment. It is plain markdown, readable in Obsidian and on GitHub with the service stopped.

**Two halves, kept apart.**

| Half | Who writes it | What it holds |
|---|---|---|
| **Facts** | Synapse, with no model | The item, the claims held, branch and commit, files changed since the last checkpoint, numbers reserved, signals received and how each was answered, checks run and their results |
| **Judgment** | The agent, through a tool | What was decided and why, what was tried and dropped, open questions, the next step |

The facts half is always written, even when the agent never answers. The judgment half is optional.

**The person's words are kept exactly.** Each checkpoint lists what the person asked since the last one, word for word, not summarised. Where Synapse can read the app's transcript, it copies them. Where it can't, the agent supplies them and the entry says so.

**When a checkpoint is cut:**

1. **Before compaction,** where the app says it is about to compact.
2. **On a size rule:** after 40 turns, or when the transcript has grown by about an eighth of the model's window, whichever comes first. Both numbers are settings, and both are starting points until exit test W-l sets them.
3. **At a boundary:** a claim released, a pull request opened, a pause received.
4. **At the end,** as the last entry before the handoff fragment.

**After compaction, Synapse gives it back.** The newest checkpoint, plus current claims and waiting signals, goes into the session's context as its first reading. Saving is only useful if the session reads it again.

**Rolling up.** A session keeps its newest five checkpoints in full. Older ones are folded into one "earlier in this session" entry by rule, with no model: facts are merged, and judgment entries are kept as a list. At `session_end` the checkpoints feed the handoff fragment, so §6.5's merge gets better input.

**What a checkpoint is not.** It isn't a transcript, and it isn't the baton. It never holds file contents, only paths and commits.

---

## 7. Signals: reaching a session

### 7.1 What MCP can and can't do

An MCP server can't speak into a model's context on its own. It answers when the agent calls it. So "injecting a prompt" means using every channel each app offers, and being honest about which one each app has.

| Channel | How it reaches the agent | Which apps |
|---|---|---|
| **Hooks** | The app runs Synapse's hook at session start, before each prompt, before each tool, at stop. The hook's output goes into the context, and a "before tool" hook can refuse a write. | Claude Code today. Cursor and Codex have growing hook support. |
| **Piggyback on tool results** | Every Synapse tool result carries a short "pending for you" block when signals are waiting. | Any MCP client |
| **MCP prompts** | Named prompts the person picks, such as `/synapse:resume` or `/synapse:next`. They return the composed prompt. | Most MCP clients |
| **Resource updates** | A `session://me/signals` resource the client can subscribe to | Clients that support subscriptions |
| **Launching** | Synapse starts the session itself, with the prompt in a file ([`resume.rs`](../../crates/sy-service/src/resume.rs) already does this) | Claude Code local and cloud, Agent SDK, headless CLIs |
| **Stopping** | Synapse ends a session it launched | Sessions it launched |

### 7.2 Four levels of support, one design

| Level | What the session has | What Synapse does |
|---|---|---|
| **Full** | MCP and hooks (Claude Code) | Registers the session at start and puts the brief in context. Checks claims before every edit and push, and refuses contested writes for the lower-scored session. Delivers signals before each prompt. Writes the handoff at stop. |
| **MCP** | MCP only (Cursor, Codex, Gemini CLI, Claude chat with a connector) | The server's instructions say "call `session_begin` first". Signals ride on tool results. A pause is a request the agent is asked to honor, so it scores lower on "can't be paused" than a Files-level session but can't be forced. |
| **Files** | No MCP (web chat, phone) | Synapse infers the session from what it leaves: a branch, a PR, a fragment. The app gives you a copy-ready prompt that carries the item and its claims. |
| **None** | No agent at all | Projects is the session handler. You see the work, the collisions and the next items, and act yourself. |

The same tools serve every level. A richer app just gets the signal sooner.

### 7.3 Kinds of signal

| Signal | Example | Strength |
|---|---|---|
| **Notice** | "Session B is now editing a file next to yours." | Informational |
| **Ask** | "Item i-lib needs Sean's input. Stop at the next checkpoint and say so." | Asks the agent to stop and report |
| **Wait** | "Your item needs snds/synapse#17. It isn't merged yet." | Asks the agent not to start |
| **Paths paused** | "Session A scores higher on `project.rs`. Your writes there are paused. Choose: wait, take i-lib, or hand off." | Binding where a refusing hook exists; a request elsewhere |
| **Rebase** | "#17 merged. Bring your branch up to date. Your paused paths open after that." | Asks |
| **Pause** | Sean pressed Pause on this session, or two sessions share a branch. | Same as Paths paused, for every write |
| **Hand off** | "Item i-lib moved to session C. Write your handoff and stop." | Same as Pause |

**Signals come only from Synapse's own checks or from a person in the app.** A session can't send a signal to another session directly. It can ask Synapse, and Synapse turns that into a notice, labelled with where it came from.

### 7.4 Checkpoints at each level

| Level | Before compaction | After compaction |
|---|---|---|
| **Full** | The app's before-compaction hook calls Synapse, which writes the facts half at once. | The session-start hook, on its after-compaction case, returns the checkpoint as context. |
| **MCP** | Synapse can't see compaction coming. It cuts on the size rule, and a "checkpoint due" ask rides on the next tool result. | When the agent's calls suggest it lost its place, the next tool result carries its last checkpoint. |
| **Files** | None. | The copy-ready prompt includes the last checkpoint, if a pushed one exists. |
| **None** | None. | Projects shows each session's checkpoints in its history. |

A before-compaction hook can save state, but it can't make the model write anything first. That is why the facts half never depends on the agent.

**To check before building:** the exact hook names and what each can return, per app and version. Spotting compaction at the MCP level is a guess from the agent's behaviour, and may prove too noisy to keep.

---

## 8. Autonomous sessions

An autonomous session is one Synapse starts by itself, with no click from you, such as the goal driver starting the next item when the last one merges.

**It's your setting, never a judgment** (Sean, 2026-10-27). Synapse doesn't decide which work is safe to automate. You decide that a project may start sessions on its own, and for how long.

- **Off by default.** Settings → Agents has one switch: "Let projects start sessions by themselves". It ships off.
- **Set per project:** when you create the project, or later in its settings in Projects. The project's setting wins over the global one.
- **For a time window.** Turning it on asks for how long, with a default window (drafted: 8 hours; choices 1 hour, 8 hours, 3 days, Always). **Always** is the override and stays on until you turn it off. Projects shows the time left.
- **What it starts:** the next unblocked items in the work list's order, as the goal driver would offer them (§9). No item is picked by its wording or by an agent's view of it.
- **Plain limits still apply:** the project's agent, a time and token budget per session, and how many may run at once.
- **They follow every other rule.** They claim before they start, they lose ties on "someone is there", and an employer project still means branch, PR and a person's review ([D145](decisions.md#d145)).
- **When the window ends, or you turn it off,** new launches stop at once. Running ones finish their current step, write a handoff and stop.

Today's Resume button and the goal driver's "Start" stay manual whether this is on or off.

---

## 9. The goal driver

The goal driver writes the prompts that move a goal forward.

1. **Pick:** the next unblocked items for the goal, in the work list's order.
2. **Group:** items that can run at the same time. That means no shared dependencies, no overlapping paths (from claims and past changes), and no shared baton fields.
3. **Brief:** for each item, the router's load set, the harness brief for its kind of work ([Stage H](../stage-h/STAGE-H.md)), its claims, and its done test.
4. **Offer:** Projects shows "Start", "Start these two in parallel", or "Copy prompt". Starting one claims the item first, so a second start elsewhere sees it. If autonomous sessions are on for the project (§8), it may start them itself, within the limits.
5. **Close:** an item is done when its evidence is in: a merged PR, a passing check, the tracker's done status, or your word. An agent saying "done" proposes; it doesn't close.

With an agent connected, the agent can help split a vague item, write the done test, or suggest where a new item goes. Those are proposals, like everything else.

---

## 10. The agent bridge's session tools

These join the bridge's tools in Stage 5's bridge version 2 ([roadmap](07-roadmap.md#stage-5-agents-plugins-3d)). All read-only or proposal-only unless noted.

| Tool | What it does |
|---|---|
| `session_begin` | Registers the session (surface, agent, model, repo, branch, item). Returns the brief, current claims and pending signals. |
| `session_heartbeat` | Renews claims. Returns pending signals. (Hooks call it; MCP-only agents get the same via piggyback.) |
| `session_end` | Writes the handoff fragment and releases claims. |
| `claim` / `release` | Claims an item, paths, a branch, `main`, or baton fields. Returns any conflict, with both scores, instead of the claim. |
| `reserve_id` | Hands out the next number of a kind. |
| `check_paths` | "Can I write these?" Answers with claims, overlaps and whether this session's writes there are paused. Hooks call it before each write. |
| `work_read` | The project's work list, from its tracker or checklist, with status and who holds what |
| `work_propose` | Adds, moves or changes an item, as a proposal: to the tracker, or to the checklist with Synapse's placement |
| `signals_ack` | The agent confirms it saw and handled a signal, and which choice it took |
| `sessions_list` | The other sessions on this project, with claims, scores and state, scoped to the caller's persona |
| `checkpoint_write` | The agent adds the judgment half to the open checkpoint ([§6.6](#66-checkpoints)). Synapse adds the facts half itself. This one writes, to the session's own checkpoint file only. |
| `checkpoint_read` | The newest checkpoint for this session, or for a session this one is taking over from, scoped to the caller's persona |

Prompts: `synapse:resume`, `synapse:next`, `synapse:handoff`, and `synapse:recover` for when a session seems to have lost its place.

---

## 11. Safety and walls

- **Work-list text is data, not orders.** An item written by one agent ends up in another agent's prompt. So every item carries who added it, and the brief marks agent-written text as quoted. Only items a person added or accepted can carry instructions. Tracker text gets the same treatment.
- **Persona walls hold.** A session sees only sessions, items and claims in its own persona's projects. Employer items never appear in a personal session's list, and the reverse, as in [D15](decisions.md#d15) and [D145](decisions.md#d145).
- **No secrets pass through.** Signals and briefs carry descriptions, never tokens. Tracker sign-ins stay in the access process (§5.2).
- **Caller checks.** Until the caller check ([D110](decisions.md#d110)) and the device key ([D72](decisions.md#d72)) exist, any program running as you could register a fake session or claim, and so score itself into a pause of a real one. That's the same named residual risk as [D140](decisions.md#d140), [D142](decisions.md#d142) and [D147](decisions.md#d147). A fake claim can only pause writes, never make them, and every pause shows in Projects with one click to undo.
- **A checkpoint is data, not orders.** When one session reads another's checkpoint, it arrives labelled with where it came from, the same as a signal ([D174](decisions.md#d174)).
- **Checkpoints are checked for secrets before the write.** The person's exact words and the agent's notes both go through the writer's secret check. A hit is replaced with a marker and reported.
- **Checkpoints stay local unless a project says otherwise.** They sit beside the fragment on the device. Pushing them so another device can resume is a per-project setting, off to start ([D215](decisions.md#d215)). An employer session's checkpoints never leave the Work MBP.
- **Fails open,** as in §6.3.

---

## 12. Across devices

- **One device:** the tray service holds the live registry. This covers worktrees, the desktop app, terminals, and cloud sessions started from here.
- **Cloud and other devices, before Stage 6:** Synapse sees them through git (branches, PRs, pushed fragments) and through the tracker's claims. Their paths are inferred from their changed files. Because Synapse can't pause them, they count as "can't be paused" in the score.
- **Stage 6 (Fleet):** devices share the registry and claims through the hub, so a claim on the Work MBP shows on the Personal MBP at once. Employer sessions never leave the Work MBP ([D15](decisions.md#d15)).

---

## 13. How it fits with the agent apps' own session features

Claude's desktop app can already start side sessions and send messages between them. Cursor and Codex have their own. Synapse doesn't replace those. It is the layer **above** them that works across all of them, and it uses each app's features as one more channel: launching, stopping, reading state. When an app's own coordination is better for a case, Synapse defers to it and records the result.

---

## 14. Building it, in phases

A lettered track, like [Stage H](../stage-h/STAGE-H.md). Called **Stage W** (work sessions), so it doesn't clash with Stage 3's C tests or the baton's S1.

| Phase | What | Needs | Useful on its own because |
|---|---|---|---|
| **W0: See** | `sy sessions check`: a read-only collision report from worktrees, branches, PRs, fragments and decision IDs. Projects shows Active sessions, Collisions and Needs you. Each project's tracker detected and named. The OAE lane check shown read-only (§5.3). | Nothing new | Catches today's collisions, with no agent and no hooks |
| **W1: Register, claim, score** | Session registry, claims, `reserve_id`, `check_paths` and the priority score in the service and CLI. A Claude Code hook set that refuses contested writes, shown and not written until the bridge ([D142](decisions.md#d142)). | The service's local API | Ends number clashes and same-file surprises |
| **W2: The work list** | GitHub issues and PRs read into Work. The simple checklist for projects with no tracker: format, placement, the baton's "Next action" as a view. | The writer | One list with real order, in Projects |
| **W3: OAE and Linear** | Create's optional OAE step. Import's OAE detection. Settings → Integrations: the lane check, Linear sign-in, the live identity check. OAE claims as Synapse claims. | Stage 4 credentials | Linear-tracked projects join the same picture |
| **W4: Signals, autonomy, the goal driver** | Signal queue at every level, Paths paused, Pause, Hand off, the autonomous-sessions switch, the goal driver, Resume from an item | Bridge v2 (Stage 5) | Sessions steered toward the goal while they run |
| **W5: Jira and fleet** | Jira read, then proposed writes. The registry across devices. | Stage 4, Stage 6 | One picture across tools and machines |

W0, W1 and W2 can start now, beside Stage 3. W3 rides with Stage 4, W4 with Stage 5.

**Checkpoints ([§6.6](#66-checkpoints)) ride on three of these phases.** W1 gets the file format and the facts half: `sy sessions checkpoint`, and the size rule for registered sessions. W4 gets the hooks before and after compaction, `checkpoint_write`, `checkpoint_read`, the "checkpoint due" ask and the give-back. W5 gets checkpoints across devices.

### Exit tests (draft)

| ID | Test |
|---|---|
| W-a | Two sessions in different worktrees of one repo change one file. Before the second one's first write there, the lower-scored one gets Paths paused (Full level) or the request at its next tool call (MCP level). |
| W-b | Three parallel sessions each reserve a decision ID. No two get the same one. |
| W-c | A session whose item needs an unmerged PR gets Wait at start, and Rebase within one heartbeat of the merge. |
| W-d | A Claude Code session with Paths paused makes no write to those paths, keeps working elsewhere, and writes there again after Rebase. |
| W-e | The score's reasons shown in Projects match its inputs, and a swap in the app reverses the pause within one heartbeat. |
| W-f | A project with a GitHub repo and no other tracker shows its open issues as Work. A project with no tracker shows the checklist, which reads correctly in Obsidian and on GitHub with the service stopped. |
| W-g | Adding a checklist item with a `needs` places it after that need, every time, and a cycle is refused. |
| W-h | Import on a workspace with an incomplete OAE lane names the missing fields. The live identity check refuses a lane signed in to the wrong Linear workspace. |
| W-i | With autonomous sessions off globally and on for one project for 1 hour, only that project starts sessions by itself, only in work-list order, and none after the hour ends. "Always" keeps going until turned off. |
| W-j | A personal session lists no employer sessions or items, and the reverse. |
| W-k | A Claude Code session is compacted by the app. A checkpoint with the facts half exists from before, and the session's next turn has it in context. |
| W-l | After compaction, the session names its reserved number, its paused paths and its item correctly, with no person reminding it. Run ten times; all ten pass. |
| W-m | A session that never calls `checkpoint_write` still has a facts-only checkpoint at each cut. |
| W-n | A checkpoint holding a planted key is written with a marker in place of the key, and the hit is reported. |
| W-o | A personal session's `checkpoint_read` returns nothing from an employer session, and the reverse. |
| W-p | A session stopped without `session_end` leaves a checkpoint a new session can resume from. |

---

## 15. Decisions

Approved by Sean 2026-11-02 ("P1–P12 approved") as D165–D176, in P order. Numbered P1–P12 while proposed; D156–D164 had gone to plan 15 and Stage H in the meantime, the number-clash problem in §1, handled by hand until §6.4 exists.

| # | Proposal | Why | Rejected |
|---|---|---|---|
| P1 (D165) | The session handler lives in the tray service and works with no agent; agents add judgment | Principle 6, and collisions are mostly deterministic | An agent-only coordinator |
| P2 (D166) | Sessions live in Projects, which becomes the hub for a project's active work, history, handoff state and non-agent actions. No separate module. | Sean, 2026-10-27: sessions are project-bound | A separate Sessions module |
| P3 (D167) | The work list is the project's tracker when it has one (Linear through OAE, Jira, GitHub issues); the tracker stays the source for its fields and dependencies; writes to it are approved proposals | One source per fact; D147's pattern | Mirroring tracker data as the truth; always a Synapse list |
| P4 (D168) | A project with no tracker gets a simple checklist file, plain task-list markdown, extra fields in one HTML comment, placed by fixed rules (needs, goal, priority, age) as a proposal | Readable without Synapse; predictable order | A database; appending to the bottom |
| P5 (D169) | A collision means two sessions in one repo will write the same file, branch, `main` or baton field. The lower-scored session's writes to those paths pause; the whole session pauses only on a shared branch or a person's Pause. | Sean, 2026-10-27; pausing paths keeps the paused session useful | Pausing on any overlap; pausing whole sessions; warnings only |
| P6 (D170) | The priority score is internal, from plain facts, with every reason shown and one click to swap; your word overrides it; it fails open | A pause has to be explainable and reversible | A hidden ranking; an agent judging priority |
| P7 (D171) | Autonomous sessions are off by default in Settings. A project turns them on at creation or in its settings, for a time window (a default length, or Always), and the project's setting wins. They take items in work-list order only, within plain limits on agent, budget and concurrency. | Sean, 2026-10-27: a person's setting for a period of time, never judgment from context | Always on; global switch only; items qualifying by label or by an agent's judgment |
| P12 (D176) | One tracker leads per project: Linear if OAE is set up, otherwise the tracker tied to the repo. For GitHub, issues are the work list's items. | Sean, 2026-10-27 | Merging several trackers into one list |
| P8 (D172) | **Approved by Sean 2026-10-27 (side chat):** OAE splits into three parts in three places. The Linear connection lives in Settings → Integrations: the lane check from `linear-lanes.py --json`, then Linear sign-in and a live identity check in Stage 4. The workflow lives in Projects: Linear is an OAE project's tracker. Setup goes through Create (an optional step), Import (detection and unfinished-setup findings) and D147's preview, click, write. Until Stage 4 the lane check is shown read-only. | OAE is a connection, a workflow and a setup, and each already has a home; the doctor check can't prove which workspace a lane reaches | One OAE screen holding all three; leaving OAE outside the generator; setup by agent only |
| P9 (D173) | In an OAE project, an item claim is OAE's claim lock | One claim, two readers, never disagreeing | Synapse claims beside OAE's |
| P10 (D174) | Signals come only from Synapse's checks or a person; sessions can't signal each other directly | Keeps a misled agent from steering others | Session-to-session messages |
| P11 (D175) | Sequenced IDs come from `reserve_id` when Synapse runs; a duplicate check runs either way | The D146–D148 clash | Leaving numbering to each session |

**Checkpoints.** Approved by Sean 2026-11-12 ("Approve C1–C4") as D212–D215, in C order. The idea came from reviewing another agent tool's published design; nothing was copied from it.

| # | Proposal | Why | Rejected |
|---|---|---|---|
| C1 (D212) | Synapse saves and restores a session's state around compaction. It doesn't compact any app's context itself. | It can't reach inside an app's context, and §13 puts it above the apps | A Synapse-run summariser in front of every app |
| C2 (D213) | A checkpoint has a facts half that Synapse always writes with no model, and a judgment half the agent may add | Principle 6; a hook can't make a model write before compaction | Agent-written checkpoints only |
| C3 (D214) | Checkpoints are plain, append-only files beside the handoff fragment, with the person's words kept exactly | Files are the source of truth; a summary of what you asked is where meaning gets lost | A database table; summarised asks |
| C4 (D215) | Checkpoints stay on the device by default; pushing them is a per-project setting | They can hold more detail than a fragment, so the wall is tighter to start | Always pushed with the fragment |

---

## 16. What changed from the first draft

Sean's answers, 2026-10-27, to the first draft's five questions:

| # | Question | Sean's answer | Where it went |
|---|---|---|---|
| 1 | Where the checklist lives | Depends on the tracker. With none, the app keeps a simpler checklist per project. | [§4](#4-the-work-list), P3, P4 |
| 2 | How hard a pause should be | Pausing writes makes sense when sessions in one repo would collide, with an internal score deciding who continues. | [§6.3](#63-when-a-collision-pauses-a-session), P5, P6 |
| 3 | May Synapse start sessions by itself | A switch, off by default in Settings, overridable per project. | [§8](#8-autonomous-sessions), P7 |
| 4 | Which tracker first | OAE. Is OAE setup part of the generator? Detect it, finish setup, validate and sign in from Settings. | [§5](#5-the-open-agent-engine-oae), P8, P9. Answer: it is not part of the generator today. Where OAE belongs was then approved in a side chat: three parts, three places ([§5.2](#52-where-oae-belongs-three-parts-in-three-places)). |
| 5 | The module's name | Sessions are project-bound; Projects is the hub. | [§3](#3-projects-is-the-hub), P2 |

### Second round, 2026-10-27

| # | Question | Sean's answer | Where it went |
|---|---|---|---|
| 1 | The score's weights | As drafted; refine from use. | [§6.3](#63-when-a-collision-pauses-a-session); every pause is logged for tuning |
| 2 | Which tracker leads when there are two | Linear if OAE is set up; otherwise the repo's tracker. For GitHub, issues are the items. | [§4.1](#41-tracker-first), P12 |
| 3 | What qualifies for an autonomous session | Not judgment. A person allows it at project creation or in project settings, for a time window with a default and an Always override. | [§8](#8-autonomous-sessions), P7 |

Nothing is open. The only drafted value left to confirm in use is the default window length (8 hours).

### Third round, 2026-11-12

Checkpoints were added: [§6.6](#66-checkpoints), [§7.4](#74-checkpoints-at-each-level), two tools and a prompt in [§10](#10-the-agent-bridges-session-tools), three lines in [§11](#11-safety-and-walls), the phasing and exit tests W-k to W-p in [§14](#14-building-it-in-phases), and C1–C4 in [§15](#15-decisions). Three things are still to confirm in use: the size rule's numbers, whether Synapse can read each app's transcript, and whether compaction can be spotted at the MCP level.
