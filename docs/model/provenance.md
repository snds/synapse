# Provenance and revert

Every adopted or combined item can say where it came from.
Any adoption can be taken back, and the workspace comes back exactly as it was.
This is Stage L item L2.6 ([plan 18 §4.5](../plan/18-workspace-layers.md#45-integrity), threat T3; exit test X6). Screen SY-26 promises it; the item views show it.

The engine is `sy_write::provenance`, `sy_write::ledger::revert` and `sy_write::sources::{stamp, take_back}`.
The service's methods are `adopt_provenance` and `adopt_revert`.

## Where did this come from

The answer is read from two places. Nothing new is stored.

- **`sources.lock`** gives the item's entry: its source and key, commit or version, content hash, licence, the date it was adopted, where the copy is, and for a combined item `combined_from`. The source's own record gives where the source lives.
- **The change ledger** gives the row that recorded the adoption: its id, time and origin (`adopt` or `combine`). A later verdict with the same id means the row is closed.

The answer also checks the copy against its pin: it matches, it was edited since, it is missing, or the item is linked and has no copy.
A combined item lists each item it took passages from, with that item's own pin when the lock has one.
A source that was disconnected keeps its items; the answer says the source is gone.

`adopt_provenance` takes `{source, item}`, or `{path}` for any file inside a copy, or nothing for every adopted item.

## The stamp

When a proposal that adds or changes a lock entry is applied, the entry's `change` field is set to the ledger row's id.
This happens in the same all-or-nothing write as the files and the row.
The text saved for review stays as it was; the stamp is fixed by the row id, so undo can work it out again.
An entry that already names its row keeps it. An update gets the update's row.
A proposal applied without an evaluator record writes no row and no stamp.

## Revert

`adopt_revert {source, item}` finds the applied proposal that adopted the item: by the row the entry names, or, with no stamp, by the latest applied proposal whose lock change wrote exactly this entry.
It then undoes that proposal:

- Every file it wrote goes back byte for byte. Files it created are removed.
- **Folders it created are removed too**, once they are empty. A folder that was there before stays, even if it is empty. A folder that now holds someone else's file stays.
- Its lock entry goes, along with any switch it turned on.
- Its ledger row gets a closing verdict (`regressed`, by the owner). The ledger is never edited.

If the lock has changed since (another item adopted, say), only this adoption's parts of the lock go back: its entries, the sources it changed and the order of preference if it changed it.
Everything else in the lock stays. The lock is then written in the engine's own form.
If one of those parts changed since (the item was updated, say), the revert is refused and nothing is written. Revert the update first.

Plain `undo` stays strict: it refuses when the lock moved at all.

## Exact revert (X6)

X6 compares the whole tree, folders and files, byte for byte, before the adoption and after the revert.
The only difference allowed is the ledger, which gains its row and its verdict.
Tests: `sy-write` `provenance::tests` and `proposal::tests` (`undo_removes_the_folders_*`, `a_failed_write_*`), `sy-source` `tests/adopt.rs` (`x6_*`, `l2_6_*`), `sy-service` `adopt::tests::provenance_then_revert_through_the_service`.

A failed apply also takes back what it had written so far, including new files and folders.

## Not settled here

- Applying a removal can leave a folder empty, and that folder stays. Undo puts the file back into it, so revert is still exact.
- Proposals applied before this item recorded no folders, so their undo leaves folders as before.
- The app has the methods and the words (`app/src/lib/provenance.ts`). Drawing the "Where it came from" rows and a Revert action belongs to the item view (SY-31) and the Sources place (L2.9).
