# Make, edit and retire a harness

Stage L item L4.6, [plan 18 §5.4](../plan/18-workspace-layers.md#54-harnesses-you-can-see-and-manage), screen SY-44. Builds on the catalog (L4.1, [harness-catalog.md](../model/harness-catalog.md)), the chat (L1.3, [chat-context.md](chat-context.md)), Synapse's own harness (L1.4, [own-harness.md](own-harness.md)), proposals (L1.5, [proposals.md](proposals.md)) and the archive (L7.1, [growth-loop.md](growth-loop.md)).

**In short:** you make a harness like a skill.
Say what it's for in the chat, or fill in the form.
The compiler finds the parts your workspace lacks, and offers a way to fill each one.
Editing and retiring go through the same page.
Every outcome is a proposal; nothing is written until you apply it.

## The page (SY-44)

Harnesses › **New harness** opens it (`/harnesses?draft=<id>`). An open harness's sheet offers **Edit** and **Retire**.

- **The chat, on the left.** It sends your words and the draft so far to your connected agent. The agent asks only what it needs (what "strict" means, block or warn), then writes the whole harness. Its words join the chat; its harness becomes the draft.
- **The draft, on the right.** One table of reads, steps and gates, each with a status: Found, Ready, or Gap N. It is drawn from the same graph as the diagram (L4.2).
- **Gaps, last.** Each says what is missing and how to fill it: **Draft it** or **Wire it** saves the compiler's own proposal; **Use my own file** wires a file you have; **Accept the gap** keeps it as it is.
- **The form** (Edit the form) shows the same harness field by field: scope, requests that pick it, tries before you're asked, and each gate with its level, what decides it, and what it reads first.
- **Save harness** is the one primary action. It is off while a gap is open or a change is unexplained, and says why.

## The rules

The code is `sy_harness::author`; the service's half is `sy_service::author`.

- **Create** adds `harnesses/<id>.json` at version 1. An id the library or the workspace already has is an edit, not a create.
- **Edit** writes the workspace's copy one version up (seeded from the library's when there is none). It passes only the intent gate (`sy_harness::intent::gate_harness`). Each loosening or change of meaning needs a reason; the reasons become one new amendment. Earlier amendments never change. A retired gate's number is never given to a new one.
- **Retire** moves the workspace's copy to the archive with a line in `ARCHIVE-LOG.md` (`sy_write::archive`). A library harness can't be retired; retiring the workspace's copy of one puts the library's back in use.
- **The form keeps what it doesn't show.** A check's threshold, a judge's calibration, a gate's evidence and its exact reads stay while the gate's decider stays the same. Every library harness reads into the form and back unchanged (a test).
- **Synapse's own harness** (`workspace.correction`) is never made, edited or retired here. The page refuses it, and Synapse's fence refuses its file too.

## Every write is a proposal

Each save, gap fill and retirement goes through `Surface::propose_prepared` (in `sy-service`'s MCP module):

1. Synapse's own harness gates it. The rule it serves is the workspace's contract (`AGENTS.md`). A workspace with no contract can't save one, and the page says so.
2. It is saved with `save_with`: Synapse's fence, the review context (a harness change gets the harness's own parts: what changes and where it relaxes the gate), and an evaluator record with origin `correct`.
3. Its test is a rule-of-three pattern (`harness-<id>-create`, `-edit`, `-retire`), with a 30-day window. A gap fill's is `supply-<id>-<gap>`.
4. A draft the agent wrote names that agent app in the record.

Applying a harness proposal records its hash as reviewed, so the gate can use it.

## The chat is data-bound (LS1)

- The draft goes to the agent inside `<harness-data>` bounds; a closing tag in it is defused.
- The prompt says to write nothing and call no tool that writes.
- The answer is read only from its one ```` ```json ```` block, and only if the schema takes it. Anything else is the agent's words, shown in the chat.

## The local API

| Method | Does |
|---|---|
| `harness_author_new` | A new draft; `form` fills it |
| `harness_author_edit` | A draft of `harness`, the copy the gate uses |
| `harness_author_get` | The draft as it stands (`draft`); reads the agent's answer once its run ends |
| `harness_author_form` | The form's changes (`form`) and an edit's reasons (`reasons`, keyed as the intent gate keys them) |
| `harness_author_say` | Your words to the agent (`say`; `id` is the account) |
| `harness_author_gap` | `gap` and `action`: `fill`, `own`, `accept` or `reopen` |
| `harness_author_save` | Saves the proposal |
| `harness_retire` | `harness` and `reason`; returns the proposal |

In a plain browser the sample answers these (`app/src/mock/harness-author.ts`).

## Not yet

- **Drafts live while the service runs.** A draft isn't kept across a restart; a proposal it saved is.
- **"Use my own file"** shows only when the compiler finds a file of yours that could fill the gap (a wire that changes what it means). Picking any file is not built.
- **A gap with no fill** (a measured check no tool here implements) can only be accepted. Writing the tool is the person's.
- **The visual check.** The screenshot and a11y passes need Chrome, which wasn't available when this was built.
