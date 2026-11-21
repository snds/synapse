# Import through the holding area

A long-grown workspace comes into Synapse through a holding area.
Its originals are never touched.
Synapse sorts every item live, dead or unsure, from evidence.
Live items move into your workspace in batches, each item through the adopt gate.
Dead items stay in the holding area, archived with where they came from.

This is Stage L item L6.9 ([plan 18 §7.4](../plan/18-workspace-layers.md#74-importing-an-experienced-users-workspace); D242, D243, D264; journey J6; screens SY-100 to SY-104; exit test X17).
It extends Stage 3's Import: the same read-only snapshot, the same dialect layer and the same deep scan.

The engine is `sy_plan::holding`. The holding area's connector is `sy_source::holding`. The service's methods are `holding_*`. On the command line it is `sy import sort|layout|hold|batches|promote`.

## The steps

1. **Pick (SY-100).** You name a folder. A quick look reads it, writes nothing, and shows its files, its git state, which agent apps read it and its size.
2. **Scan (SY-101).** A read-only snapshot is taken (`sy import snapshot`: tracked files only, at a commit). Then the quick scan sorts every item. It is free: no agent runs. The deep scan's estimate is shown beside it; the deep scan itself runs from Imports, as in Stage 3.
3. **Sort (SY-102).** Each item is live, dead or unsure, with its evidence (below). "It is still used" marks an item live by your word.
4. **Connect.** One proposal adds the snapshot to `sources.lock` as a `holding-area` source. It is muted, and each dead item is switched off in it.
5. **Promote (SY-103).** Live items come in batches: frameworks and references, then skills, then tools, then knowledge, at most 40 to a batch. Each batch is one proposal.
6. **Map the layout (SY-104).** Each top folder, the kind it maps to, how sure, and why. Synapse asks about one unclear folder at a time.

## Live, dead or unsure

The evidence, for each item:

| Evidence | Read from | Says live when |
|---|---|---|
| Route log | `~/.config/snds-workspace/telemetry/routes/*.jsonl` on this device | an agent app loaded it in the last 90 days |
| Git | the original folder's history (read only) | it changed in the last 90 days |
| Change ledger | the snapshot's `06-context/change-ledger.jsonl` | its latest verdict is `holds` |
| Contract | links from files agent apps read at start (`AGENTS.md`, adapters, route files) | one of them names it |
| Links | links from other items | an item that is live on its own links to it |
| Frontmatter | `status`, `valid_until`, `superseded_by` | never; these only say dead |

- **Live:** any live evidence, and nothing that says dead.
- **Dead:** a `dead` ledger verdict or a retiring frontmatter, with no live evidence. Or silence: not loaded, not changed and not linked, while the route log runs at least 30 days.
- **Unsure:** mixed evidence (loaded, but marked deprecated), or silence with no route log long enough to judge by. Silence alone is never dead without a route log.

A wrong "dead" is J6's named risk, so dead needs clear evidence, and unsure is never promoted on its own.

## Through the adopt gate

Every promoted item goes through the adopt gate (L2.4), with its place set by the layout map:

- hidden text stops the item;
- each hook, MCP server and script waits for your yes;
- a file that isn't text stops a copy;
- a place that is taken stops the item.

The batch shows one short fingerprint, its digest: each item, where it lands and its gate's hash.
Promoting repeats the digest, so the batch written is the batch you saw.
One item the gate stops refuses the whole batch and names it; hold it back and promote again.

Each promoted item is pinned in `sources.lock`: the holding area, the snapshot's commit and the item's own hash.
That is its provenance. Undo puts every byte back.

An imported workspace is your own work, so the gate shows no licence warning for it.

## Where things live

| What | Where |
|---|---|
| The snapshot | the app's data folder, `holding/<id>/snapshot@<commit>/`, read-only |
| Its manifest | beside it, `<snapshot>.snapshot.json` (Stage 3's) |
| The record | beside it, `<snapshot>.holding.json`: every verdict and its evidence, the dead items archived with their pin, and the original's fingerprints when the import began |
| The holding-area source | `sources.lock`, muted, dead items switched off |
| Promoted items | the workspace, through proposals |

The record's fingerprints let the screens say "originals unchanged (fingerprints match)".

The holding area is never listened to (L2.3). A snapshot doesn't change.

## Your own layout

Your folder names are kept wherever your workspace's dialect types them the same way.
Otherwise an item goes to the first folder for its kind (`03-skills`, `skills`, `.claude/skills` for a skill).

A folder's kind comes from its files: skill folders with a `SKILL.md`, project folders with a baton or README, and otherwise the type most of its main files have.
Data, images, code, settings, templates and navigation pages don't decide a folder's kind.

When you choose a kind for a folder, the map writes a dialect of your own: the detected one, extended with a rule for that folder. It checks against `dialect.schema.json`.

## Exit test X17

`cargo test -p sy-plan --test x17` runs on `corpus/import/t1c-shape/`, a small workspace in T1c's layered shape.
T1c itself lives only on Sean's Mac.
The fixture has a route log, a change ledger, dated git history, links from the contract and from live items, a deprecated framework, a skill the ledger found dead, a skill not loaded in 214 days, a skill with mixed evidence, a skill that ships a script, and (added by the test) a skill with a zero-width space.

It checks that:

- the sort matches the answer key, live, dead and unsure;
- only live items come in, byte for byte, and the hidden-text skill is stopped at the gate;
- a script waits for a yes, and the batch is refused without one;
- each promoted item is pinned to the snapshot's commit and its own hash;
- dead items stay switched off in the holding area and archived in the record with their pin and evidence;
- the originals are unchanged by fingerprint.

Two more tests check the layout map and that silence with no route log is unsure, never dead.

## Not settled here

- **The horizontal stepper** the designs draw across the top bar (DESIGN-L G6) isn't in Unicron 1.1.0. The screens show the step folio (`STEP 03 // 04`) until it is.
- **A workspace's own dialect** is written by the layout map, but nothing loads a workspace's own dialect file yet.
- **Routing tests after each batch** (J6's "done when"): the batch's proposal carries plan 12's review context, which runs the routing suite on review. An automatic undo when it fails isn't built.
- **The deep scan** stays Stage 3's, started from Imports. Its findings don't feed the verdicts yet.
- **The clean-up scan** that archives dead items in one step is L6.10 ([cleanup.md](cleanup.md)). It also suggests verdicts for unsure items.
- **Hidden-text false alarms: fixed.** The adopt gate used to stop about 24 of Sean's items for Greek letters used as maths (Δ, π). Since #203 it stops a look-alike only inside a Latin word or as a whole look-alike name, link or code; a copy of his skills, frameworks and references now stops none (D276 also lets `hν` through).
