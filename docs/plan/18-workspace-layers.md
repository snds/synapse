---
title: Synapse — The four layers (the 2026-11 rework)
type: plan
project: 26-synapse
status: draft for Sean's review. Nothing here is built. Rows D232–D245 and D252–D262 record what Sean set on 2026-11-15; rows D246–D251 are proposals waiting for him.
updated: 2026-11-15
---

# The four layers

**TL;DR:** Synapse has grown as a window onto one person's workspace. This plan turns it into a
manager for anyone's workspace, built from four layers, with a Synapse agent working inside each
one.

1. **Sources.** A workspace is made of independent sources: your vault, skill repos, tool repos and
   harness repos. You can turn each one on or off, in whole or in part. When several do the same job
   you put them in order. Sources stay muted until you adopt from them, and a listener tells you when
   one changes. Synapse finds overlapping items and recommends combining them.
2. **Workspace.** Synapse keeps context organised. A live parser tells any agent, on any surface,
   where to go and which path to follow for a given tool, skill, harness or project. Harnesses are
   things you can see and manage, drawn as animated node diagrams. Changes grow the workspace
   through a reviewed loop.
3. **Coordination.** Synapse helps, regulates and manages the context that several live agents
   share, across every connected surface. It works with Warpcore or without it.
4. **Onboarding.** A live agent runs a short, scripted interview and builds a baseline workspace for
   anyone who uses agents. You can ask for a blank workspace instead. An experienced user's
   workspace is imported through a holding area.

The **spine** runs through all four layers:
- an agent chat that knows which screen and item you are on;
- Synapse's own strict harness, which guides that agent before any change;
- a workspace contract that every surface loads at session start.

**Synapse works on the workspace, never on project work.** Project work stays in the surface you
choose: Warpcore, Claude Code, the Claude CLI, Codex, Cursor, Ollama and others. Synapse reads
project context, checks that it follows the workspace's organising rules, and sends agents to the
right place.

Most of what is already built carries over: the engine, the index, the router, the checks, the
change evaluator, the harness model and compiler, the session handler, and Create and Import.
[§10](#10-what-happens-to-the-existing-plans) maps each existing plan to its place here.

_Written by Claude Opus 5.5 · Claude Code · Personal MacBook Pro, 2026-11-15, after Sean's brief and
answers that day and the [competitive review](https://github.com/snds/workspace/blob/main/07-projects/26-synapse/notes/competitive-review_2026-11-15.md)
of about 55 GitHub tools. Sean approved all nine of the review's direction changes ("All nine")._

---

## Contents

1. [Why the rework](#1-why-the-rework)
2. [Scope: what Synapse does and doesn't do](#2-scope-what-synapse-does-and-doesnt-do)
3. [The spine: agent chat, Synapse's harness, the workspace contract](#3-the-spine)
4. [Layer 1: Sources](#4-layer-1-sources)
5. [Layer 2: Workspace](#5-layer-2-workspace)
6. [Layer 3: Coordination](#6-layer-3-coordination)
7. [Layer 4: Onboarding](#7-layer-4-onboarding)
8. [The model: what's new](#8-the-model-whats-new)
9. [Architecture](#9-architecture)
10. [What happens to the existing plans](#10-what-happens-to-the-existing-plans)
11. [Order of work: Stage L](#11-order-of-work-stage-l)
12. [Threats](#12-threats)
13. [Decisions](#13-decisions)
14. [Questions for Sean](#14-questions-for-sean)
15. [Next: the review, then FigJam journeys](#15-next-the-review-then-figjam-journeys)

---

## 1. Why the rework

Sean's review of the app on 2026-11-15 found five problems:

- **Synapse shows, but it doesn't structure.** It lists what the workspace has. It doesn't organise
  that content, keep it organised, or make sure agents find the right context for a project.
- **Agents sit outside it.** Decisions and improvements happen in long agent sessions elsewhere. They
  should happen in Synapse, through an agent that knows what you are looking at.
- **Harnesses are invisible.** You can't see what kinds of harness you have, what each one controls,
  what it blocks, or what it supports. You can't create one as easily as a skill.
- **It assumes one workspace.** The parser, the model and the screens grew around Sean's own layout.
  Connecting a skills repo, a tools repo or a harness repo, alone or overlapping, isn't possible.
- **Several live agents have no referee.** Agents on different surfaces share context with nothing
  to help them, regulate them or manage them.

The competitive review confirmed the opening:
- Tools in this market help agents *recall*, *install* or *run more sessions*.
- None of them helps a person **structure and grow** a workspace.
- None of them **shows a harness**.
- None of them **coordinates the context layer** across vendors.

The nearest threats each lead in one layer only:
- CC Switch in Sources;
- OpenViking in Workspace;
- claude-mem in onboarding reach;
- Agor and MCP Agent Mail in Coordination.

## 2. Scope: what Synapse does and doesn't do

| Synapse does | Synapse doesn't |
|---|---|
| Connect, switch, order, mute, watch and adopt sources | Install packages its own way when skills.sh, plugin marketplaces or APM already do |
| Organise the workspace and check projects against its organising rules | Do project work: code, design, writing, research for a project |
| Tell agents where to go and which path to follow | Sit between an agent and its files; directions live in files any surface reads |
| Make the course corrections it needs to do its job, in organisation or content, and announce each one so agents can find what changed (D245) | Do the project's own work for it; a correction keeps the workspace in line with its rules, it doesn't advance the project |
| Show, create and manage harnesses | Replace the editor; Obsidian, VS Code and every agent keep working without Synapse |
| Coordinate live agents: claims, collisions, handoffs | Launch or host project sessions; it isn't a worktree launcher |
| Run an onboarding interview, build a baseline, or import an existing workspace | Make choices for the user; every adoption, merge and correction is a proposal or a notice |

The **Personas & access** module (Stage 4, `plan/access/`) keeps its own plan. It runs beside this
one and doesn't change.

## 3. The spine

The spine runs through all four layers. It is built first ([Stage L1](#11-order-of-work-stage-l)),
because every layer's chat depends on it.

### 3.1 Agent chat on every screen

- **One chat that knows its place.** Every screen and every item can open the chat already scoped to
  it: "this source", "this overlap", "this harness's gate", "this project's ask". The chat starts with
  that item's directions (§5.2), not the whole workspace.
- **The connected agent does the work.** Synapse doesn't run a model of its own. It uses whichever
  agent the user connects: Claude Code run headless, the Agent SDK, Codex CLI, Ollama, or any client
  that speaks MCP (Model Context Protocol, the standard way for agents to call outside tools). This
  keeps D3 and old Stage 5's bridge: the agent runs on its own account.
- **Every change is a proposal.** The chat can explain, research, draft and compare. Anything that
  writes comes back as a proposal with a diff, its review context (plan 12) and a change-evaluator
  record (plan 16). The user approves it, edits it or declines it.
- **Research from local knowledge.** "Gather what I already know about X" searches the workspace and
  the enabled sources. It drafts a knowledge note or a skill in the workspace's own style. This uses
  the harness compiler's draft step (plan 10).

### 3.2 Synapse's own harness

Synapse's agent works under a stricter harness than a project agent does. It is a harness in the
plan 09 sense: a short, ordered set of things to read before the work, and named checks after it.

- **Before:** it reads the workspace contract, the organising rules (the routing map), the item's
  directions, and the tighten-only policy chain (D236).
- **The policy chain:** the workspace sets the floor. A source or a project can add restrictions but
  never remove them.
- **Gates before a proposal reaches the user:**
  1. the change sits where the routing map says it belongs;
  2. no generated file is hand-edited;
  3. links and the registry still validate;
  4. the token cost of auto-loaded files stays inside its budget;
  5. any rule added to session start carries a scope and an end date (§3.3);
  6. the change has a guess, a test and a window (plan 16).
- **Behaviour tags on Synapse's agent tools.** Each tool says whether it is read-only, creates
  something, or is destructive. Destructive tools always ask. (This idea comes from Basic Memory.)
- **A small tool surface.** At most 12 MCP tools, each with a narrow job (D249). MCP Agent Mail's
  45 tools cost context on every call; ours must not.

### 3.3 The workspace contract at session start

Sean's note of 2026-11-15 (D240): whenever a surface loads the workspace, it also loads what Synapse
requires of agents.

- **It uses the path that already exists.** Synapse adds a short, generated section to the
  workspace's contract (`AGENTS.md`, or the user's own equivalent). It also adds a block to the
  session-start card. Surfaces that read `AGENTS.md` get it with no Synapse running.
- **Course corrections are announced.** Synapse may change whatever it needs to keep the workspace
  in line with its rules (D245): it moves a file to where the rules say, fixes a link, splits an
  oversized handoff, or rewrites a section that breaks a rule. Every change updates the directions,
  so an agent can still find what Synapse added or moved. Each one writes a **notice**. The next agent on that project sees the notice at session start: what changed, why,
  and what to do differently. A notice clears once an agent on that project has seen it.
- **Extra rules only with three limits.** If agents need more guidance after a fix, Synapse proposes
  a session-start rule. Each rule carries:
  - a **token budget**, because session start is paid by every session;
  - a **scope** (one project, one surface, or the whole workspace);
  - an **end date**, after which it retires unless the change evaluator says it still holds.

  These limits keep one fix from spreading across everything.
- **Things Synapse won't fix go into asks.** When a project breaks a rule that only its owner can
  settle, Synapse writes an item to that project's asks list (plan 14). It doesn't change the
  project.

## 4. Layer 1: Sources

### 4.1 What the user sees

A **Sources** place, which is new in plan 17's set of places (D247). It shows:
- one row per connected source: its kind, what it holds, how many items are on, whether it is muted,
  whether it has updates waiting, and any drift;
- a per-source page with a tree of its items, each with its own switch;
- an **Overlaps** view: clusters of items that do the same job, in your order, each with a
  recommendation;
- the listener's inbox of changes in muted sources.

### 4.2 Kinds of source

| Kind | Read through | Examples |
|---|---|---|
| Your workspace | Files in git | The vault |
| Git repo | Clone, read-only | A skills repo, a tool repo, a harness repo that ships skills |
| Skill index | skills.sh and its lock format | Single skills or categories |
| Plugin marketplace | Claude Code's marketplace format | `anthropics/claude-plugins-official`, `obra/superpowers` |
| Package manifest | `apm.yml` / `apm.lock.yaml` | A team's APM setup |
| MCP registry | The official registry | MCP servers |
| Holding area | A quarantined copy | An imported workspace before promotion (§7.4) |

Synapse reads these formats. It doesn't replace them (D232). Its own manifest is thin: a
`sources.lock` in the workspace (§8).

### 4.3 What the user can do

- **Connect and disconnect.** Disconnecting keeps everything already adopted. It records where each
  adopted item came from, so nothing becomes an orphan.
- **Switch on or off, in whole or in part.** Switches work per source, per category (where the
  source has categories), and per item. Switches are **tags, not copies** (an idea from MCPM's
  profiles), so turning something off moves no files.
- **Order of preference.** When several items do the same job, the first one in the order is used
  and the rest are fallbacks. The order can be set per kind ("skills: my vault, then repo A, then
  repo B") and per overlap cluster.
- **Mute and listen.** A new source is **muted by default**. Nothing from it reaches an agent. The
  listener checks it on a schedule. It works out what is new or improved, using commits, the hashes
  in the lockfile and diffs, then tells the Synapse agent. The agent brings you a recommendation:
  "repo B's `figma-use` skill gained a gate your copy lacks; adopt the change?"
- **Adopt through chat.** "Bring this skill in as one of mine" runs the **adopt gate** (D236):
  1. preview every file the item would write (from claude-code-templates);
  2. scan for hidden Unicode and run a skill scan (from APM and SkillSpector);
  3. ask consent for any hooks or MCP servers that come along with it;
  4. place it where the routing map says;
  5. pin its source commit and hash;
  6. record a change-evaluator entry.

  Adopting copies the item into the workspace, with a provenance stamp. Linking it in place, with
  no copy, is the other option (D246).

### 4.4 Overlap: the feature Sources is known for

This is the gap nobody owns (D233). Synapse:
1. **Detects** near-duplicates across sources by name, triggers, description, an embedding (a
   numeric fingerprint of the text's meaning) and a diff of the bodies. A cluster forms when two or
   more signals agree.
2. **Ranks** each cluster by your order of preference, then by evidence. The evidence is the route
   log (which one actually loads), the change evaluator's verdicts, and freshness.
3. **Recommends** one of four outcomes:
   - **keep the first, mute the rest**;
   - **combine** into one item that takes the best of each;
   - **keep both, split the triggers** (they do different jobs and only look alike);
   - **retire** (nothing loads it).

   A combine recommendation drafts the merged item through chat, with the passages it took from
   each source.
4. **Never merges by itself.** Every outcome is a proposal.

The same detector catches **conflicting rules**: two always-on rules that contradict each other
(Graphiti's "contradicts" link). This is the silent clash you get when you install a whole harness,
such as superpowers, next to your own rules.

### 4.5 Integrity

- **Lockfile and drift audit (D234).** Every adopted item is pinned to a commit and a content hash.
  A drift audit rebuilds the adopted state in a scratch folder and diffs it against the tree (from
  APM's `apm audit`). Hand edits show up as drift. Drift isn't an error: it becomes a change-evaluator
  record, so the edit is judged like any other change.
- **Provenance and revert.** Each adopted or combined item carries a source stamp (from Ruler). Any
  adoption can be reverted, and the revert restores the exact previous text. Synapse saves that text
  before it writes (from CC Switch).
- **Licences.** The adopt gate shows the item's licence. It warns on AGPL, BSL, or no licence at all.

### 4.6 Reused

- Stage 3's import pipeline, which reads a foreign workspace.
- The harness compiler's "fill cheapest first" (D126): wire, then pull, then compose.
- `sy-surface`'s capability matrix, which says what each agent app accepts.
- Plan 12's review context on every adopt and combine proposal.

## 5. Layer 2: Workspace

### 5.1 The live parser

- **It watches and parses as files change.** The tray service watches every enabled source and
  re-parses only the files that changed. The index (`sy-index`) becomes **one index over all
  sources**. Each entry is tagged with its source, its switch state and its rank.
- **It reads any workspace shape (D244).** Sean's layout (`06-context`, `07-projects`, batons) becomes
  one **dialect**, not an assumption. Each dialect is a small adapter that maps a folder shape onto
  the model's kinds. The router already reads two dialects (plan 11); this widens that to every part
  of the engine.

### 5.2 Directions: where to send an agent

The parser's main product is **directions**. Ask "for this tool, skill, harness or project, what
should I read, in what order?" and the answer is a short, ordered path.

- **Tiered summaries (D235).** Every folder, skill and harness gets an **L0** line (one sentence) and
  an **L1** overview (a short paragraph). These are committed files, so they show up in diffs. An
  agent reads L0 first, then L1, then opens the file only if it needs to (an idea from OpenViking).
  A check fails when a summary's hash no longer matches its source, so summaries can't quietly drift.
- **Two ways to read them:**
  1. **As files.** Generated route files (like today's `trigger-routes.json` and `load_chains`) that
     any surface reads, with no Synapse running.
  2. **As one MCP call.** `directions(item)` returns the path for one item. A small answer to one
     question is cheaper than a big map.
- **Each direction carries a hash.** If a file moves, the direction fails a check instead of sending
  an agent to the wrong place.

### 5.3 Organising rules and course corrections

- **Organising rules are explicit.** The workspace's routing map and the dialect's layout rules say
  where each kind of thing belongs. In Sean's workspace these are `workspace-ontology.md` and
  framework 08. Create gives new workspaces a starter set.
- **Synapse reads project context and checks it.** For example: a baton that has passed its size
  limit, context stored in the wrong layer, a dead link, a handoff with no "next action".
- **It fixes what it needs to, announces the fix, and asks about the rest (D245).** Synapse's
  corrections include whatever it needs to do its job, in organisation or in content, always with a
  notice (§3.3) and updated directions. A decision only the project's owner can make (which of two
  conflicting facts is true, whether a goal still holds) goes to the project's asks.

### 5.4 Harnesses you can see and manage

Plans 09 and 10 and Stage H already define harnesses. This plan adds the place, the diagram and the
authoring flow.

- **A catalog.** Every harness in every enabled source, grouped by kind (output, role, domain,
  Synapse's own). Each one says what it **controls** (what it loads and in what order), what it
  **gates** (the checks that refuse `done`) and what it **supports** (the skills, knowledge and tools
  it relies on, and where each comes from).
- **Create one like a skill.** Through chat or a form you name the output, the agent drafts the
  before-path and the after-checks, and the compiler (plan 10) finds the supply gaps. Editing and
  retiring go through the same flow.
- **The diagram has two views (D248).**
  - **Design view:** built from the files, not drawn by hand. Nodes are the harness's reads, its
    steps, its gates and its tools. Edges are coloured by kind: context, tool call, check. Ports are
    typed, so a node shows what it takes in and what it produces (from Langflow). Large harnesses
    collapse into groups with a minimap.
  - **Last-run view:** the real path from live hook events. Nodes that ran get ticks, skipped
    branches are dimmed, and a run can be replayed (from n8n). The run view comes only from real
    events, never inferred, because n8n's users report its two views disagreeing.
  - **Gates are pause points** (from LangGraph Studio). An animated pulse follows the path. A
    blocked run stops at the gate in red. Clicking the gate shows what it checked, why it blocked, and
    the fix or the override.
  - **Selecting a node** opens a side panel: what it is, its source, its L1 summary, its file, and
    "ask about this" (the chat, scoped to it).
- **Built on** xyflow (Svelte Flow, MIT) inside the Tauri web view, with ELK for layout. Plan 17's
  Harnesses section is where it lives.

### 5.5 The growth loop

The answer to "tools help on day one and not after" (D237):

- **Propose → apply → archive** for every change to a rule, skill or harness (from OpenSpec). Each
  change has a reason, and the change evaluator later rules on whether it helped.
- **How findings arrive (D267, proposed).** Live for anything that blocks or misleads agents; everything else in a weekly digest. Seasoned users can switch everything to live.
- **Recurring lint** on the user's schedule: dead links, orphan notes, stale claims, oversized
  batons, summaries out of date.
- **"Make this a skill."** When the route log and the change ledger show the same steps repeated
  across sessions, Synapse proposes a draft skill (from MemOS).
- **Valid-from and valid-to dates** on decisions and rules, so a newer rule retires an older one with
  provenance and nothing is deleted (from Graphiti, fitting the archive-not-delete rule).

## 6. Layer 3: Coordination

### 6.1 What it is

Synapse helps, regulates and manages the context that several **live** agents share. It works on
any surface that is connected and running. It doesn't run their work.

- **Help:** each agent gets its directions, its project's handoff and any notices when it starts or
  takes over.
- **Regulate:** claims, priorities and gates stop two agents writing the same thing and stop an
  agent acting outside its scope.
- **Manage:** every live session is shown in one place, along with what each one did. The shared
  state stays one continuous thread.

### 6.2 How it works

- **One hub per machine (D239).** The tray service is the hub, authoritative for its own machine.
  Live state lives in SQLite. The history lives in git, so the change evaluator and the batons can
  read it.
- **Optional sync to a home server.** Hubs can sync to a hub on Unraid, beside Warpcore, so sessions
  on different devices see each other. When the server can't be reached, claims and handoffs fall
  back to git; only live presence needs the server.
- **A connector per surface.** `sy setup <surface>` installs that surface's hooks, an MCP entry and
  a short `AGENTS.md` section, plus a `prime` command that prints its context (from Beads). Warpcore
  is the **reference client** with the deepest integration. Nothing requires it.
- **Seeing sessions without their cooperation.** The registry sees sessions through hooks where a
  surface has them, and by watching log files where it doesn't (claude-mem's fallback). The log
  watcher reads only session identity, paths and timings, never prompts, following the same rule as
  the route log.
- **Leases with expiry.** A claim is a lease on an item, a path pattern or a branch. It can be
  exclusive or shared, it has a time limit, and it is released when the session ends. A dead session
  can't hold a claim forever (from Agent Mail). This widens plan 13's claims.
- **Claims on context, not just code (D238).** Skills, rules, batons, plan items and harnesses can
  all be claimed. This is the difference from every tool in the review.
- **Collision scoring before the merge.** Plan 13's scoring decides which of two sessions about to
  touch the same thing continues. The other's writes to those paths pause.
- **Apps with no hooks join as "advised" (D266, proposed).** They get directions and see claims. Synapse warns about collisions, and the git pre-commit hook still blocks a commit that touches someone else's claim.
- **Advisory by default, enforced at the choke points (D239).** Hard locks across vendor tools aren't
  possible, because nothing can stop Cursor's own writes. So:
  - the pause is **enforced** wherever there is a hook: Claude Code's PreToolUse hook, git's
    pre-commit hook, Synapse's own connectors;
  - it is **advised** with a warning everywhere else;
  - the Coordination place marks each surface "enforced" or "advised".
- **Handoffs.** A handoff writes the baton, the notice and a ready prompt for the next agent. A
  session family tree shows who forked or took over from whom (from Agor).

### 6.3 What the user sees

A **Coordination** place (D247): live sessions by surface and machine, their claims, any paused
writes with the reason, the family tree, and the handoff queue. From any session you can open the
chat to ask "why is this paused?" or "hand this to Codex".

### 6.4 Reused

Plan 13 (the registry, claims, scoring and resume prompts, with W0–W2 merged), framework 17's intent
spec as the rule set, old Stage 5's agent bridge (now the connector layer), and the Spacebot ideas
from the 2026-11-12 review.

### 6.5 Sync across devices, the phone and sign-in (D254)

Sean asked for sync in full up front, including the phone, with a very fast sign-in that needs no
password. This section is drawn from research done on 2026-11-15; its sources are listed at the end.
It builds on Stage 4's Fleet phase (`access/06-phases.md`: device keys, a fleet key, signed sync that
can't be rolled back, a join code and safety phrase, a recovery kit). That plan's line still holds:
**workspace files sync through git, and the hub carries only enrollment, policy, health and live
state.**

**What syncs, and how**

| What | How | Why |
|---|---|---|
| Workspace files | Git, through the user's remote (GitHub, or Gitea on a home server). With no remote, hubs swap `git bundle` files over the encrypted link | Git is already the truth, and it gives history and merges for free. A CRDT (a data type that merges itself) would keep a second history that drifts from git |
| Live state (sessions, leases, handoffs, approvals) | A signed event log per device, sent end-to-end encrypted. Each hub writes only its own sessions; other hubs and the phone keep a read view | Each record has one writer, so nothing ever needs merging. Each SQLite stays local |
| The phone | A viewer and approver, never a copy of the workspace | Keeps the phone light and keeps file contents off it |

**Leases when devices can't reach each other**
- **Durations, not clock times.** A lease says "valid 300 s from receipt" and is timed by each
  device's own steady clock, so clocks that disagree can't break it.
- **Safety margins.** The holder treats a lease as over a little early, and everyone else a little
  late.
- **A counter on every grant**, written into the commit trailer, so a late commit from an old holder
  is caught.
- **"Contested", not "locked".** If two hubs claim one item while cut off from each other, both
  carry on. When they reconnect, collision scoring flags the pair, and git's merge stays the final
  judge. This fits D239: advisory by default.
- **Phone approvals** carry a one-time value and a deadline. The owning hub rejects late or stale ones.

**How devices reach each other.** One transport sits behind the hub, and it tries these in order:
1. the local network or Tailscale, directly;
2. **iroh** (a Rust peer-to-peer library, 1.0 stable, that dials devices by public key and can use a
   self-hosted relay) between desktops;
3. the **Synapse relay**, for the phone and as a fallback.

The relay stores and forwards only encrypted messages, sends Web Push, and **holds encrypted git
bundles** (D257). That lets two devices that are never online at the same time still sync, with a
size cap per workspace. It is off for users who have a git remote.

It comes two ways:
- **hosted by Synapse** (D256): the default, with no setup. It sees which devices talk and when, but
  never content. It may later become a paid service;
- **one container on the user's own server.** Anyone willing to run a Docker-compatible server
  (Unraid, TrueNAS, Synology, or plain Docker) keeps full control of their own content.

**One home-server container for every app (D258).** The self-hosted relay is the single container
Sean's apps need on a home server. It is built to be easy for a relative novice:
- one image and one port;
- a ready template for Unraid's Community Apps, a TrueNAS app, and a one-file `docker compose`;
- set up from the desktop app with a QR code or a pasted address, with no config files to edit.

It carries:
- the relay and the git bundle store;
- Web Push;
- the **update helper** for every server-side app. This is the "servers" step (U5) of the approved
  unified-updates plan
  ([workspace note](https://github.com/snds/workspace/blob/main/07-projects/19-workspace-brain/notes/unified-updates-proposal_2026-11-07.md)).
  Warpcore is the first app to use it, and the Vale gateway and others follow. It checks each app's
  signed releases from the same publish channel the desktop apps use, offers "Check for updates" and
  "Restart to update", and keeps the last version for rollback.

Warpcore today runs several containers. Folding the shared parts (relay, push, updates) into this
one container is part of L5. Each app's own runtime stays its own.

Cloudflare Tunnel, Cloudflare Access and Tailscale are optional upgrades, never requirements.
Cloudflare ends encryption at its own edge, so anything sent through it is encrypted inside the app
first.

**The phone surface.** A PWA (a web app installed to the home screen). The relay serves it, and
Warpcore can serve it for users who run Warpcore.
- **Notifications:** "Add to Home Screen" is step 2 of pairing, because iOS only allows web push for
  installed web apps.
- **Private notification text:** notifications say only "1 approval waiting"; the details are
  decrypted on the phone.
- **Native app:** only if push or lock-screen approvals prove unreliable.

**Sign-in: the phone is a paired device, not an account**

There is no account password anywhere. Identity is device keys, as in the Fleet plan.

1. **Pair by QR.** Only the desktop app makes pairing codes. The QR works once and expires in
   120 seconds. It holds the relay address, a one-time ID, the desktop's temporary key and a secret.
   The phone's camera opens the PWA, and the two sides run a key exchange keyed by that secret.
2. **Confirm a safety phrase.** Both screens show the same three or four words. You tap "Matches" on
   the desktop.
3. **Scoped keys.** The desktop signs the phone into the device roster with a limited key (see live
   sessions, approve), never the full fleet key.
4. **Save a passkey.** One tap. A passkey is a phishing-resistant sign-in key held by a password
   manager or the phone. From then on, opening the app is one Face ID or fingerprint touch; the
   passkey unlocks the phone's stored device key.
5. **No camera?** The phone shows an 8-character code to type on the desktop.

**A sign-in page for when the fast path fails (D260).** If you open the phone app or web surface on
a device that isn't paired, or the fast path fails, Synapse shows its own sign-in page. It offers:
- **Cloudflare Access, or another single sign-on**, through OIDC or SAML (the standard sign-in
  protocols). This is for people whose server sits behind one;
- **sign in with another device:** a QR code that a paired phone or desktop scans and approves, with
  the safety phrase;
- **upload your recovery kit:** the file or its QR, or type the 24 words.

For Sean's setup, the pairing path and the phone web app skip Cloudflare Access if a device test
shows Access keeps asking you to sign in again inside the installed app. The app's own encryption
protects them, and this page is the fallback.

Every existing device is told when a new one joins, with a 24-hour undo. Pairing QR codes have been
abused against Signal's linked devices (2025), which is why the safety phrase and the alert are
required.

**Password managers.** Most of the integration comes free. Any manager that the operating system
treats as a passkey provider can hold Synapse's passkey with no code written for it: Apple Passwords,
Google, 1Password, Bitwarden or Vaultwarden, Proton Pass, and Lockdown.

| Who | What Synapse offers |
|---|---|
| **Lockdown** | Lockdown as the operating system's passkey provider on Mac and Windows, and on the phone once its native mobile app ships (it is deferred, so for now the phone passkey lives in iCloud or Google). Synapse asks the Lockdown desktop app, over a local channel, to keep the recovery kit and the fleet-key backup, and to act as an optional second approval for a new device. Lockdown's server and Synapse's relay stay separate, so a breach of one can't reach the other |
| **1Password, Bitwarden or Vaultwarden** | Passkey storage; the recovery kit saved through `op` or `bw` |
| **Apple, Google, Proton, KeePassXC** | Passkey storage |
| **None** | The phone's own passkey store |

**A printable recovery kit for everyone (D259).** Every user gets one, whether or not they use a
password manager. It holds a QR code plus a 24-word phrase. It is the last way back into your
content when every device and every password manager is lost. A password manager can keep a copy as
well, but never instead of it. Setup asks you to save or print it, and Settings can make a new one,
which retires the old one.

**On the desktop** the app unlocks with the operating system's keychain plus Touch ID or Windows
Hello. Passkeys inside Tauri's macOS web view are unreliable (WebKit bug 240666; the WebAuthn plugin
doesn't support macOS), so we avoid them there.

**Steps from a finished laptop install to the phone showing live sessions**

| User | Steps | Each later visit |
|---|---|---|
| Sean: Unraid, Cloudflare, Lockdown | About 14 for the Mac and phone, plus 4 for the Windows PC | One Face ID |
| A 1Password user with no server | About 10 | One tap |
| No server and no password manager | About 10 (about 12 with no camera) | One Face ID |

**Never sent in the clear**, through Cloudflare or any relay:
- device and fleet keys, and pairing secrets;
- file contents and diffs;
- prompts and transcripts;
- approval payloads;
- persona credentials, recovery kits and LiteLLM keys.

**Still to settle (in §14):**
- whether an installed iOS web app behind Cloudflare Access keeps asking the user to sign in again
  (this needs a device test);
- whether passkeys can wrap the phone's key (the "PRF" feature) in every password manager. If not,
  the passkey only gates access, and the browser keeps the key;
- the price and limits of the hosted relay if it becomes a paid service.

_Sources, read 2026-11-15:_
- Cloudflare: quick tunnels, protected quick tunnels (2026-10-02), Access one-time PIN, and Durable
  Objects pricing;
- Tailscale Funnel docs;
- iroh 1.0 and its relay docs;
- Loro 1.0 and ElectricSQL 1.0;
- `tauri-plugin-webauthn` and `tauri-plugin-macos-passkey`;
- Apple forum threads 714785 and 774904, and WebKit bug 240666;
- passkeys.dev (Windows), and Windows 11 third-party passkey providers (2025-11);
- Android credential providers;
- 1Password SDKs, and Bitwarden `bw serve`;
- WebKit Declarative Web Push;
- reports of Signal QR attacks (2025);
- RFC 8628, and Gray and Cheriton's leases (1989).

## 7. Layer 4: Onboarding

### 7.1 Who it's for

Anyone who uses agents, from someone who has never made a workspace to someone with a large,
long-grown one.

### 7.2 The guided start (D243)

A live agent follows a **recommended script**. It can expand a little when an answer needs it, but
it keeps the interview short. It always reaches the **baseline** a workspace needs.

1. **Detect.** It finds the agent apps installed on the machine (`sy-surface`) and asks which ones
   to connect.
2. **Interview.** Short and scripted: what you use agents for, how you like to file things, what you
   want them to remember, what they must never do. "Research my public work" is offered, only with
   your permission (from claudesidian).
3. **Recommend a starter persona.** One of nine full default setups (§7.5), such as the everyday
   agent user, the solo developer, the designer or the researcher (the idea of bundles comes from
   spec-kit). Each comes with a method, skills, a filing method, connectors and a done gate, all
   from published, licensed sources. The app's build indexes those sources ahead of time, so the
   shortlist is fast and works offline. You can turn on single skills or whole categories. Every
   source starts muted except for the items the persona turns on.
4. **Wire.** It runs `sy setup` for each surface you chose.
5. **Preview.** It shows every file it will write.
6. **Write.** It writes the workspace, its contract, its starter organising rules, and its change
   evaluator switched on.

**The baseline** is Create's existing must-haves (Stage 3): a contract file, the context layers, a
routing map, a handoff file, a session-start card, the checks, and the change ledger. It is
written in plain markdown, in git.

**Three ways in (D263).** Completing the interview builds a setup tailored from the answers, so
someone who finishes it doesn't pick from the persona list. Anyone can skip the interview and
choose a starter persona, or ask for a blank workspace. The interview stays within about 15
minutes. "Research my public work" follows the safeguards in D265: it searches only links the
person gives, they confirm each result, and every fact cites its source.

### 7.3 A blank workspace

One click: a blank workspace that still meets the baseline's skeleton, with nothing else. You fill
it in at your own pace, and the chat is there when you want it.

### 7.4 Importing an experienced user's workspace

1. **Holding area (D242, D243).** The existing setup is connected as a quarantined source, and its
   originals are never touched (from claudesidian, without its move-aside).
2. **Evidence, not a questionnaire.** Synapse works out what is **live** and what is **dead**. Its
   evidence is the route log, the change ledger, git history and which surfaces actually load what
   (from Agent OS).
3. **Promote with consent.** Items move from the holding area into the workspace one at a time or in
   groups, each through the adopt gate. Dead items stay in the holding area, archived with
   provenance.
   The user isn't asked about each dead item (D264). They are warned only when dead content could
   seriously damage the workspace. A **clean-up scan**, styled like CleanMyMac, lists everything
   dead or safe to remove, with why, and removes it in one step. The removed items are archived
   with provenance.
4. **The same overlap view.** An imported workspace that overlaps your sources shows up in Overlaps,
   like any other source.

### 7.5 Starter personas (D253)

Nine personas, each a full default workspace built only from published, licensed sources (D252,
D261).
The detail is in [18a-starter-personas.md](18a-starter-personas.md): the source rules, the common
base, every bundle, the gaps, and the defaults Synapse writes for them.

1. Everyday agent user
2. Solo developer
3. Designer or design lead
4. Writer or content creator
5. Researcher or analyst
6. Product manager
7. Data and analytics
8. Founder
9. Small-business operator

Some gaps have no licensed source. For these, Synapse writes small generic defaults:
- a "done means checked" gate for work that isn't code;
- a neutral starter contract;
- a PARA template (no licensed one exists);
- writing and research harnesses;
- a claim ledger;
- a reproducibility check;
- a "one whole method per workspace" check.

Create may keep offering the same kind of folder structure and naming scheme Sean uses (D252).
What it may not do is derive skills, tools, harnesses or knowledge from his library. A
`seed.provenance` check fails on any generated skill, tool, harness or knowledge file whose origin
isn't a catalog source or a "Synapse default".

### 7.6 Reused

Stage 3's Create (generic templates, pattern skills, scorecards), Import's inventory and deep scan,
project 18's `wsx` interview as the script's ancestor, and the T1–T4 test corpus.

## 8. The model: what's new

These are new kinds in the workspace model (`sy-model`, `schemas/`). Each is a versioned JSON
Schema with plain markdown or JSON files.

| Kind | Holds | Lives in |
|---|---|---|
| `source` | Kind, location, switch state per item and category, mute state, rank, listener schedule | `sources.lock` |
| `lock-entry` | An adopted item's source, commit, content hash, licence, adopt date | `sources.lock` |
| `overlap` | A cluster of items, the signals that matched, the ranking, the recommendation, its state | Synapse's state, with proposals in the ledger |
| `summary` | An item's L0 line, L1 overview, and the hash of its source | A summary file beside the item, or a generated summaries file (D250) |
| `direction` | An item's ordered read path, with a hash per step | Generated route files |
| `notice` | A course correction: what changed, why, what to do differently, its scope, who has seen it | Generated into the session-start card |
| `session-rule` | A rule added to session start, with its token budget, scope and end date | The workspace contract's generated section |
| `lease` | Holder, item or pattern, exclusive or shared, time limit | Hub SQLite; history in git |
| `dialect` | How a folder shape maps onto the model's kinds | Engine adapters |

Plan 16's `change-effect` kind gains one field: `origin`, which can be `adopt`, `combine`, `correct`,
`drift` or `grow`. This lets the evaluator judge each layer's changes apart.

## 9. Architecture

```mermaid
flowchart TB
  subgraph SRC["Sources"]
    V[("Your vault")]
    R[("Git repos: skills, tools, harnesses")]
    IDX[("skills.sh · plugin marketplaces · apm.yml · MCP registry")]
    H[("Holding area")]
  end
  subgraph HUB["Tray service (hub, one per machine)"]
    P["Live parser + one index"]
    D["Directions + summaries"]
    C["Coordination: registry, leases, scoring"]
    L["Listener + overlap detector"]
    E["Change evaluator"]
    DB[("SQLite live state")]
  end
  subgraph SURF["Surfaces"]
    CC["Claude Code"]
    CX["Codex"]
    CU["Cursor"]
    OL["Ollama"]
    WC["Warpcore (reference client)"]
  end
  APP["Synapse window + chat"]
  SRV[("Unraid hub (optional sync)")]
  SRC --> P --> D
  L --> SRC
  P --> E
  C --- DB
  D -->|"route files + AGENTS.md section"| SURF
  SURF <-->|"connectors: hooks, MCP, prime"| C
  APP <--> HUB
  HUB <-.-> SRV
```

- **Unchanged:** the Rust engine (`sy-*` crates), the Tauri app, the tray service, `rmcp` for MCP,
  and the CLI as the full surface (every action in the app has a `sy` command).
- **New crates, as a sketch:**
  - `sy-source` (connect, lock, listen, adopt);
  - `sy-overlap`;
  - `sy-direct` (summaries and directions);
  - `sy-hub` (leases, the event stream and sync), which grows from `sy-session`.
- **An event stream.** Every write records its agent, surface and machine (from mcp-memory-service).
  A live stream of events drives the registry, the collision alerts and the harness diagram's
  last-run view.
- **Formats in and out.** Synapse reads skills.sh, plugin marketplaces, `apm.yml`, `AGENTS.md` and
  the MCP registry. It writes plain markdown, `AGENTS.md` sections and route files. It never makes
  its own format where one already exists.

## 10. What happens to the existing plans

| Plan | Becomes |
|---|---|
| 00 Big picture | Superseded in framing by this page; its principles (plain files, checks without an agent, proposals only) stand |
| 01 Workspace model | Kept; gains the kinds in §8 and the dialect layer |
| 02 Architecture | Kept; the agent bridge becomes the spine and connectors (§3, §6); new crates in §9 |
| 03 App experience | Kept as the record; plan 17's places plus Sources and Coordination (D247) replace its place list |
| 04 Generator and importer | Folded into Onboarding (§7); its pipelines stay |
| 05 Measurement | Kept; scorecards gain layer metrics (§11 exit tests) |
| 06 Security | Kept; gains the adopt gate, the licence warnings and the log watcher's no-prompt rule |
| 07 Roadmap | Stages 0–3 stand as built; Stage 4 runs beside; Stage 5's bridge is pulled forward into L1; its plugins and 3D graph are deferred (D251); Stage L is added |
| 08 Commercial path | Kept; the review's market notes feed it |
| 09 Harnesses, 10 Compiler | Kept; §5.4 adds the place, the diagram and the authoring flow |
| 11 Routing suite | Kept; it tests directions across dialects |
| 12 Review context | Kept; every adopt, combine and correction proposal carries it |
| 13 Session handler | Widened into Coordination (§6) |
| access/06 Phases (Stage 4) | Its Fleet phase's device keys, enrollment, safety phrase, recovery kit and no-hub QR move forward into L5 (§6.5, D254). The Unraid hub becomes the self-hosted relay. Personas and the login broker stay in Stage 4 |
| 13 Settings | Kept; Connections gains Sources and surfaces |
| 14 Open decisions | Kept; asks from projects land here |
| 15 Calibration | Kept |
| 16 Change evaluator | Kept and central: every layer's changes are judged by it (`origin`, §8) |
| 17 Redesign | Kept; adds Sources and Coordination places (D247) |

The decisions D1–D231 stand unless a row in §13 says it replaces one.

## 11. Order of work: Stage L

```mermaid
flowchart LR
  L0["L0 Model + contract"] --> L1["L1 Spine: chat, Synapse harness"]
  L1 --> L2["L2 Sources"]
  L1 --> L3["L3 Directions + organising"]
  L3 --> L4["L4 Harness place + diagram"]
  L2 --> L5["L5 Coordination"]
  L3 --> L5
  L2 --> L6["L6 Onboarding v2"]
  L5 --> L6
  L3 --> L7["L7 Growth loop"]
  S4["Stage 4: Personas & access"] -.->|"beside"| L5
```

| Stage | Builds | Exit tests |
|---|---|---|
| **L0** | The §8 schemas; the dialect layer with Sean's layout as dialect 1; the generated contract section and notice block | X1: Sean's workspace and the ten T2 workspaces parse under the dialect layer with no loss against today's index. X2: the contract section adds at most 300 tokens to session start. |
| **L1** | The chat scoped to an item; Synapse's harness and its gates; the MCP tool surface (≤12 tools, tagged); proposals through plan 12 and plan 16 | X3: on 20 planted requests, every write arrives as a proposal with review context and an evaluator record. X4: a destructive tool never runs without asking. |
| **L2** | Connect (git, skills.sh, a marketplace, `apm.yml`); switches as tags; ordering; mute and listener; `sources.lock`; the adopt gate; drift audit; overlap detection and recommendations | X5: on a planted corpus of three overlapping skill repos, overlap finds ≥ 90% of planted duplicates with ≤ 10% false clusters. X6: adopt then revert restores the exact bytes. X7: a hidden-Unicode skill is stopped at the gate. |
| **L3** | Watch and re-parse only what changed; L0/L1 summaries; `directions(item)`; organising checks on projects; course corrections with notices; session rules with budget, scope and end date | X8: after a file moves, every stale direction fails its check within one parse. X9: the routing suite passes on directions across both dialects. X10: a cold agent reaches the right file from `directions` in fewer tokens than from today's route files. |
| **L4** | The Harnesses place; the catalog; create and edit like a skill; the design view; the last-run view from hook events; gates as pause points | X11: every harness in Sean's workspace draws with no hand layout. X12: a planted PreToolUse block shows at the right gate in the last-run view. |
| **L5** | `sy-hub`; `sy setup` for Claude Code, Codex and Cursor; log-watch fallback; leases with time limits; claims on context items; scoring and pausing; enforced or advised per surface; handoffs and the family tree. **Sync in full (§6.5, D254):** the signed per-device event log, the transport (LAN or Tailscale, iroh, the relay), the hosted relay and the one home-server container with the update helper (D256–D258), encrypted git bundles, QR pairing with a safety phrase, scoped phone keys, passkey unlock, the fallback sign-in page (D260), the recovery kit for everyone (D259), the phone PWA with Web Push, Lockdown and password-manager hand-offs, device removal | X13: two live sessions on different surfaces about to edit one skill: the lower-scored one is paused (enforced) or warned (advised), as its surface allows. X14: a killed session's lease expires on time. X15: with the relay down, claims survive through git. X15a: a phone pairs and shows live sessions in ≤ 10 steps with no server and no password manager, and later opens take one biometric touch. X15b: a replayed or expired pairing QR is refused; a removed device's leases are refused by epoch. X15c: nothing in §6.5's "never in the clear" list crosses the relay unencrypted (checked by capturing relay traffic). X15d: a novice installs the home-server container from the Unraid or TrueNAS template and links it from the desktop with no config file edited. X15e: the container updates Warpcore to a new signed release and rolls it back. X15f: a wiped phone and laptop regain the workspace from the printed recovery kit alone. |
| **L6** | Detect; the scripted interview; the nine starter personas and Synapse's gap defaults (§7.5); the pre-indexed, licence-checked catalog; `seed.provenance`; wiring; preview; the blank workspace; import through the holding area with live/dead evidence | X16: a first-time run reaches the baseline in ≤ 15 minutes of the user's time. X17: importing T1c promotes only live items, and dead ones stay archived with provenance. X18: every generated workspace passes all checks, including `seed.provenance`, and no bundled item lacks a licence that allows use. |
| **L7** | Propose → apply → archive; scheduled lint; "make this a skill"; valid-from/to and contradicts links | X19: over two weeks of real use, at least one "make this a skill" proposal is accepted and holds. |

**Effort, roughly:**
- **L0–L1:** 3 to 4 weeks.
- **L2 and L3:** 4 to 5 weeks each. They can run side by side.
- **L4:** 3 weeks.
- **L5:** 9 to 11 weeks, because sync, pairing and the phone are now built in full.
- **L6:** 5 to 6 weeks, with the personas and the template rewrite.
- **L7:** 2 weeks.

Agent lanes can run L2 and L3, and later L4 and L5, in parallel, as plan 13 and framework 17
coordinate. That makes this the first real test of the Coordination layer.

## 12. Threats

| # | Threat | What we do |
|---|---|---|
| T1 | **Session start grows** with every fix, and every session pays for it | Budgets, scopes and end dates on session rules (§3.3); X2; the evaluator retires rules that no longer hold |
| T2 | **Synapse drifts into project work** | The scope table (§2); every correction must name the workspace rule it serves, or Synapse's harness refuses it; owner-only decisions go to asks |
| T3 | **A wrong overlap merge** loses a skill's nuance | Merges are only proposals; the combined draft quotes what it took from each source; revert is exact |
| T4 | **A malicious or careless third-party skill** | Muted by default, adopt gate, hook and MCP consent, licence warning, pinned hash |
| T5 | **The log watcher reads private text** | Identity, paths and timings only; never prompts; local only; it can be switched off per surface |
| T6 | **Hub failure** stops coordination | Advisory by default; git fallback; nothing in project work depends on the hub |
| T7 | **CC Switch, OpenViking or spec-kit catch up** in one layer | Lead with what they lack: overlap, harness visibility, context claims, growth; read their formats rather than fight them |
| T8 | **A format churns** (skills.sh lock v2, plugin manifests) | One adapter per format, each with a fixture test; a breaking change fails one adapter, not the app |
| T9 | **AGPL, BSL or unlicensed code** gets copied in | Ideas only from those projects (D241); MIT and Apache sources may be studied closely |
| T10 | **A bundled item's licence is wrong or changes**, or Sean's library leaks into someone else's | Per-item licence check at index time; a source that loses its licence drops out of the next build; `seed.provenance` (18a §5) |
| T11 | **The hosted relay** becomes a service to run: abuse, uptime, push keys, metadata | Self-hostable as one container; it stores only ciphertext; its metadata exposure is stated plainly in the app |
| T12 | **Phishing with pairing QR codes**, as happened to Signal in 2025 | Only the desktop makes codes; single use, 120-second expiry, safety phrase, new-device alerts with a 24-hour undo |

## 13. Decisions

**Set by Sean on 2026-11-15** ("All nine", his answers that day, and his answers to §14). They are
rows D232–D245 and D252–D262 of [decisions.md](decisions.md).

| # | Decision |
|---|---|
| D232 | Synapse sits one layer above package managers. It reads skills.sh, plugin marketplaces, `apm.yml` and git repos, and keeps a thin `sources.lock` of its own |
| D233 | Overlap is the feature Sources is known for: detect, rank by preference, recommend combining, never merge by itself |
| D234 | Every adopted item is pinned to a commit and hash, and a drift audit feeds the change evaluator |
| D235 | Directions read tiered summaries (L0 line, L1 overview) kept as committed files, checked against their source's hash |
| D236 | The adopt gate (preview, scans, consent for hooks and MCP servers that come along) and a tighten-only policy chain for Synapse's harness |
| D237 | The growth loop: propose → apply → archive, recurring lint, "make this a skill", validity dates |
| D238 | Coordination claims context items (skills, rules, batons, plan items), not just files |
| D239 | Coordination is advisory by default and enforced at hooks and commits. One hub per machine, optional Unraid sync, git as the fallback |
| D240 | Synapse's requirements load with the workspace at session start; course corrections are announced as notices; extra session rules carry a budget, a scope and an end date |
| D241 | Synapse's agent works on the workspace only; project work stays in the surface the user chooses. Ideas, not code, from AGPL, BSL and unlicensed projects |
| D242 | A workspace is made of independent sources, each switchable in whole or part, ordered by preference, muted by default with a listener, and adopted only by choice |
| D243 | Onboarding is a live agent following a recommended script that stays short and meets the baseline; a blank workspace is one click; the interview suggests pre-indexed skill sources; imports go through a holding area |
| D244 | Synapse coordinates multi-agent context across any connected, live surface, with Warpcore as the reference client and no dependence on it. All parsing is modular: Sean's layout is one dialect |
| D245 | Course corrections include everything Synapse needs to do its job, in organisation or content. Each one is announced as a notice and updates the directions so agents can find what changed; every correction names the rule it serves. Owner-only decisions go to the project's asks |
| D252 | Sean's library (his skills, tools, harnesses, frameworks and knowledge) is never used to derive or seed another user's. Folder structure, naming schemes and conventions may be offered. Bundled content comes from published, licensed sources or from defaults Synapse writes fresh |
| D253 | Onboarding offers 6–8 full starter personas, each built from consumable open sources; where a persona has gaps, Synapse authors generic, minimal defaults (§7.5) |
| D254 | Cross-device sync is built in full up front, including a mobile surface and a fast, passwordless sign-in that works with Lockdown, other password managers, or neither (§6.5) |
| D255 | L2 (Sources) and L3 (Directions) are built side by side, as two agent lanes |
| D256 | Synapse runs a hosted relay by default; it may become a paid service later |
| D257 | The relay holds encrypted git bundles so devices that are never online together still sync (size-capped; off with a git remote) |
| D258 | One easy home-server container for every app: the relay, Web Push and the update helper for every server-side app (Warpcore first), installable by a relative novice on Unraid, TrueNAS, Synology or plain Docker |
| D259 | Every user gets a printable recovery kit, with or without a password manager; it is the last way back in |
| D260 | A fallback sign-in page: Cloudflare Access or other single sign-on, sign in with another device by QR, or upload the recovery kit |
| D261 | Founder is its own starter persona, separate from the small-business operator (nine personas) |
| D263 | Onboarding has three ways in: the interview, which builds a tailored setup with no persona pick; skip to choose a starter persona; or a blank workspace. The interview stays within about 15 minutes |
| D264 | Dead content: the user is asked only when it could seriously damage the workspace; a CleanMyMac-style clean-up scan lists everything dead or safe to remove and removes it in one step, archived with provenance |
| D262 | The developer starter persona uses superpowers as its method by default, with spec-kit as the one-click alternative; superpowers' session-start hook counts against the session-start budget |

**Proposed, waiting for Sean** (work would proceed on the recommendation):

| # | Proposal | Why | Alternatives |
|---|---|---|---|
| D246 | Adopting **copies** the item with a provenance stamp by default; linking in place is an option per item | A copy survives the source vanishing, and it diffs in the workspace's own git | Link by default; always link |
| D247 | Plan 17's places gain **Sources** and **Coordination**; Agents folds into Coordination | Each layer needs a home; plan 17 has none for either | Put Sources inside Skills; put Coordination inside Projects |
| D248 | The harness diagram is **derived** from files, never drawn by hand, and has a design view plus a last-run view from real events | Hand-drawn graphs drift and turn to spaghetti; inferred run paths mislead | A hand-editable canvas; a single combined view |
| D249 | Synapse's MCP surface stays at **≤12 tools**, each tagged read-only, creates or destructive | Every tool costs context on every call | Expose the full CLI over MCP |
| D250 | L0/L1 summaries live in **one generated file per folder** rather than beside every item | Fewer files, one diff per folder, easy to regenerate | A sidecar per item; frontmatter fields on the item itself |
| D265 | "Research my public work" searches only links the person gives, shows each result with its source for them to keep or reject, cites every fact, and can be skipped or replaced with a pasted bio | Sean's concern is wrong searches and results; a name search pulls in namesakes | Name search; no research step |
| D266 | Apps with no hooks join Coordination as "advised": directions, claims and warnings, with the git pre-commit hook as the hard stop | They get the same context, and most collisions become a warning plus a block at commit | Watched only |
| D267 | Findings that block or mislead agents arrive live; everything else goes in a weekly digest; seasoned users can switch to all-live | Avoids alert fatigue without hiding what matters | All live; digest only |
| D251 | Stage 5's **plugin system and 3D graph are deferred** until after Stage L; its agent bridge moves into L1 | The harness diagram is the visual that matters; the bridge is needed first | Keep Stage 5 as planned after Stage L |

## 14. Questions for Sean

**Answered on 2026-11-15:**
1. **Course corrections:** everything Synapse needs to do its job, kept findable and in line (D245).
2. **Bundles:** 6–8 full starter personas from open sources, with Synapse writing defaults where
   there are gaps (D253, §7.5).
3. **Sources:** the starting list plus every other published source found; never Sean's workspace
   (D252).
4. **Sync:** in full up front, with the phone and passwordless sign-in for Lockdown users, other
   password-manager users, and people with neither (D254, §6.5).
5. **Order:** L2 and L3 side by side (D255).

Then on 2026-11-15, in a second round:
- **Sean's library:** "Sean's workspace" in D252 means his library of skills, tools and harnesses, not
  its folder structure or naming (D252 amended).
- **The recovery kit** is for everyone, as the last way back in (D259).
- **The hosted relay:** yes. **Encrypted git bundles on the relay:** yes (D256, D257). The relay is
  the one home-server container that also updates every server-side app (D258).
- **The phone and Cloudflare Access:** skip Access on the pairing path if the test shows repeated
  sign-ins, with a fallback sign-in page (D260).
- **Founder:** its own persona (D261).

**The developer default:** superpowers, with spec-kit as the one-click alternative (D262, Sean:
"Yes, superpowers").

**Still open:** D246–D251 and D265–D267 in §13.

## 15. Next: the review, then FigJam journeys

The journeys are drafted in [18b-journeys.md](18b-journeys.md) and drawn on the [FigJam board](https://www.figma.com/board/gS9Ikpr5nT8OE2j6rhC5Jx) (2026-11-15). Each journey shows what the
person wants, what they need to see, and what the chat does at each step.

| Journey | From → to |
|---|---|
| J1 First workspace | Never made one → a baseline workspace with two surfaces wired |
| J2 Blank workspace | Wants to build it themselves → a blank, valid workspace, with the chat used on demand |
| J3 Connect a skills repo | A repo URL → muted source → shortlist → adopt three skills → resolve one overlap |
| J4 Make a harness | "I want reviews of my specs to be strict" → a harness, its diagram, its first gated run |
| J5 A multi-agent day | Claude Code and Codex live on one project → a collision paused → a handoff with a notice |
| J6 Import a seasoned workspace | A large existing setup → holding area → live/dead evidence → promotion in batches |
| J7 Keeping it healthy | A month in → lint findings, a "make this a skill" proposal, a retired session rule |

For each area (Sources, Workspace, Harnesses, Coordination, Onboarding) the journeys answer three
things: what the user wants there, what they must see, and how the connected agent improves the
workspace from the way Synapse structures it.
