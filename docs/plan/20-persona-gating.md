---
title: Synapse — Persona gating
type: plan
project: 26-synapse
status: proposed
updated: 2026-11-23
---

# Persona gating

**TL;DR:** The work-persona test of `sy create` (2026-11-23) found that the wall between a work workspace and a personal one is only words in `AGENTS.md`. This plan makes it a gate, in two parts.

- **G1, the crossing check.** It fails when one persona's private terms appear in another persona's workspace. It runs before a proposal applies, in `sy check`, and before a commit.
- **G2, the workspace registry.** Synapse records which persona owns each workspace and which accounts it may use, so routing and sign-in follow the folder.

Both parts reuse what exists: the access policy's classes and walls, the deny-terms list, the commit guard and the proposal writer. The decisions are proposed below as D278–D283. Nothing here is built yet.

## What exists today

| Piece | What it does | Gap |
|---|---|---|
| `AGENTS.md` wall text (Create) | Tells agents to keep work and personal apart | Prose only. Nothing stops a copy |
| `workspace.json` `default_persona` | Says which persona a workspace belongs to | Nothing reads it for routing or credentials |
| The access policy (`sy-access`) | Classes, identities, routes by repo remote, and two walls that can't be turned off (cross-class, off-device) | It decides by git remote, not by folder. A workspace with no remote, or the first commit before a remote exists, has no class. The `linear-sy` refusal "no rule says which account to use here" is this gap |
| `deny-terms.txt` (Stage 3 scan) | Words that must never leave the Mac in a scan summary | One list for everything, used only by the deep scan |
| The commit guard (`sy setup git`) | A pre-commit hook that checks staged files as writes | Doesn't know about personas |
| The name ledger | Classifies every place a name appears (mention, path, pinned) | Only tracks the app's own name |
| `settings.json` `workspaces` | The workspaces this device knows, as paths | No owner, no class, no accounts |

## G1 · The crossing check

### What it catches

Text that belongs to persona Q appearing in a workspace owned by persona P: an employer's name, a client, a product, an internal host, a person, a repo org. It applies in both directions. Work text must not leak into the personal workspace, and personal text must not go into the employer repo.

### Where the terms come from

Every list stays on the device, in the access process's data folder, never in a workspace and never in git.

1. **Terms derived from the policy, for free.** Each class's route orgs and hosts, its identities' accounts, and its Linear or Jira workspace keys. These already name the employer, so the policy is the right source.
2. **Terms the person adds, per persona.** One file per persona, `personas/<id>/terms.txt`, with one term per line, like today's `deny-terms.txt`. The existing deny-terms file becomes the starting list for whichever persona the person picks.
3. **Allowed mentions, per workspace.** A personal workspace keeps a pointer to the work workspace, which is allowed. These are listed in `workspace.json` under `walls.allow` as a path and a term id, never the term itself, the way the name ledger pins a mention.

### Where it runs

Each layer catches what the one before missed:

| Layer | When | Result |
|---|---|---|
| The proposal writer (`sy-write`) | Before any proposal applies | Refused, like a sealed value going into a plain file. Nothing is written |
| `sy check`: `walls.crossing` | Every check, scheduled lint and the Create gate | Critical finding, which blocks the gate |
| The commit guard | `git commit` in the workspace | The commit is refused, naming the file and line |

### What a finding shows

A finding names the file, the line and which persona's list matched, by number: "a term from the work persona's list (#3)". It never prints the term, because a finding can be shared, sent to an agent, or shown on the phone. The person opens the file to see it.

### How it matches

- Whole words, case-insensitive, after Unicode normalisation.
- Look-alike letters are folded, reusing the adopt gate's hidden-text tables (LS4).
- An org or host term also matches inside a URL.
- Terms under 4 characters match only as whole tokens in code or URLs, to keep false positives down.

### Tests

- Each of the following is refused, and the term doesn't appear in any output or log:
  - a planted employer term in a personal note;
  - a personal term in a work skill;
  - a term inside a URL.
- An allowed pointer passes.
- A proposal that would add a term is refused, and nothing is written.

## G2 · The workspace registry

### The record

Each workspace the device knows becomes a record, not just a path:

| Field | Where it lives | Example |
|---|---|---|
| `path` | Device registry | `/Users/me/Projects/work-brain` |
| `id` | `workspace.json` (portable) | `n-…` |
| `persona` | `workspace.json` (portable) | `work` |
| `class` | `workspace.json` (portable), checked against the policy | `employer` |
| `conduct` | `workspace.json` (portable) | `employer-review` (branch, PR, human merge) |
| `accounts` | Device policy, never the workspace | the identity ids this workspace may use |

What can travel goes in `workspace.json`, because it's no secret and the next device needs it. What names accounts stays in the device's policy, as it does today.

### Routing by folder

The policy gains a third kind of route, alongside its routes by remote and by service: a **workspace route**, which matches a workspace's id or path and gives its class and identities. Resolution:

1. A repo remote that matches a route to a non-open class. This is today's rule, and it still wins, so an employer remote can't be talked out of its class.
2. Otherwise, the workspace route for the folder the command or session runs in. The folder is the nearest ancestor with a `workspace.json`.
3. Otherwise, the open class (`personal`).

If the folder says one class and a remote says another, the stricter class wins and Watch reports the conflict. This is the existing cross-class wall, now applied to folders as well.

### What follows the folder

- **`sy mcp <service>` (the `*-sy` entries) picks the identity by folder.** A Linear call from the work workspace uses the work identity and needs no route per repo.
- **`sy route` and session-start notices** load only the owning persona's sources, rules and context.
- **Create registers the new workspace with its persona and class**, through `remember_in`, which then stores a record.
- **`sy workspaces list|add|set-persona`** works from the command line first. The app's workspace menu shows the persona once the redesign hold lifts.

### Tests

- From a folder with no remote, `sy mcp linear` uses the folder's identity.
- An employer remote inside a personal-owned folder is refused, and Watch reports it.
- Create writes the registry record.
- A session in the work workspace asking for a personal context item is refused.

## What Warpcore needs to change

1. **Read workspace ownership from Synapse.** Warpcore projects root on Synapse's project homes (L8.4). They should take the persona and class from the brain API's workspace list (L8.2, add `workspaces.list`), not keep their own copy.
2. **Scope context requests by persona.** A Warpcore session started in the work workspace must not ask for personal context items. Brain API v2 refuses that with G1's rule, and Warpcore's lock table names items per workspace (L8.8).
3. **Linear mirror credentials.** The mirror's `linear-sy` calls pick the app identity by folder (G2), so the employer and personal Linear workspaces never mix.
4. **Project workspaces.** Warpcore's lightweight workspace is Synapse's blank workspace (Warpcore D18). Create's new `workspace.kind: project` wording (F8) fits it, and its project details (F9) give Warpcore a repo and conduct to show.

## Proposed decisions

| # | Proposal | Recommendation |
|---|---|---|
| D278 | The crossing check runs at three layers: proposal, `sy check` (critical) and pre-commit | Yes: each layer catches what the one before missed |
| D279 | Persona terms live only on the device: derived from the policy, plus a per-persona file | Yes. The terms are the secret, so they never go in a workspace |
| D280 | Findings never print a term, only the persona and the term's number | Yes |
| D281 | `workspace.json` carries persona, class and conduct; accounts stay in the device policy | Yes |
| D282 | Workspace routes join the policy; a non-open-class remote still wins; a conflict takes the stricter class | Yes |
| D283 | Brain API v2 exposes `workspaces.list` with ownership, and refuses cross-persona context | Yes, with L8.2 |

## Build order

1. G2's record and `workspace.json` fields, with Create writing them. This is small, and the CLI fixes already started it with F9's `persona` field on projects.
2. G2's workspace routes in the policy, and `sy mcp` resolving by folder. This also fixes today's `linear-sy` "no rule" refusal.
3. G1's term sources and matcher in `sy-access`, which holds the lists.
4. G1 at the three layers.
5. The brain API parts with L8.2 and L8.8.

Threat rows to add before building: a term list leaks (LS30), a wrong-folder resolution releases the wrong identity (LS31), a look-alike term slips past the match (LS32).
