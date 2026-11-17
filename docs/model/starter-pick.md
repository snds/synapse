# Skip to a persona, or a blank workspace

Anyone can skip the interview and pick a starter persona, or ask for a blank workspace.
Both end in Create, the one generator.
This is Stage L item L6.6 ([plan 18 §7.2–§7.3, §7.5](../plan/18-workspace-layers.md#72-the-guided-start-d243); D263; screens SY-80, SY-85, SY-86).
The code is `sy_plan::start`.

## The one function

`sy_plan::start::apply(catalog, choice, spec)` turns a choice into Create's spec.
It is the only place a persona pick becomes Create's inputs.
`start::spec(catalog, choice, person)` starts a spec from a name and calls it.
The app, the service and `sy create --persona` all come through here, and so will the interview's tailored setup (L6.2) and the preview and write (L6.7).

- **A persona:** its bundle's Synapse defaults (the common base's and its own) go in the spec's `defaults`, after any the spec already names.
  The bundle items that are on come back as **placements**: where each goes, copied or linked, with its source, commit and licence.
- **Blank:** the common base's Synapse defaults only (the starter contract, the done gate, learning routing, the change ledger, session start and end, the contract section).
  No catalog items, so no skills, method or connectors from any source.

Every persona's workspace, and the blank one, passes the Create gate (`cargo test -p sy-plan --lib start`).

## Where each kind of item goes

The placements follow the X18 test in L6.8 (PR #164):

| Kind | Goes to | How |
|---|---|---|
| Skill, plugin | `03-skills/<name>/` | Copied; it joins the registry like any other skill |
| Folder (a filing template) | `00-bootstrap/templates/<name>/` | Copied |
| Connector (MCP server), anything else | Nowhere | Linked: read in place, never copied (D246) |

`<name>` is the item's name as a folder: lowercase letters, digits and hyphens.

## The catalog this build carries

The app has no repository to read the catalog from.
`sy_source::catalog::Catalog::builtin()` reads the files of `catalog/starter/` that were compiled in.
A test checks they are every file in the folder, unchanged, so a new persona can't be left out.

## The blank skeleton

`start::skeleton(plan)` groups a plan's files into the baseline's parts (plan 18 §7.2), in order: the contract, the context, routing, the handoff, session start and end, the checks, the change ledger.
Each part has a file that stands for it and the files it holds.
The blank screen (SY-86) shows them as a tree and says what each is for.

## Where to use it

- **The command line:** `sy create --persona <id>|blank --name "<your name>" --out <new folder>`.
  With a spec file, `--persona` adds the persona's defaults to it.
  It lists the catalog items the persona turns on, which aren't placed yet.
- **The service:** `start_options` (the nine cards and the base they share) and `start_plan` (a choice, with an optional name, as a spec, its files, its skeleton, its placements and the gate).
  Writing is `create_write` with that spec.
- **The app:** `/start`, a full window with no sidebar: the welcome (SY-80), the personas (SY-85), blank (SY-86), and the step after a pick.

## When L6.8 lands (PR #164)

Create gains `adopted`: catalog items to copy or link, each with its lock entry, and a seed record.
Then:

1. `start::apply` fills `spec.adopted` from the placements: each copy's files read from its source at the pinned commit, and `Provenance::lock_entry` as its entry. `Spec`'s literal in `start::spec` gains `adopted: Vec::new()`.
2. `sy create --persona` stops saying the items aren't placed.
3. The app's "From the catalog, not written yet" list becomes part of the preview (SY-87, L6.7).

Reading a copy's files at its commit needs the network, or a cache from the app's build.
Neither exists yet; that is the open part of L6.7.

## Open questions

- **The interview button.** "Answer a few questions" opened Stage 3's Create form until the interview was built. Now it opens the interview (L6.2, [interview.md](interview.md)).
- **The name.** The skip path asks only for a name, on the step after the pick. The designs put "About you" before the persona step; that step belongs to the interview (L6.2).
