---
title: Synapse — One-click asks (choices, a recommendation, and undo)
type: plan
project: 26-synapse
status: decided
updated: 2026-11-24
---

# One-click asks

**TL;DR:** From Sean's design review of Synapse (2026-11-23): an ask should carry its own choices and a recommended choice, so Sean can answer it in Synapse with one click, without opening the session that asked. An open-ended ask has no choices. Synapse shows it with one button, **Reply in Warpcore**, which opens the session there. An answer given in Synapse can be undone. Warpcore is one agent app among several, so answers go back through a general route: to Warpcore, to any agent connected over MCP, or to a hook the person sets up. An open-ended ask opens in the app that asked or in the app chosen in Settings (§4). This page puts all of that into one ask record that Synapse's `asks.md`, Warpcore's task questions and any other agent app share. Sean approved it, and every recommendation in §8, on 2026-11-24. The code comes after Warpcore's redesign, since the coding order is Warpcore first, then Synapse.

Decisions: [D285](decisions.md#d285), [D286](decisions.md#d286), [D287](decisions.md#d287).

## 1. Where things stand

There are two kinds of ask today, and they don't match.

- **Synapse's asks** (`asks.md`, [plan 14 §4](14-open-decisions.md#4-the-asks-file), `sy_hub::asks::Ask`) already have `options` and `rec` for a `decide` ask. But `rec` is free text, so it can't be matched to an option for sure. Options have no ids, and there's no reason given for the recommendation. Nothing marks an ask as open-ended.
- **Warpcore's task questions** (`needs_input` in `packages/contracts/src/engine.ts`, and `TaskWaiting` kind `question` in `tasks.ts`) carry only the question's words and a `permission` flag. Allow and deny answer a permission question. Every other question takes a typed reply in Warpcore.
- **Not covered here:** the destructive-tool prompt (Ask first, `sy_service::mcp::Ask`, SY-05 and D226). That one is answered against a plan hash, has its own timer, and stays as it is. It is never answered from a one-click card (§5).

## 2. The ask record

One shape, used by both apps. Synapse writes it in `asks.md` comments; Warpcore carries it on the question event and in `TaskWaiting`.

| Field | Meaning |
| --- | --- |
| `shape` | `choice` (two to four choices), `yes_no` (a permission question: Allow and Deny), or `open` (no choices; it needs words). |
| `choices` | For `choice` and `yes_no`: each has an `id` (short, unique within the ask), a `label` (what the button says, up to 80 characters) and an optional `effect` (one sentence on what happens next). |
| `rec` | The `id` of the recommended choice. It must be one of `choices`. An `open` ask has none. |
| `rec_why` | One sentence on why that choice is recommended. Required when `rec` is set. |
| `answer` | Once answered: the choice `id`, or the typed words for an `open` ask, kept word for word as plan 14 §4.1 already says. |
| `by`, `via`, `answered` | Who answered, where (`synapse`, `warpcore`, `cli`, `session`) and when. |
| `undo` | While an answer can still be undone: until when, and what undoing it does (§5). |
| `history` | Every answer and every undo, oldest first. An undone answer is kept, marked as undone, never deleted. |
| `reply_to` | The app that asked: `warpcore`, `claude-code`, `codex`, `cursor`, another MCP client's name, or none for an ask a person filed. It picks where the answer goes (§4). |
| `open_in` | Where to reply to an open-ended ask: the task's address in Warpcore, or a link that app offers to the session. Optional. |

**The rules that make one click safe:**

- An ask is `choice` only if every check passes: two to four choices, unique ids, short labels, and a `rec` that names one of them with a `rec_why`. If any check fails, Synapse shows it as `open` and says why in the details. A half-formed ask never gets buttons.
- The choice labels are what the agent wrote. They're shown as its words, not Synapse's. The click sends back only the chosen `id` and its label. A choice can't carry a command, a file or a link that runs.
- Nothing is answered by default. The recommended choice is marked, but it isn't preselected, it doesn't have focus, and it isn't sent on a timeout. Only a click answers.
- `kind` (plan 14 §2: `decide`, `answer`, `do`, `wait`) stays. `shape` is a separate field. A `decide` ask is usually `choice`; a `do` or `wait` ask is never answered with a click, because a click can't do the task.

**In `asks.md`**, the existing fields carry over, so old files still read:

```markdown
- [ ] Where are updates published? <a name="a-updates"></a>
  <!-- sy:ask id=a-updates kind=decide shape=choice who=sean since=2026-10-18
       options="releases: Public releases repo | bucket: Cloudflare bucket"
       rec=releases rec_why="It's free, and the updater already reads GitHub releases." -->
```

- `options` gains an optional `id:` before each label. Old files without ids get `1`, `2`, `3` by position.
- An old `rec` that matches one label exactly becomes that choice's id. One that matches none keeps its text, and the ask reads as `open` until someone fixes it. `sy check` reports it (`asks.rec-unmatched`).
- `shape` defaults to `choice` when there are valid options and a matched `rec`, else `open`.

## 3. How each app shows it

**Synapse** (the needs-you block, Overview and the project's asks):

- `choice` and `yes_no`: the question, then one button per choice. The recommended one has a "Recommended" tag and its `rec_why` beneath it. A click answers at once, then shows "Answered: <label>" with an **Undo** button (§5).
- `open`: the question and one button, **Reply in <app>**, which opens the app from the ask's `open_in`. When the ask has no link, the button opens the app chosen in Settings. When there's no app either, Synapse shows its own answer box, and the words go back by the same route as a click (§4). Warpcore is the usual case, so the button usually reads Reply in Warpcore.
- The details sheet still shows the full context (refs, who asked and when), for anyone who wants to read before they click.

**Warpcore** (the task screen and its notifications):

- The same buttons, from the same fields, so an answer looks the same wherever it was given.
- An answer given in Synapse shows in the task as "Answered in Synapse: <label>", with the time and Undo while it's allowed.

## 4. Where an answer goes, whatever app asked

Warpcore is the agent app Sean uses, but Synapse also works with Claude Code, Codex, Cursor and any other app that connects to its MCP server. So an answer goes back through a **route**, not straight to Warpcore.

**How the route is picked:**

1. The ask's `reply_to`, when that app has a route set up.
2. Otherwise, the default in Settings → Asks → **Answer in**.
3. Otherwise, the `file` route: the answer is written to `asks.md`, as today.

**The routes:**

| Route | How the answer gets there | Undo after it's sent |
| --- | --- | --- |
| `warpcore` | Warpcore's answer route (§7), over the existing Synapse to Warpcore channel. | Warpcore tells the task. |
| `mcp` | For any agent that filed the ask through Synapse's MCP server. A new tool, `asks_wait`, returns the answer when it comes, and `asks_get` reads it. Clients that support it also get a notification that the ask changed. This covers Claude Code, Codex, Cursor and other MCP clients with no code of their own. | The agent sees it on its next asks call, and as a notice. |
| `hook` | A command or a local web address the person sets in Settings. Synapse sends each answer as JSON, on standard input or as a POST. This lets any other agent app, script or tool take answers. | Sent the same way, as an `answer_undone` event. |
| `file` | Written to `asks.md`. The agent reads it in its next session. | Kept in the ask's history. |

**What a hook receives** (version 1):

```json
{ "version": 1, "event": "answered",
  "ask": { "id": "a-updates", "project": "26-synapse", "question": "Where are updates published?", "shape": "choice" },
  "answer": { "choice": "releases", "label": "Public releases repo", "words": null },
  "by": "sean", "via": "synapse", "at": "2026-11-24T01:20:00Z", "undo_until": "2026-11-25T01:20:00Z" }
```

`event` is `answered`, `answer_undone` or `answer_changed`. The payload holds only the ask and its answer, never a workspace file's text.

**The rules for hooks:**

- Only the person sets a hook, in Settings. An agent, a workspace file or an ask can't set one or change it. That's the same rule as registering a helper (K2, D272).
- A command runs directly, without a shell, with the ask's JSON on standard input. A web address must be on this device (`localhost`).
- When a hook fails, the answer shows as **Not delivered**, with a Retry button. Synapse retries with a growing wait. It never drops an answer without saying so.

**Settings → Asks** has three choices:

- **Answer in:** the app that asked (the default), Warpcore, or a custom hook.
- **Open open-ended asks in:** the apps Synapse has found on this device, with Warpcore first when it's set up.
- **Hook:** the command or local address, with a **Send a test** button.

## 5. Undo

An answer from Synapse can be undone. What undo does depends on whether the agent has used the answer yet.

1. **Held for a moment.** A click from Synapse is held for **10 seconds** before it goes to the agent. Undo in that time removes it as if it was never sent. The ask goes back to open, and the history keeps the undone answer.
2. **After it's sent.** Undo stays for **24 hours**, or until the task ends. Now undo can't take the words back, so it does two things: the ask opens again, and the session is told, as quoted data, "Sean took back the answer <label>. Wait for the new answer before going further." If the agent has made changes since, they stay as proposals for review, as every change already does. Nothing is reverted on its own.
3. **Changing the answer.** Picking another choice after an answer is an undo followed by a new answer, sent in one message.
4. **Decide asks.** A `decide` answer becomes a `decisions.md` row through a proposal (plan 14 §4.1). Undo before that proposal is saved drops it. After it's saved, undo writes a proposal that marks the row withdrawn, with the date. It never deletes the row.

Where a wait can't happen (a Warpcore question that would time out within 10 seconds), the answer goes at once and only step 2 applies.

When the route can't take an undo after the answer is sent (a `file` route, or a hook that ignores the event), Synapse says so beside the Undo button before you click it.

## 6. What a click is never used for

- **Ask first** (destructive tools, SY-05 and D226). It stays in its own dialog, answered against its plan hash.
- **Proposals** (Accept or Reject a diff). They keep their own review screen.
- **Access approvals**, such as registering a helper or approving a sign-in (K2, D272). Only Sean does those, in their own place.
- **Permission questions that would widen access.** A `yes_no` question whose `effect` installs a package, adds a secret, or changes a setting goes to `open` and Reply in <app> (§8, Q3).

## 7. What each repository changes

**Synapse** (after the redesign review):

- The routes (§4): `warpcore`, `mcp`, `hook` and `file`; `reply_to` and `open_in` on each ask, filled in from the asking session's app; and the Settings → Asks section.
- The MCP tools `asks_wait` and `asks_get`, and the change notification.

- `sy_hub::asks`: add `shape`, choice ids in `options`, `rec_why`, `history` and `undo`, and keep reading old files. Add the `asks.rec-unmatched` check.
- `sy asks add`: `--choice id:label` (repeatable), `--rec <id>`, `--rec-why "<sentence>"`. Refuse a `--rec` that isn't one of the choices.
- The MCP ask tool takes the same fields.
- The service: `ask_answer { id, choice }` and `ask_undo { id }`. Each hands the answer to the ask's route. None of them sends a workspace file.
- The screens: the buttons, the Recommended tag, Undo, Not delivered and Retry, and Reply in <app> (needs-you block, Overview, project asks).

**Warpcore** (for its own plan; nothing is changed there from this page):

- `needs_input` gains optional `choices`, `rec` and `recWhy`. The engines' `NEEDS_INPUT:` marker gains `CHOICE id: label` lines and a `REC id: why` line. Those lines are checked like any other model output (`question-check.ts`, the quote rules in `prompt/quote.ts`).
- `TaskWaiting` `question` gains `shape`, `choices`, `rec`, `recWhy` and `openIn` (the task's address). `permission: true` becomes `shape: "yes_no"`. Keep `permission` for one release so older clients still work.
- New task events: `answered` (with `via`), `answer_undone` and `answer_changed`. The runner holds a Synapse answer for 10 seconds, and on a late undo it sends the "took back" message (§5, step 2).
- An API route for Synapse to answer and undo, behind the same pairing as the remote context door (w6-01).

## 8. Questions for Sean (answered)

Sean approved every recommendation below on 2026-11-24 ("The recommendations listed in 7 and 8 are approved"). Each one is now the rule.

| # | Question | Answer (the recommendation, approved) |
| --- | --- | --- |
| Q1 | How long is the hold before a Synapse answer goes to the agent? | **10 seconds.** That's long enough to catch a slip, and short enough that the agent barely waits. |
| Q2 | How long can a sent answer still be undone? | **24 hours, or until the task ends.** After that, a new ask is clearer than an undo. |
| Q3 | Can a permission question be answered with one click from Synapse? | **Yes, but only when it doesn't widen access** (§6). One that installs, adds a secret or changes a setting goes to Reply in <app>. |
| Q4 | What's the most choices an ask can have? | **Four.** A fifth usually means the question should be split. |
| Q5 | Where does an answer go when the app that asked has no route set up? | **Warpcore when it's set up; otherwise `asks.md`.** The agent reads the file in its next session, and Synapse says that beside the answer. |

## 9. Tests to write with the code

- An ask with a `rec` that isn't one of its choices reads as `open`, and `sy check` reports it.
- An old `asks.md` with `options` and a text `rec` reads the same as before, with ids by position.
- Nothing is answered without a click: no default, no answer on a timeout, and no focus on the recommended choice.
- Undo inside the hold leaves the agent with nothing. Undo after it sends the "took back" message once, and the history keeps both entries.
- A choice label holding a link or a command is shown as text and sent back only as its id.
- Ask first, proposals and access approvals never show one-click buttons.
- The route is picked in order: the asking app, then the Settings default, then the file.
- An agent's MCP call can't set or change a hook.
- A hook that fails leaves the answer Not delivered, with Retry, and nothing is lost.
- An ask from Claude Code, with no Warpcore set up, is answered by one click, and the agent's `asks_wait` returns it.
