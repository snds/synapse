---
title: Synapse — Self-improvement and calibration rounds
type: plan
project: 26-synapse
status: approved
updated: 2026-10-28
---

# Self-improvement and calibration rounds

**TL;DR:** Tools like the visual review improve themselves from the owner's feedback by default, behind the intent gate. Feedback isn't always an order to change, so each piece is weighed before it becomes a proposal. Once a month (the owner's setting) the app runs a **calibration round** like the visual QA trial's rounds 1–3. The owner writes notes first and they're sealed. Several fresh sessions review without memory or other sessions. The app then measures how far the reviews reach the notes, and the result tunes the tool. Set by Sean, 2026-10-28.

Approved 2026-10-29 (D156–D160). §5 says what's built.

---

## 1. Two modes of review

| | Normal use | Calibration round |
|---|---|---|
| **Why it runs** | The owner's feedback, a change, a request | The schedule, or the owner's "run one now" |
| **Memory, earlier sessions, earlier reports** | **Read them.** A review usually answers the owner's own feedback, so it looks for guidance it might miss and lists what it used ("Guidance used") | **Out of reach.** No memory service, no other session's transcript, no earlier round's evidence |
| **The owner's notes** | Whatever the owner has said | Written before the round, sealed to the owner's key, opened only for the comparison |
| **Chat while it runs** | Anything useful | The step it's on, never a finding, a count or a gate result; "done" at the end |
| **Output** | A report the owner reads and answers | A report per session, plus a comparison the owner reads after their verdict |

A new or irrelevant finding in normal use isn't a failure: the owner calls it out when the report comes back, and that is feedback too.

## 2. Self-improvement, judiciously

Feedback becomes change only through proposals (D116), and each proposal passes the intent gate before it's trusted (Stage H, I1–I4). Before a piece of feedback becomes a proposal it's sorted:

| Kind | Example | What happens |
|---|---|---|
| **Directive** | "Curves must be built so they can be animated" | A proposal: a harness expectation, a checker case, or a skill rule |
| **Preference** | "Chips are oversized for their usage" | A proposal scoped to the project, unless it recurs across projects |
| **Context** | "The planet lab was in its earliest stages" | No proposal; it sets the stage and severity for this project |
| **Question** | "What use are agent gates to users?" | An answer, and a proposal only if the answer shows a gap |
| **Not a change** | A finding the owner disagrees with, with no rule behind it | Recorded as a disagreement; one is noise, a pattern is a proposal |

A rule enters a shared skill or harness only on a directive, on the owner's word, or when the same preference shows up in a second project. A loosening needs an amendment with its reason (I3), so self-improvement can't quietly lower the bar.

## 3. Calibration rounds

1. **Due.** The app adds an ask to the project the tool belongs to (plan 14): "Calibration round for visual QA is due". It shows the last round's result and which surfaces it will use.
2. **Notes first.** The owner writes their verdicts for each surface in the app. The app seals them at once to the owner's certificate (`plant.py seal-file`, `vqa-held-out/1`) and keeps only the sealed file in the workspace.
3. **Sessions.** The app starts one fresh session per surface, `N` rounds deep (default 1; the owner's setting). Each prompt says "calibration round", so the skill applies §1's right-hand column. The agent app starts with memory plugins switched off, and the sandbox denies `held-out/`, sealed files and other sessions' transcripts.
4. **Comparison.** After every session says "done" and the owner has recorded their verdicts, the app (or an agent the app starts) compares each report with the opened notes. It scores each note as raised, partly raised or missed, by layer, and lists independence leaks. The comparison is sealed beside the notes.
5. **Result.** One line per tool on the project's page, such as "visual QA, October: 14 of 22 notes raised, 6 partly, 2 missed; weakest layer IA and content". Each miss becomes a candidate under §2. A trend chart shows the months side by side.

## 4. Settings

- **Cadence:** monthly by default; weekly, quarterly, or off.
- **Depth:** sessions per surface per round (default 1).
- **Surfaces:** the owner picks which work a round reviews. By default it uses the surfaces of the last round.
- **Reminders:** an ask in the project, plus a notification on the due day.

## 5. What's built (2026-10-29)

- **Two modes (D156):** `lead-visual-qa`'s step 6 in the workspace: normal use lists "Guidance used"; a calibration round reads none of it.
- **Feedback sorting (D157):** a harness proposal that answers feedback carries `feedback` (`kind`, `quote`, `projects`, `owner_word`). `propose::missing` refuses context, a question or a disagreement, and a preference seen in only one project unless the owner said so (`sy_harness::propose::feedback_problems`).
- **Schedule (D158):** `calibration.cadence` in the shared preferences, set on the Harnesses screen's Checks tab (weekly, monthly, quarterly, off). `sy calibrate due <workspace> <baton> --who <name>` files a due round as an ask in that project (a proposal to review, plan 14). The service doesn't file it on its own yet; that waits on a daily tick in the service.
- **Isolation (D159):** `sy calibrate start --request … --surfaces "a|b" --round … --out …` writes `calibration-settings.json`. It denies reading `held-out/`, sealed files, the trial document, the memory store and other sessions' transcripts, and switches off each memory plugin by its full id from your own `~/.claude/settings.json`. It prints one `claude --settings … "<prompt>"` line per surface. The app starting those sessions itself waits on Stage 5's agent bridge.
- **Score and trend (D160):** `sy calibrate score <workspace> <comparison.json> --record` checks a `calibration-comparison/1` file and keeps only its counts. The Checks tab shows each tool's last round as one line, and whether one is due. Seal the comparison itself with `plant.py seal-file`.
- **Already there:** sealing (`plant.py seal-file`, `open-file`), the trial's rounds 1–3, the intent gate (D161–D164).

## 6. Proposals

Approved by Sean 2026-10-29 as D156–D160.

| # | Proposal | Why |
|---|---|---|
| C1 (D156) | **Two modes of review:** normal use reads memory and earlier sessions and lists what it used; a calibration round reads neither | Sean, 2026-10-28: guidance should be found in normal use, and isolation is only for measuring |
| C2 (D157) | **Feedback is sorted before it becomes a proposal** (directive, preference, context, question, not a change); a rule enters a shared skill or harness only on a directive, the owner's word, or a second project | Feedback isn't always a binary order to change |
| C3 (D158) | **Calibration rounds run on a schedule the owner sets, monthly by default,** started by the app as an ask in the tool's project | The trial's rounds are the strongest evidence a tool has; they shouldn't depend on someone remembering them |
| C4 (D159) | **A calibration session starts with memory plugins off and the held-out material denied by the sandbox,** and says so in its report if anything reached it anyway | Round 3 leaked through a memory plugin in four of five sessions |
| C5 (D160) | **The comparison is scored per note and per layer,** sealed, and summarised as one line and a trend on the project's page | So the owner sees whether the tool is getting closer to their judgement, month by month |
