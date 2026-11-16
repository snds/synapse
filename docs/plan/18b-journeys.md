---
title: Synapse — User journeys (J1–J7)
type: plan
project: 26-synapse
status: draft for Sean's review; drawn in FigJam
updated: 2026-11-15
---

# User journeys

**TL;DR:** Seven journeys show what someone needs from Synapse at each step. They run from a person
who has never made a workspace (J1) to an experienced user importing a large one (J6), and on to
keeping a workspace healthy a month later (J7). Each journey has the same six lanes:
1. what they want;
2. what they see in Synapse;
3. what the chat does;
4. which layer of [plan 18](18-workspace-layers.md) it touches;
5. the risk or pain;
6. how we know that step is done.

A matrix by area comes first. This file is the source; the [FigJam board](https://www.figma.com/board/gS9Ikpr5nT8OE2j6rhC5Jx) is drawn from it.
The board sits in the Centric Figma organisation, because the personal Starter plan ran out of agent calls
part-way through. Sean allowed this on 2026-11-15.

_Written by Claude Opus 5.5 · Claude Code · Personal MacBook Pro, 2026-11-15, from plan 18 §15. The
people are types of user, never real people._

## Areas of the workspace

| Area | What people want | What they must see | How the connected agent helps | First-timer vs seasoned user |
|---|---|---|---|---|
| **Sources** | Use other people's skills and tools without risk or duplicates | Every source, its licence, on/off and muted state, waiting updates, overlaps | Summarises a source, recommends adopt, combine or mute, drafts merges | First-timer sees only the persona's picks; seasoned user orders many repos |
| **Workspace and directions** | Things in the right place, and agents that find them | Structure by kind, rule breaks, each item's directions and one-line summary | Explains where things belong, fixes with a notice, answers 'where would an agent look?' | First-timer gets quiet auto-organising with notices; seasoned user sets their own layout and rules |
| **Harnesses** | Know what controls and blocks agents; make one easily | Catalog by controls, gates and supports; the animated diagram; the last real run | Drafts a harness from a sentence, explains any node, tunes gates with evidence | First-timer uses the persona's harness; seasoned user builds and tunes many |
| **Coordination** | Several agents at once with no collisions and clean handovers | Live sessions, claims and time left, pauses with reasons, the family tree, the handoff queue | Explains a pause, writes the handoff, answers 'who is doing what?' | First-timer mostly runs one agent; seasoned user runs many surfaces and machines |
| **Sync and devices** | Everything on every device, fast sign-in, never locked out | Devices, last sync, relay or home-server status, recovery-kit status | Walks through pairing, explains hosted relay versus home server | First-timer uses the hosted relay; seasoned user runs the home-server container |
| **Onboarding and import** | Start fast, or bring an existing setup over safely | Interview progress, the persona card, the file preview, the holding area | Runs the interview, recommends a persona, sorts live from dead | First-timer takes the interview; seasoned user imports |
| **Health and growth** | A workspace that improves instead of rotting | Findings, verdicts on past changes, proposals, the session-start budget | Proposes fixes and new skills, explains each verdict | First-timer gets a weekly digest; seasoned user reads the full ledger |

## J1 First workspace

**Who:** Everyday agent user who has never made a workspace. **From:** Uses Claude and ChatGPT in the browser. **To:** A baseline workspace, two apps wired, phone paired.

| | 1. Install and detect | 2. Interview | 3. Pick a starter persona | 4. Preview and write | 5. First agent session | 6. Phone and recovery kit |
|---|---|---|---|---|---|---|
| **What they want** | Start without learning jargon | Explain what I do, once | Sensible defaults I can trust | Know what will change on my computer | My agent already knows my setup | Check in from my phone, never get locked out |
| **What they see in Synapse** | The agent apps it found, each with a switch | A short chat with progress: step 2 of 6, about 10 minutes | A persona card: what's in it, its token cost, its sources | Every file it will write, grouped, with licences | The session-start card inside the agent app | A pairing QR and safety phrase; the recovery kit to print |
| **What the chat does** | Explains what a workspace is in two sentences | Follows the script; asks a follow-up only when an answer is vague | Recommends a persona with its reasons; offers add-ons | Answers 'what is this file for?' item by item | Shows what the agent read and why | Walks through pairing and why the kit matters |
| **Layer touched** | Onboarding: detect and wire | Onboarding: interview | Sources: persona bundle, sources muted | Workspace: baseline and contract | Workspace: directions and session start | Sync: pairing and recovery kit |
| **Risk or pain** | Jargon overload | The interview drags | The persona is wrong for them | Too many files feels scary | An app that ignores AGENTS.md | Skipping the recovery kit |
| **Done when** | At least one app wired | Done in 15 minutes or less | Persona accepted or edited | Preview approved | The agent cites a workspace file in its first answer | Phone paired and kit saved |

## J2 Blank workspace

**Who:** A tinkerer who wants full control. **From:** Wants to build it themselves. **To:** A blank, valid workspace, with chat only on demand.

| | 1. Choose blank | 2. Skeleton written | 3. Add things by hand | 4. Ask the chat when stuck | 5. First checks |
|---|---|---|---|---|---|
| **What they want** | Nothing opinionated | A valid skeleton and nothing else | My own structure | Help only when I ask | Know it's healthy |
| **What they see in Synapse** | 'Blank (meets the baseline)' and what that includes | A small tree: contract, context, handoff, change ledger | Plain files that open in any editor; placement checked live | A chat button on every item, closed by default | Check results, each with a suggested fix |
| **What the chat does** | Stays silent unless opened | Explains each skeleton file on request | Suggests where a note belongs and cites the rule | Drafts a skill from a description | Explains a failing check and proposes a fix |
| **Layer touched** | Onboarding: blank | Workspace: baseline | Workspace: organising rules | Spine: chat scoped to an item | Workspace: checks |
| **Risk or pain** | Blank feels empty and lost | Baseline files get deleted | Their structure clashes with the rules, so corrections pile up | A chat that's too eager | Noisy findings |
| **Done when** | Picked in one click | Passes every check | Their layout saved as their own dialect | No chat they didn't ask for | Zero errors |

## J3 Connect a skills repo

**Who:** A designer who found a promising skills repo. **From:** A GitHub URL. **To:** Three skills adopted, one overlap resolved.

| | 1. Paste the URL | 2. Indexed, muted | 3. Browse and shortlist | 4. Adopt through the gate | 5. Resolve an overlap |
|---|---|---|---|---|---|
| **What they want** | Try a repo safely | See what's in it | Take only what I need | Trust what I install | No duplicate skills |
| **What they see in Synapse** | A source row: kind, licence, item count, 'muted' | A tree by category, each item's licence and token cost | Switches per item and per category | A preview of every file, hook and MCP server, plus scan results | An overlap cluster: three similar skills ranked by my order, with evidence |
| **What the chat does** | Summarises the repo in plain words | Answers 'which of these fit my work?' | Explains a skill before you switch it on | Explains a hook before you consent | Recommends keep, combine, split or retire, quoting passages |
| **Layer touched** | Sources: connect | Sources: index and listener | Sources: switches and order | Sources: adopt gate and lockfile | Sources: overlap |
| **Risk or pain** | A repo with no licence | A huge repo with a big token cost | Confusing a switch with a copy | A hidden hook or telemetry | A merge that loses nuance |
| **Done when** | Connected and muted | Every item's licence visible | Three skills on | Adoption can be reverted exactly | One overlap resolved and logged |

## J4 Make a harness

**Who:** A product manager. **From:** 'I want reviews of my specs to be strict'. **To:** A harness, its diagram, its first gated run.

| | 1. Ask in chat | 2. Draft the harness | 3. See the diagram | 4. First gated run | 5. Tune and keep |
|---|---|---|---|---|---|
| **What they want** | Describe the outcome in words | Know what will be checked | Understand how it flows | See it stop bad work | Adjust it without breaking it |
| **What they see in Synapse** | Harness catalog, 'New' from chat | The draft: what it reads, its steps, its gates, supply gaps | Design view: nodes, typed edges, gates as pause points | Last-run view: a pulse along the path, stopping red at the gate, with why | The change record: its guess, test and window |
| **What the chat does** | Asks two or three questions: what does 'strict' mean? | Finds gaps; proposes wiring an existing file or drafting one | Explains any node you select | Proposes the fix or an override at the gate | Proposes tightening or loosening, with evidence |
| **Layer touched** | Spine: chat | Workspace: harness compiler | Workspace: harness diagram, design view | Workspace: last-run view from hooks | Workspace: growth loop and change evaluator |
| **Risk or pain** | A vague request | The harness pulls in too many skills | A spaghetti diagram | A gate that fires falsely | Overrides used to dodge the gate |
| **Done when** | Saved with named gates | Every gap filled or accepted | Drawn with no hand layout | A planted bad spec stops at the right gate | Verdict 'holds' after its window |

## J5 A multi-agent day

**Who:** A solo developer with Claude Code and Codex on one project. **From:** Two agents live on one repo. **To:** A collision paused, a clean handoff, a phone approval.

| | 1. Morning start | 2. Claims | 3. Collision | 4. Pause and handoff | 5. Approve from the phone |
|---|---|---|---|---|---|
| **What they want** | Agents start with the right context | Know who's doing what | No overwritten work | A clean handover | Approve while away from the desk |
| **What they see in Synapse** | Coordination: live sessions by app and machine | Claims on a skill, the baton, a branch, with time left | An alert: two sessions, their scores, which one pauses | The handoff with its notice and ready prompt; the family tree | Phone: '1 approval waiting', details shown after unlock |
| **What the chat does** | Answers 'what is each session doing?' | Explains a lease and when it ends | Answers 'why is this paused?' with the score | 'Hand this to Codex' drafts the handoff | Summarises the request before approve or deny |
| **Layer touched** | Coordination: prime and directions | Coordination: leases on context items | Coordination: scoring, enforced or advised | Coordination: handoff and notices | Sync: relay and phone web app |
| **Risk or pain** | An app with no hooks can only be warned | A stale lease after a crash | A false collision | Context lost at handoff | Unreliable push on iOS |
| **Done when** | Both sessions primed from the contract | Claims visible to both | The lower score paused or warned, as its app allows | The next agent reads the notice | Approved with one Face ID |

## J6 Import a seasoned workspace

**Who:** A long-time agent user with a large, grown workspace. **From:** A big existing setup in their own layout. **To:** Live items promoted in batches, dead ones archived.

| | 1. Connect the existing setup | 2. Holding area | 3. Live versus dead | 4. Promote in batches | 5. Overlaps and layout |
|---|---|---|---|---|---|
| **What they want** | Keep everything I built safe | See what Synapse thinks of it | Keep what works, drop the dead weight | Move at my own pace | My layout respected |
| **What they see in Synapse** | Import picker: folder or repo; 'originals never touched' | The holding area as a source, with inventory and scorecard | Each item tagged live or dead, with its evidence | Batch promotion with a preview | Overlaps with other sources; how folders map to kinds |
| **What the chat does** | Explains what the scan does and what it costs | Answers 'why do you think this is dead?' | Groups items into sensible batches | Reconciles overlaps | Maps their folder names to kinds and asks when unsure |
| **Layer touched** | Onboarding: import | Sources: holding area | Onboarding: evidence from route log, ledger, git | Sources: adopt gate | Workspace: dialect layer and overlap |
| **Risk or pain** | Fear of losing work | The deep scan's cost | A wrong 'dead' verdict | A big-bang move breaks routing | A layout that maps badly |
| **Done when** | Originals unchanged, by hash | Every item classified | Dead items archived with provenance | Routing tests pass after each batch | Nothing lost against the original index |

## J7 Keeping it healthy

**Who:** Any user, a month in. **From:** A workspace in daily use. **To:** Fewer findings, a new skill, a lean session start.

| | 1. Weekly lint | 2. A course correction | 3. 'Make this a skill' | 4. A session rule retires | 5. A source update arrives |
|---|---|---|---|---|---|
| **What they want** | The workspace isn't rotting | Know what Synapse changed | Capture work I keep repeating | Keep session start lean | Stay current without risk |
| **What they see in Synapse** | Overview: findings by area, each with a fix | A notice in the next agent's session start | A proposal: the repeated steps and a draft skill | Session rules with budget, scope, end date and verdict | The listener's inbox: 'repo B improved skill X' |
| **What the chat does** | Explains each finding and batches the fixes | Explains why it changed something and which rule it served | Drafts the skill with its test and window | Explains why a rule retired | Shows old versus new and recommends adopt or skip |
| **Layer touched** | Workspace: growth loop | Spine: course correction and notice | Workspace: make this a skill | Spine: session rules and change evaluator | Sources: listener |
| **Risk or pain** | Alert fatigue | A correction that surprises the user | Proposal spam | Session start bloats | An update breaks a working skill |
| **Done when** | Findings trend down | Every correction has a notice and a rule | At least one proposal accepted and holding | Session-start tokens under budget | Update adopted and revertible |

## Questions for Sean

Sean answered on the FigJam board on 2026-11-16.

1. **'Research my public work' in J1.** Sean: no problem in principle; the risk is wrong searches
   and wrong results. Proposed safeguards (D265):
   - Search only the links the person gives (a site, a GitHub profile, a portfolio). Never search by
     name, which is how a namesake gets mixed in.
   - Show what was found as a list, each item with its source, for the person to keep or reject.
     Nothing is used until it is kept.
   - Every fact Synapse draws from it cites its source. Anything it couldn't confirm is marked
     unsure.
   - The step can be skipped, and pasting a short bio instead is always offered.
2. **The 15-minute ceiling.** Sean: it feels right. He added that onboarding has three ways in
   (D263):
   - **the interview**, which builds a setup tailored from the answers. Someone who completes the
     interview doesn't pick a persona from the list;
   - **skip to choose a starter persona**;
   - **a blank workspace.**
3. **J5: apps with no hooks.** Sean asked for an explanation.
   - **The problem.** Some agent apps let Synapse step in before a write happens, through a hook:
     Claude Code does, and so does Codex's runner. Others don't, such as Cursor's editor agent,
     Ollama clients and chat apps. For those, Synapse can't pause a write. It can only see the
     write after it happens.
   - **Option A, "advised":** the app joins Coordination. It gets its directions and sees claims.
     Synapse warns it (and you) about a collision. The git pre-commit hook still stops a commit that
     touches someone else's claim.
   - **Option B, "watched only":** Synapse just records what the app does and doesn't give it
     claims.
   - **Recommendation: A (D266, proposed).** It gives these apps the same context and turns most
     collisions into warnings plus a block at commit.
4. **J6: who confirms a "dead" verdict.** Sean: the user, but they shouldn't be bothered unless dead
   content could seriously damage the workspace's integrity. He also wants a CleanMyMac-style clean-up
   scan that highlights anything dead or safe to remove (D264).
5. **J7: digest or live findings.** Sean asked for more detail.
   - A **weekly digest** gathers everything found into one summary.
   - **Live findings** show each one as it is found, as a badge or notification.
   - **Recommendation (D267, proposed):** live only for findings that block or mislead agents (a
     broken route, a failing gate, a collision); everything else in the weekly digest. Seasoned
     users can switch to live for everything.
