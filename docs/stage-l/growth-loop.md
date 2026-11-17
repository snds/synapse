# The growth loop: propose → apply → archive

Stage L item L7.1, [plan 18 §5.5](../plan/18-workspace-layers.md#55-the-growth-loop), [plan 16](../plan/16-change-evaluator.md), D237. Screen SY-52.

**In short:** when a change's trial window closes with a verdict, Synapse proposes what comes next.
It keeps a change that held and archives what it replaced, reverts one that made things worse, and retires one that was never used.
Each follow-up is a proposal a person applies or turns down. Nothing is deleted.

## The loop

1. **Propose.** Every change to a rule, skill or harness is a proposal with review context and an evaluator record (L1.5, [proposals.md](proposals.md)).
2. **Apply, on trial.** Applying it writes one change-ledger row. Its window starts (14 days by default).
3. **Verdict.** When the window ends, the evaluator records `holds`, `probation`, `regressed` or `dead` (plan 16). Probation keeps the trial open.
4. **Follow up.** For a closing verdict, the loop proposes the next step:

| Verdict | Step | The proposal |
|---|---|---|
| `holds` | **archive** | Each live item the changed item `refutes` moves to the archive. It gets `valid_until` and `superseded_by` naming the newer item ([validity.md](../model/validity.md#retiring-an-item-with-nothing-lost)) |
| `holds` | **keep** | The changed item replaced nothing, so there is nothing to write and no proposal |
| `regressed` | **revert** | The change's own files go back, exactly, from its saved proposal. A file it created is archived, not deleted |
| `dead` | **retire** | The item the change added (its `ref`, and its `fires` paths) moves to the archive |

## Rules the loop keeps

- **Never a direct write.** Each follow-up is saved with `Store::save_with`: Synapse's fence, review context showing the verdict, and a record with origin `grow`.
- **The follow-up is judged too.** Its record has its own guess and window. An archive keeps the change's route or repeat test; a revert or retire has test `none`, so only the owner closes it.
- **Once per change.** The record's note says `follow-up of <change id>: <step>`. A waiting, applied or turned-down follow-up in the store, or an applied one in the ledger, stops a second.
- **Undo already reverted it.** A `regressed` verdict written by Undo needs no revert.
- **Blocked, not guessed.** If a file changed since the change was applied, or the change's proposal isn't on this device, the loop proposes nothing and says why.

## Archiving with provenance

`sy_write::archive::retire` (and `retire_all` for several items):

- **The item moves** to the layout's archive folder under its own path (`_archive/rules/old.md`). A skill moves with its whole folder.
- **Its frontmatter says why:** `valid_until` (today, unless it already ends earlier) and `superseded_by` when a newer item replaced it. A skill keeps `valid_until` under `metadata`.
- **A provenance line** goes in the archive's `ARCHIVE-LOG.md`: archived file, original path, date, reason, and what replaced it. The log is created when the archive has none.
- Applying is compare-and-swap and all or nothing; undo puts every byte back.

## In the service and the app

- The service's daily ledger pass proposes the due follow-ups after the verdicts (`sy_service::growth::tick`).
- The `growth` call returns each proposal's place in the loop (`review`, `trial` with day N of its window, `archived` with its outcome) and the follow-ups that are blocked. With `{"propose": true}` it proposes the due follow-ups first.
- Checks › Fixes shows a trial's day count (`Day 9 of 14`, `ends 22 Nov`), an archived proposal's verdict, and which follow-up a proposal is.

SY-52's full layout (the yellow "make this a skill" block, its evidence and draft) belongs to L7.3, which builds on this.
L7.3 built it: Checks › Proposals, and [make-skill.md](make-skill.md).

## Where the code lives

- `crates/sy-write/src/archive.rs`: `retire`, `retire_all`, the log.
- `crates/sy-check/src/growth.rs`: `follow_ups`, `propose`, `stages`. Tests in `growth_tests.rs`, with fixture ledgers and windows.
- `crates/sy-service/src/growth.rs`: `tick`, `view`; the `growth` call in `api.rs`.
- `app/src/shared/review/growth.ts`: the loop's words for a row.
