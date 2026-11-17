# Scheduled lint, live alerts and the weekly digest

Stage L item L7.2, [plan 18 §5.5](../plan/18-workspace-layers.md#55-the-growth-loop) and [D267](../plan/decisions.md#d267). Screens SY-50 (Findings) and SY-55 (Weekly digest).

**In short:** the tray service checks the workspace every day at a set time.
What blocks or misleads agents reaches you at once.
Everything else waits for a weekly digest.
Seasoned users can switch everything to live.
Nothing here writes the workspace.

## How it runs

- A thread in `sy-service` (`main.rs`, beside the listener and the change ledger) wakes once a minute.
- Each day at 07:00 it runs the checks afresh and records the run in Health's history.
  Between those runs it reads the latest report the change-driven checker already keeps.
- It marks each finding **live** or **digest** with the organising checks' rule (L3.6, `sy_check::projects::delivery`).
  Live: no baton, no Next action, the wrong layer, no Live handoff, a dead link, a fact out of date.
  Project findings also carry their project's rule and whether they go to the project's asks.
- Each finding gets an area: workspace, knowledge, projects, sources, harnesses, coordination or devices.
  A finding the organising checks file under a project is in projects; the rest go by the check's family (`area_of` in `crates/sy-service/src/findings.rs`).
- The state lives in `findings.json` in the app's data folder: the open findings with when each was first seen, the week so far, and the last twelve digests.
  The workspace is never written.

## Live alerts

- A live finding alerts once, after it has stood for two minutes.
  A link broken for a moment while a file is being written never alerts.
- One pass sends one notification for all its alerts, as the `finding` event.
- It goes through Settings → Notifications: its own switch (`notify.findings`, on by default), quiet hours, and the details-off default.
  Without details the notification says how many findings, never their text.
  While the service is locked the event carries no data.
- With **Send everything live** on (`findings.all_live`), every finding alerts, digest ones included.

## The weekly digest

- A week runs from Monday 07:00 to the next Monday 07:00.
- When it ends, the service closes it as a digest: findings open now and at the last digest, new this week, cleared this week, how many reached you live, and fixes waiting for review.
  New and cleared list up to 50 findings each; the counts stay exact.
- A service that was off for weeks issues one digest for the whole gap.
- It notifies as the `digest` event, with counts only, under its own switch (`notify.digest`, on by default).

## Settings

All are preferences with a scope (D149), read for the tray on this device.

| Key | Default | What it sets |
|---|---|---|
| `findings.all_live` | off | Send everything live. Findings has the switch. |
| `findings.lint_at` | `07:00` | When the daily check runs, and the digest's time. |
| `findings.digest_day` | `monday` | The day the digest goes out. |
| `notify.findings` | on | Live findings notify. In Settings → Notifications. |
| `notify.digest` | on | The digest notifies. In Settings → Notifications. |

A change to the digest's day applies from the end of the current week.
`findings.lint_at` and `findings.digest_day` have no control in the app yet.

## The service's methods

Read-only, on the app's allow-list:

- `findings`: the open findings, live first and the rest by area; the open count against the last digest; how many reached you live this week; the last and next check and the next digest; the areas with nothing found (`FindingsView`).
- `digest`: the week so far and the issued digests, newest first (`DigestView`).

The shapes are exported to `app/src/generated` (`Finding`, `Digest`, `FindingsView`, `DigestView`).

## The screens

Both are views of Checks (`/health?tab=findings`, `/health?tab=digest`), beside Checks, Fixes and Tools.

- **Findings (SY-50):** the live findings first, then the digest's by area.
  A mechanical fix the app can draft is ticked at first; "Fix n selected" drafts them as one proposal to review.
  Each row has its own button: Fix for those, Open (the check's row in Checks) for the rest.
  The side column has the open count against the last digest, how many reached you live, the everything-live switch, the schedule and the quiet areas.
- **Weekly digest (SY-55):** one sentence on the week, four numbers, then what changed (new and cleared).
  The yellow block offers the fixes waiting for review, unless an agent's call already holds the one yellow shape.
  Earlier digests are listed underneath; each opens with `&digest=<first day>`.

## Where the screens differ from the frames

- The digest's four numbers are Findings, New, Cleared and Fixes waiting.
  The frame draws Corrections, Proposals kept and Session start; those come with L3.7, L7.1 and the session-start budget, which haven't shipped.
- "What changed" lists findings that appeared or cleared.
  The frame also lists corrections, source updates and verdicts, which belong to those same items.
- The digest's "Also send to my phone" switch is left out until a phone is paired (L5).
- Row buttons say Fix or Open, not the frame's per-finding verbs (Repoint link, Send to asks, Compare).
  Send to asks comes with L3.9; a row only the owner can settle says so under its meta.

## Tests

- `cargo test -p sy-service findings`: the week's bounds, the plan from Settings, live versus digest and areas, an alert once and only after it settles, everything live, the week closing with its counts and trend, a long gap, the Findings view, the runner on its schedule across a restart, and the events' notices without workspace text.
- `npm test` (`places/checks/findings/model.test.ts`): rows, groups, safe fixes, the trend, week words, the headline, what changed, the schedule line and the quiet areas.
