# Make this a skill

Stage L item L7.3, [plan 18 §5.5](../plan/18-workspace-layers.md#55-the-growth-loop), D237. Screen SY-52. Builds on the growth loop ([growth-loop.md](growth-loop.md)) and on gathering ([gather.md](gather.md)).

**In short:** when you do the same steps by hand in three or more sessions in a month, Synapse offers to make them a skill.
You see the sessions it saw, and you choose whether to draft it.
The draft is a proposal with a route test, so the change evaluator can tell whether the skill held.

## What it reads

Only evidence on this machine. Never a prompt, a transcript or a file's text (LS8).

- **Steps, from the hub's event stream.** Each gate event is one step: a tool and the file it was pointed at (`Edit CHANGELOG.md`), with its session and repository. A `begin` event gives the session's app. That is all a gate event can hold.
- **The route log** (`telemetry/routes/`): which skills each session loaded.
- **The change ledger and the proposal store:** what was already offered, drafted, applied or turned down.

**Personal work only.** A step counts when its repository is the workspace's own, or the persona walls class it `personal` (D15). Steps in an employer repository never feed a draft.

## How it decides

`sy_check::make_skill::candidates`:

1. **Shapes.** Each step becomes its tool and path, with every run of digits made `#`. So `docs/releases/2026-11-03.md` and `docs/releases/2026-11-07.md` are the same step.
2. **Cores.** Two sessions that share at least 3 steps give a core.
3. **The rule of three.** A core done in at least 3 sessions in the last 30 days is repeated work.
4. **By hand.** If one skill loaded in every one of those sessions, the work is already a skill, and nothing is offered.
5. **No spam.** A core that mostly overlaps a stronger one is the same work. At most 3 offers show at once. A core already drafted, applied (on any device) or turned down is never offered again. "Not now" puts an offer off until it is seen in 3 more sessions.

Each offer has a stable key (`ms-` and a hash of its steps), a topic from the files' names, and its evidence: date, app and project for each session.

## Drafting

Drafting runs only when you press **Draft the skill**. It is the gathering from L1.7, with two changes:

- **The evidence is source [1].** The steps and sessions go to the agent fenced as data, like every source, followed by what the workspace already knows about the topic.
- **The record is the growth loop's.** The proposal is saved through `propose_change` (Synapse's harness, review context, the store), with origin `grow`, class `spoke`, the note `make-skill <key>`, a route test (the topic should load the new skill) and a 14-day window.

Nothing is written to the workspace until you apply it.

## The screen (SY-52)

Checks › **Proposals** (`/health?tab=proposals`), `app/src/places/checks/proposals/`.

- **The list** follows the loop: To review, On trial (day N of its window), Archived (its verdict). An offer not yet drafted waits at the top of To review. A drafted one leads the list.
- **A make-skill offer** opens with the one yellow block: what was seen, and **Draft the skill** (or **Apply on trial** once drafted). **Not now** puts an undrafted offer off; on a draft it turns the draft down for good.
- **Under it:** the evidence table (date, app, project) with the steps, and the draft with its guess, test and window.
- **Any other proposal** opens the usual review (SY-04).

The local API: `make_skill` (the offers and the ones that held), `make_skill_draft` (`key`, `id`: the agent account), `make_skill_later` (`key`). The drafting gathering is followed with `gather_run`.

## X19: the two-week trial

X19 asks that, over two weeks of real use, at least one "make this a skill" proposal is accepted and holds. It needs a person and real sessions, so it is the owner's to run.

1. Keep the hub's hooks on in the apps you use (Claude Code's gate hooks write the steps). Keep the route log on.
2. Work as usual. When the same steps show up in 3 sessions, Checks › Proposals shows the yellow block.
3. Press **Draft the skill**, read the draft, then **Apply on trial**.
4. After its 14-day window, the service's daily pass runs the route test and records the verdict.
5. X19 passes when `make_skill` lists that proposal under `held` (its verdict is `holds`). The Archived list shows "Holds".

## Where the code lives

- `crates/sy-check/src/make_skill.rs`: the decision, the evidence text, `held`. Tests in `make_skill_tests.rs`.
- `crates/sy-service/src/make_skill.rs`: reading the hub, the persona walls, "Not now", the view and the API. Tests in `make_skill_tests.rs`.
- `crates/sy-service/src/gather.rs`: `Gatherer::start_grow` and `Grow`.
- `app/src/places/checks/proposals/`: the screen and its words.

## Not yet

- **The tray's "Today's suggestion"** (SY-13) could show the top offer. The tray popover belongs to another item.
- **Steps from apps without hooks.** Log watching (L5.3) sees those sessions but keeps no steps, by design. Their work isn't counted.
- **Evidence after the window.** The evidence is worked out from the last 30 days each time. Once a skill is applied and the steps stop, the offer leaves the list; the proposal stays in On trial and Archived.
