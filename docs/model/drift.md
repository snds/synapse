# The drift audit

Every item you adopt is pinned in `sources.lock`: its source, commit, content hash and licence.
The drift audit compares what is there now with those pins, and says what moved and where.
It runs in every `sy check`, so Health shows it, and it never reaches the network.
Drift is not an error (D234): a hand edit becomes a change the change evaluator judges.
This is Stage L item L2.5 ([plan 18 §4.5](../plan/18-workspace-layers.md#45-integrity), T10; security review LS5). Screen SY-22.

The engine is `sy_source::drift`. The checks are `sy_check::sources`. On the command line it is `sy sources drift`.

## What it finds

| Check | Severity | What it means |
|---|---|---|
| `sources.local-drift` | medium | Someone edited the adopted copy by hand. Upstream didn't change it. |
| `sources.local-drift` | info | A hand edit you chose to keep. The change evaluator is judging it. |
| `sources.missing` | medium | Nothing is where the adopted copy should be, or it can't be read. |
| `sources.upstream-drift` | low | The listener saw the item change upstream, or stop being listed. |
| `sources.licence` | high | Upstream no longer licenses the item for use. |
| `sources.licence` | low | Upstream's licence changed, and still allows use. |
| `sources.disconnected` | info | The item's source is no longer connected. Its entry stays, so you can see where it came from. |
| `sources.lock` | high | `sources.lock` doesn't read, so nothing can be checked. |

**Local and upstream drift are told apart.**
Local drift is the copy against its pin, read from the workspace.
Upstream drift is the pin against the listener's last listing (L2.3, [listener.md](listener.md)).
The audit never fetches: it reads the listener's state in the app's data folder.
When both happened, both are reported, each as what it is.

## Create's ID line

Create gives every markdown file it writes a permanent ID, adopted copies too (L6.8).
The pin is the hash of the source's bytes, which have no ID line.
So a copy still matches its pin when the only change is that line, in the place Create puts it: under a skill's `metadata`, first in the frontmatter, or in a new frontmatter block.
The rule lives in `sy_model::id::with_id`, and `undo_with_id` undoes it exactly; Create calls the same function.
Any other edit, with or without the ID line, is still drift.
Putting the pinned bytes back keeps the copy's ID.

The ID stays on the copy on purpose: a model v1 workspace needs one on every note (`identity.present`).

## Acting on a hand edit

There are two answers, and each is a proposal you apply or not.
Each carries a change-evaluator record with origin `drift`, whose test is `none`, so only you close it.

- **Keep the edits.** `sy sources drift <workspace> <source> <item> keep` writes a small record in `.sy/drift/<source>/<item>.json`: the pin it was kept against, the copy's hash, and the date. The pin stays, so changes upstream still show. The audit then reports the edit as kept. A further edit is drift again, and so is a new pin.
- **Put the pinned bytes back.** `sy sources drift <workspace> <source> <item> put-back` rebuilds the pinned bytes in a scratch folder in the cache, never in the workspace. For a source in git, it reads the source at the pinned commit first. The bytes count only if they hash to the pin. The proposal's diff shows the edits it removes. If the pinned bytes can't be had any more, it says so: keep the edits, or take the upstream update instead.

`sy sources drift <workspace>` lists what the audit finds; `--json` gives each finding whole.

## Licences (plan 18 T10)

The listener reads each adopted item's licence upstream on every check.
A source that loses its licence drops out: when the pin's licence allowed use and the one upstream now doesn't, the listener raises no update.
Losing it means the licence upstream is none, unreadable, or one that is never copied (the catalog's licence classes).
The update is stopped with its reason in `gate.licence`, and the audit reports it as high.
A change to another licence that still allows use is reported as low.

## Folders pinned by their hash

L2.1 reads a local folder that isn't a git repository in place, with no commit.
L2.4's lock entry needs a commit or a version, so the gate stopped those folders.
L2.5 settles it with no schema change and no migration: such an entry's `version` is `hash:` and its own hash.

```json
{
  "item": {"source": "team-folder", "path": "skills/review", "kind": "skill", "name": "review"},
  "kind": "skill",
  "version": "hash:sha256:915310c893fd983ed2a37baabadf583cd7df0eb66f0849eaa9d5af7dbbd10741",
  "hash": "sha256:915310c893fd983ed2a37baabadf583cd7df0eb66f0849eaa9d5af7dbbd10741",
  "licence": "NONE",
  "adopted": "2026-11-17",
  "mode": "copy",
  "path": "03-skills/review"
}
```

The reader refuses a `hash:` version that names a different hash.
An update from the listener keeps the item pinned this way.
Every lock written before stays valid.

## What SY-22 needs (built in L2.9)

SY-22, the source detail, shows each adopted item's lock and drift.

- **Per item:** the findings of `drift::audit` for that source and item. Each `Drift` has its `kind`, the copy's `path`, the `pinned` and `found` hashes, what the listener saw `upstream`, the waiting `proposal` or `stopped`, and the `licence` pair.
- **The actions:** keep and put back are `drift::keep` and `drift::put_back`, saved with `drift::drift_record`. The local API methods for them belong with the Sources place (L2.9).
- **The diff for put back** is the proposal's own diff.

## Not settled here

- The audit runs offline from the listener's last listing. A source the listener has never checked shows no upstream drift until it does.
- A kept edit is judged by its owner only (test `none`). A test that could prove a hand edit helps is the evaluator's to add.
- The ID rule covers Create's form. An ID added another way (by hand, or by a future migration that places it elsewhere) is drift until the copy is kept or put back.

Tests: `sy-source` `tests/drift.rs`, `sy-check` `sources::tests`, `sy-model` `sources::tests` and `id::tests`, `sy` `sources_drift_finds_a_hand_edit_and_keep_records_it`.
