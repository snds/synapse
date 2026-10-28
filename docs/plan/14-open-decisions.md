---
title: Synapse — Open decisions (answers, not work)
type: plan
project: 26-synapse
status: draft
updated: 2026-10-28
---

# Open decisions

**TL;DR:** The baton's **Open decisions** field keeps growing, and it can't be exempt from the 12 KB limit without losing what the limit is for. Most of what's in it isn't work. It's a question waiting for an answer, often one an agent needs before it can go on. Trackers are built for work that ends in an output, so none of them should be where these questions live. Synapse keeps each project's open questions in a plain file beside its baton, called the **asks** file. A tracker gets a copy only of the kinds it can hold well, and only when you turn that on. The baton's field becomes a short view Synapse writes from the asks file, so it stays small without an exception.

Nothing here is built. This page is for review.

---

## 1. The problem

- Synapse's Open decisions field is about 4 KB of one paragraph, a third of the whole baton.
- It never shrinks. An item leaves only when someone edits the paragraph, so settled items stay. For example, D118–D123 and D124–D129 are approved but still listed.
- An exception to the 12 KB limit would let it grow for good. The limit exists so a new session can read the baton quickly.
- A line in a paragraph has no state (open, answered, dropped), no owner, no date and no link. So nothing can sort it, count it or say it's stale.

## 2. What's in the field today

Reading Synapse's field, the items are four different kinds, mixed together:

| Kind | What it is | Examples from the field | Ends in |
|---|---|---|---|
| **Decide** | A choice between options, with a recommendation | where updates are published (a public releases repo, or a Cloudflare bucket); the public name | a D-number in `decisions.md` |
| **Answer** | A fact, a go, or a sign-off an agent needs to continue | confirm or change D101–D105; "Sean's word" on project 18's archive | the answer itself, quoted |
| **Do** | A task for a person that has a real output | rotate the API key a memory note names; try `claude --cloud` once; delete the second roadmap page | the task done |
| **Wait** | Blocked on someone outside | Apple Developer Program (Apple support); a trademark check | the outside party's reply |

Plus context that isn't an ask at all, such as which decisions are already built. That belongs in the decision log or the plan, not the baton.

Only **Do** is work in the tracker sense. The other three are what you pointed at: unfinished, with no artifact, just an answer.

## 3. What trackers offer for a question with no output

| Tracker | Native fit for a decision | How it would work | Catch |
|---|---|---|---|
| **GitHub Discussions** (Q&A category) | **Yes.** A question, with one comment marked as the answer, plus who chose it and when. The API can read and set this (`markDiscussionCommentAsAnswer`; `answer`, `answerChosenAt`, `answerChosenBy`). | One discussion per Decide or Answer ask. Marking the answer closes the ask. | Discussions must be turned on for the repo. Being public or private follows the repo. |
| **GitHub Issues** | By convention only | A `decision` label; the answer is a comment; closing means decided | Closing doesn't record *which* comment was the answer. Issue types exist only for organizations, as far as I can tell (`snds/*` repos are a personal account); to be checked. |
| **Linear** | By convention only | Linear has no issue types; labels are its way to classify. A "Decision" label plus a form template (team or workspace). | The answer is just a comment, and "Done" means decided. It looks like work in every view and in cycle counts. |
| **Jira** | Only if an admin sets it up | A Jira admin can add a **Decision** issue type with its own workflow. Confluence has a decision log, and marketplace apps add more. | It depends on each site's admin. Without one, it's a task with a label. |

**Finding:** only GitHub Discussions models "a question and its chosen answer" natively. The others hold a decision as work with a label. So a tracker can be a **copy**, never the source of truth.

Sources: [Linear issue templates](https://linear.app/docs/issue-templates), [Linear: structure (labels in place of issue types)](https://linear.app/enablement/guide/Structure), [GitHub GraphQL: Discussions](https://docs.github.com/en/enterprise-server@3.20/graphql/reference/discussions), [Atlassian Community: Confluence decision log vs Jira task](https://community.atlassian.com:443/t5/Confluence-discussions/Confluence-decision-log-vs-Jira-task/td-p/668855), [Simple Decision Log for Jira](https://marketplace.atlassian.com/apps/1962325789/simple-decision-log-for-jira).

## 4. The asks file

One file per project, beside its baton and its checklist: `07-projects/<project>/asks.md`. It's plain task-list markdown, readable without Synapse, in the same style as plan 13's checklist (§4 there). Synapse's fields sit in one HTML comment per ask.

```markdown
# Asks — Synapse

- [ ] Where are updates published? <a name="a-updates"></a>
  <!-- sy:ask id=a-updates kind=decide who=sean since=2026-10-18 blocks=i-updater
       options="public releases repo | Cloudflare bucket | Pages site" rec="public releases repo" -->
- [ ] Rotate the API key a memory note names <a name="a-rotate"></a>
  <!-- sy:ask id=a-rotate kind=do who=sean since=2026-10-19 -->
- [x] Confirm D101–D105 <a name="a-d101"></a>
  <!-- sy:ask id=a-d101 kind=answer who=sean since=2026-10-18 answered=2026-11-02
       answer="Keep all five as recommended." by=sean via=app -->
```

The fields:

- **kind**: `decide`, `answer`, `do` or `wait` (§2).
- **who**: the person who must answer. Usually you. For `wait`, the outside party.
- **since**: the date it was asked. Age is shown, so a stale ask stands out.
- **from**: the session or agent that asked, so the answer can find its way back.
- **blocks**: work items it holds up (plan 13 ids). A blocked item in Projects shows the ask it waits on.
- **options** and **rec**: for `decide`, the choices and the recommendation.
- **answer**, **by**, **via**, **answered**: filled in when it's answered, quoted word for word.

### 4.1 Answering

- You answer in the app, with the CLI (`sy asks answer <id> "<words>"`), or in an agent session. In a session, the agent records your words quoted, with the session as `via`. An agent can't answer an ask meant for you on its own judgment.
- A `decide` answer becomes a proposal: a new row in `decisions.md`, with the next free D-number from plan 13's `reserve_id`. You review it like any other writer proposal. The ask then links to the row.
- A `do` ask closes when the task is done. A `wait` ask closes when the reply arrives, and you can turn the reply into a `decide` or `answer` ask.
- An ask can be **dropped**, with a reason. Nothing leaves the file without one.

### 4.2 Old answers

- Answered and dropped asks stay in the file for 30 days, then move word for word to `history/YYYY-MM.md`, the same rule batons follow (D98). Decide-kind answers already live on in `decisions.md`.

### 4.3 Agents asking

- An agent that needs an answer files an ask (`sy asks add`, or a bridge tool once Stage 5 exists) instead of writing it into the baton.
- Once plan 13's W4 signals exist, Synapse can put an open ask in front of the agent that filed it the moment it's answered. It can also tell the session that's waiting.

## 5. The baton's field becomes a view

- The Open decisions field becomes a block that Synapse writes, `<!-- sy:view open-asks -->…<!-- /sy:view -->`, the same way W2 writes the next items (`next-items`).
- It shows the asks that need you, most important first: those that block work, then the oldest. Seven lines (Sean, 2026-10-28), each one sentence with a link to its line in `asks.md`, then "and N more".
- The rest of the baton's text stays yours. The size limit stays as it is, with no exception.
- On a project without Synapse running, the file is still plain markdown, and the view is just the last copy written.

## 6. Copies in a tracker (optional)

Off by default. You turn it on per project, in its settings, because writing to a tracker publishes the question there.

| Ask kind | GitHub repo | Linear (through OAE) | Jira |
|---|---|---|---|
| **do** | an issue | an issue | a task |
| **decide**, **answer** | a Discussions Q&A thread (Sean, 2026-10-28). If the repo hasn't turned Discussions on, Synapse says so and makes no copy; it never falls back to an issue on its own | an issue labelled `decision`, from a form template | a Decision issue if the project has the type; otherwise a task labelled `decision` |
| **wait** | not copied | not copied | not copied |

- The asks file stays the source of truth. If the two disagree, Synapse shows both and asks you. It never overwrites either one silently.
- An answer can come back from the copy: the comment you mark as the answer (Discussions), or your comment that closes the issue. It's recorded with `via=github` and the link.
- Only answers written by the ask's `who` count. Anyone else's comment is shown as a comment, never taken as the answer.
- Linear and Jira copies need Stage 4's sign-in (plan 13's W3). GitHub works now through `gh`.

## 7. Moving what's there now

- Each project's current field moves in its own session, with you there.
- Synapse drafts each line as an ask with its kind, and marks lines that look settled. You confirm, change or drop each one. Nothing is dropped without your OK.
- Synapse's own field goes first. The five batons already over the limit follow, each in its own session.

## 8. What this doesn't do

- It doesn't decide anything for you, and no agent answers on your behalf.
- It doesn't replace `decisions.md`. The asks file holds the question; the decision log holds the answer that stands.
- It doesn't push questions into a tracker unless you turn that on for the project.

## 9. Phases

| Phase | What | Needs |
|---|---|---|
| **A0** | The asks file: format, parser, checks (a missing id, a `blocks` pointing nowhere, a stale ask); `sy asks list / add / answer / drop` | nothing new |
| **A1** | The baton view (`open-asks`), and moving Synapse's field over with you | A0 |
| **A2** | Projects shows asks beside the work list; a blocked item shows what it waits on; answering in the app; a decide answer proposes a `decisions.md` row | A0; plan 13's W2 |
| **A3** | Copies in GitHub (Discussions or issues) | A0; repo settings |
| **A4** | Copies in Linear and Jira | Stage 4 sign-in |
| **A5** | An answered ask reaches the waiting session | plan 13's W4 (Stage 5) |

Exit tests (drafted): an ask's answer is recorded word for word with who and how; a decide answer can't become a row without review; the baton view never exceeds its line count; a copy's answer from anyone but `who` is never taken; moving a field loses no words (`validate-batons.py --lossless`).

## 10. Proposals

These take D-numbers when written into `decisions.md`, after plan 13's P1–P12.

| # | Proposal | Why | Instead of |
|---|---|---|---|
| Q1 | Open questions live in a per-project `asks.md` beside the baton, plain markdown, with four kinds: decide, answer, do, wait | Trackers are built for work with outputs; most of these are answers | Making them tracker tickets; exempting the field from the size limit |
| Q2 | The baton's Open decisions field becomes a view Synapse writes from the asks file, seven lines drafted, and the 12 KB limit has no exception | The baton stays quick to read; the asks keep their state | A size exception |
| Q3 | A decide answer becomes a proposed `decisions.md` row with a reserved number, reviewed like any change | The log stays the one record of what stands | Writing decisions straight from an answer |
| Q4 | Only the ask's `who` can answer it; an agent records your words quoted, never its own judgment | An answer is yours | Agents closing asks they consider settled |
| Q5 | Tracker copies are off by default, set per project; GitHub uses Discussions Q&A for decide and answer asks (Sean, 2026-10-28), and issues for do asks; Linear and Jira use a label or a Decision type | Discussions is the only native fit; publishing is your call | Copying everything everywhere |
| Q6 | Answered and dropped asks move to `history/` word for word after 30 days | The file stays short; nothing is lost | Deleting them |

## 11. Questions for you

1. **Where:** ~~the asks file beside the baton in the workspace (drafted), or in each repo?~~ **Answered by Sean 2026-10-28:** "Keep the asks file beside the baton in the workspace, as drafted."
2. **GitHub:** ~~when copies are on, use Discussions (needs turning on per repo), or issues with a label so everything sits in one list?~~ **Answered by Sean 2026-10-28:** "Use GitHub Discussions Q&A for decide and answer asks when copies are on."
3. **The view:** ~~seven lines in the baton, or another number?~~ **Answered by Sean 2026-10-28:** "Keep seven lines in the baton view, as drafted."

Nothing is open.
