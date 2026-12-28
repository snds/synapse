---
title: Synapse — Workspaces in place of personas
type: plan
project: 26-synapse
status: partly built
updated: 2026-12-28
---

# Workspaces in place of personas

**TL;DR:** Synapse drops personas. Sean decided this on 2026-11-23: "Let's move forward with the workspace-dedicated model." The unit is now the workspace: one folder and one repo, with one class (personal or employer). Workspaces stay physically apart, but they can still work together in three ways:

- They share tools, harnesses and skills through a shared source, adopted by reference.
- They exchange intent and questions through Synapse, never files.
- A crossing check refuses anything that would carry one class's terms into another workspace.

The folder's class decides which accounts, routing and walls apply.

This replaces the persona-gating draft of the same day. The work-workspace test of `sy create` found that the wall between workspaces was only words in `AGENTS.md`. That draft added personas on top. This plan removes them instead.

## The model

| Piece | What it is | Where it lives |
|---|---|---|
| **Workspace** | A folder with a `workspace.json`, usually its own git repo | Anywhere in the Projects folder |
| **Class** | `personal` or `employer` (or a class the person adds). It is the one field that decides walls, accounts and conduct | `workspace.json` `class` (portable, no secret) |
| **Conduct** | How changes land: direct commits, or a branch, a PR and a human merge | `workspace.json` `conduct` |
| **Accounts** | The identities a workspace may use | The device's access policy, never the workspace |
| **Shared source** | A repo or folder of general tools, harnesses and skills that several workspaces adopt | `sources.lock` in each workspace, pinned and muted by default |
| **Link** | A named relation between two workspaces: what may cross, in which direction, and whether it needs an OK | Each workspace's `workspace.json` `links` |

**What goes away:**
- Per-file `persona` fields.
- Personas as a place in the app.
- Persona-aware placement (Stage 4).
- Sealed facts kept per persona (D64, D111). A secret now lives in the workspace whose class owns it, or in the access process.

**What stays:** the access policy's classes and its two walls that can't be turned off (cross-class and off-device).

## 1 · Each workspace knows its class

- **Create writes `class` and `conduct` into `workspace.json`.** It does this from the spec, so a work profile gets `employer` and the employer-review conduct. `default_persona` is read as the class until it's renamed.
- **The device's workspace list becomes records:** path, id, class, conduct, plus the accounts from the policy. Create adds each new workspace's record. `sy workspaces list|add|set-class` works from the command line first; the app shows it once the redesign hold lifts.
- **The policy gains workspace routes,** which give a workspace its class and identities. Resolution:
  1. A repo remote that matches a route to a non-open class. This is today's rule, and it still wins, so an employer remote can't be talked out of its class.
  2. Otherwise, the route for the folder the command runs in: the nearest ancestor with a `workspace.json`.
  3. Otherwise, `personal`.

  If the folder and a remote disagree, the stricter class wins and Watch reports it.
- **`sy mcp <service>` picks the identity by folder.** This fixes today's `linear-sy` refusal, "no rule says which account to use here".

## 2 · Sharing by reference

Tools, harnesses and skills that suit both workspaces live in a **shared source**: a repo of their own, or the personal workspace's general folders published as one. Each workspace adopts from it through Stage L's Sources layer. That means:

- Items are pinned by commit and hash.
- Items start muted.
- Adopting passes the adopt gate.
- An update arrives as a proposal.

Nothing is copied from one workspace into another by hand or by an agent.

- **An employer workspace may adopt from a personal shared source** when the item is general: a skill, a harness, a tool. The crossing check (section 4) runs on every adopt and every update.
- **A personal workspace never adopts from an employer workspace.** The policy refuses it the way it refuses an employer remote in a personal repo.

## 3 · Workspaces talk through Synapse

A **link** between two workspaces names what may cross and in which direction. This builds on plan 18's project links (`to`, `type`, `crosses`, `needs_ok`), raised from projects to workspaces.

| From → to | What may cross | Needs an OK |
|---|---|---|
| Personal → employer | Intent and questions ("can this workspace use the review harness?") and adopt offers from the shared source | Yes, in the employer workspace |
| Employer → personal | Nothing with content. At most a status a person typed ("done", "blocked") | Yes, every time |
| Either → either | Notices that a shared item changed | No |

Messages go through Synapse's brain API (L8.2), never through files in the other folder. Every message passes the crossing check before it's delivered.

## 4 · The crossing check

This is the gate that makes the wall more than words.

**Where the terms come from.** They stay on the device, in the access process's data folder. They never go in a workspace or in git.

1. **Terms derived from the policy, for free:** each class's route orgs and hosts, its identities' accounts, and its Linear or Jira workspace keys.
2. **Terms the person adds:** one file per class, `classes/<class>/terms.txt`. Today's `deny-terms.txt` becomes the employer class's starting list.
3. **Allowed mentions:** listed per workspace in `workspace.json` `walls.allow`, as a path and a term number, never the term. For example, the personal workspace's pointer to the work workspace.

**Where it runs:**

| Layer | When | Result |
|---|---|---|
| The proposal writer (`sy-write`) | Before any proposal applies | Refused; nothing is written |
| Adopt and update from a shared source | At the adopt gate | Refused, naming the file |
| Messages between workspaces | Before delivery | Held back |
| `sy check`: `walls.crossing` | Every check, the scheduled lint and the Create gate | Critical finding |
| The commit guard | `git commit` | Refused, naming the file and line |

**What a finding shows.** It names the file, the line and the class whose list matched, with the term's number. It never prints the term, because a finding can be shared, sent to an agent, or shown on the phone.

**How it matches.**
- Whole words, case-insensitive, after Unicode normalisation.
- Look-alike letters are folded, using the adopt gate's tables (LS4).
- Org and host terms also match inside URLs.
- Terms under 4 characters match only as whole tokens in code or URLs.

## Tests

- **Class decides the account:** from a folder with no remote, `sy mcp linear` uses the folder class's identity.
- **Remote still wins:** an employer remote in a personal workspace takes the employer class, and Watch reports the conflict.
- **Create registers:** a created work workspace has `class: employer` and its record.
- **One-way sharing:**
  - An employer workspace adopts a general skill from the shared source.
  - A personal workspace adopting from an employer workspace is refused.
- **The crossing check refuses each of these, and the term never appears in any output or log:**
  - a planted employer term in a personal note;
  - a planted employer term in a shared-source update;
  - a planted employer term in a message;
  - a planted employer term inside a URL.
- **An allowed pointer passes.**

## What Warpcore needs to change

1. **Projects root on a workspace and take its class from Synapse's `workspaces.list`.** That's brain API v2 (L8.2). Warpcore stops tracking personas.
2. **Context requests are scoped to the session's workspace.** Cross-workspace context goes only through a link, and brain API v2 enforces this. The lock table names items per workspace (L8.8).
3. **The Linear mirror picks its identity by folder.** Employer and personal Linear workspaces never mix.
4. **Warpcore's lightweight workspace (its D18) is a project-kind workspace.** It uses Create's `workspace.kind: project` wording and the per-project `repo` and `conduct` from the F8 and F9 fixes.

## Decisions

| # | Decision | State |
|---|---|---|
| D278 | Personas are dropped. The workspace is the unit, and its `class` decides walls, accounts and conduct | Decided by Sean 2026-11-23 |
| D279 | Shared tools, harnesses and skills move only by reference, through a shared source adopted with `sources.lock`. Never a copy | Proposed |
| D280 | Links between workspaces are one-way by default. Personal → employer carries intent, questions and adopt offers. Employer → personal carries no content | Proposed |
| D281 | The crossing check runs at five layers (proposal, adopt, message, `sy check`, commit), with terms only on the device and never printed | Proposed |
| D282 | Workspace routes join the access policy. A non-open-class remote still wins, and a conflict takes the stricter class | Proposed |
| D283 | Persona fields, persona-aware placement and per-persona sealed facts (D64, D111, D113) are retired, with their records archived, not deleted | Proposed |

## Build order

Built 2026-12-28 ([SEA-157](https://linear.app/snds/issue/SEA-157)): steps 1 and 2, and the screens of step 7.

- **The record.** `workspaces.json`, beside the access policy, holds each workspace's `class` and `conduct`. `workspace.json` carries both to the next device. A file that can't be read refuses requests instead of guessing.
- **Filled in once.** At start, a workspace with no record takes its class from `workspace.json`, then whose repo it is, then `default_persona`, then the persona that was in focus, else `personal`. A person's own choice is never overwritten.
- **What follows it.** The accounts agents get, commit names, what may leave this device, and settings that apply to one kind of workspace. A remote of another class still wins; the stricter holds, and Watch reports the conflict.
- **Settings > Workspace** replaces the Personas screen. Old addresses land there.
- **Still named by persona:** `instances.toml`, project and skill front matter, and sealed stores (D283).

1. `class` and `conduct` in `workspace.json`, written by Create, and the workspace records. This is small, and F9's `conduct` field on projects already started it.
2. Workspace routes in the policy, and `sy mcp` resolving by folder. This also fixes the `linear-sy` "no rule" refusal.
3. The crossing check's term sources and matcher, in `sy-access`.
4. The check at the proposal, `sy check` and commit layers.
5. The shared-source flow, with the check at the adopt gate.
6. Workspace links and messages, with brain API v2 (L8.2), and the Warpcore changes.
7. Retiring the persona fields and screens, with the redesign.

Threat rows to add before building:
- LS30: a term list leaks.
- LS31: a wrong-folder resolution releases the wrong identity.
- LS32: a look-alike term slips past the match.
- LS33: a link is used to push content the wrong way.
