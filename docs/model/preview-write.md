# Preview and write

Before anything is written, the person sees every file the new workspace will hold and where each one came from.
Then one step writes it.
This is Stage L item L6.7 ([plan 18 §7.2](../plan/18-workspace-layers.md#72-the-guided-start-d243), steps 5 and 6; screens SY-87 and SY-88).
The code is `sy_plan::preview`; the service's half is in `sy-service`'s `creates` module.

It comes after a starter persona, blank (both [starter-pick.md](starter-pick.md)) or the interview's tailored setup ([interview.md](interview.md)).
All three give Create's spec and a list of placements: the catalog items the setup turns on.
For the interview, the plan previewed is `interview_plan` with the research findings the person kept, or their pasted bio (L6.3, [research.md](research.md)), so the files shown are the setup they saw.

## The steps

1. **Fetch.** The app reads each catalog item to copy, one at a time, with `start_fetch {item}`.
   It shows "Getting 3 of 17" and each failure.
2. **Preview.** `start_preview {spec, keep, fits}` gives every file, grouped, and the Create gate on a trial copy.
   `keep` is the catalog items the person kept. Unticking an item drops it; "Put back" returns it.
   When the person said what they do and an agent app is connected, `skills_fit` also drafts how some copied skills should work for them ([skill-notes.md](skill-notes.md)).
   Each is a file at the top of the Skills group, and can be left out and put back like an item. They go in as `fits`.
3. **Write.** `start_write {spec, keep, fits, dest, git}` writes the same plan into a new, empty folder.
   Then it makes the first commit (unless `git` is false) and runs the gate.
   The folder starts filled in: `create_dest` gives the first free folder named for the app in the home folder (`/Users/<name>/Synapse` on a Mac, then `Synapse-2`…).
   A click on the field opens the system's folder picker in the home folder, where a new folder can be made (the app's `pick_folder` command).
   The written workspace joins the workspaces this device knows, and the app opens it (`workspace_open`) before the last step, so it is already selected in the workspace menu.
4. **Done.** SY-88 shows the agent apps and whether each is connected, the recovery kit, pairing a phone, and where the workspace went.

## Reading a catalog item

`sy_source::catalog::fetch::files` reads one item at its pinned commit:

- It goes through sy-source's git connector, at the commit itself. The checkout lives in the app's source cache, never in a workspace.
- A commit never changes. Once the cache holds it, later reads use no network (`tree::checkout` skips the fetch). So the preview and the write read the item again for free.
- The copy must match the pin: the same content hash and the same commit. Anything else is refused.
- Every file must be text, since Create writes text. An item with a picture or other binary file is refused.

An item that can't be read is **linked instead**: no files are written for it, and `sources.lock` records it as a link.
The preview lists these under "Linked instead", each with the reason.

The app names an item only by its source and path. The service looks it up in the catalog this build carries, so the app can never choose where to read from.

## What the preview shows

Three groups, as SY-87 draws them:

| Group | Holds |
|---|---|
| Contract and context | `AGENTS.md` first, then context, preferences, frameworks, knowledge, projects, and the agent apps' pointers |
| Skills | Each skill folder as one row, the skills index and the registry |
| Connectors and checks | The checks' skills (done gate, close-out, plan-ahead, self-improve), `sources.lock`, the change ledger, `workspace.json`, and each linked connector |

Each row says where it came from: a Synapse default by name, a catalog source (`anthropics/skills`) with its licence, or what the file is for.
Choosing a row shows the start of its text on the right (80 lines at most), with about how many tokens it is.

## The write

The write is one step through Create's writer (`sy_plan::write`): one proposal through sy-write, all or nothing, into a new or empty folder.
A folder that has anything in it is refused, and a failed write leaves the folder as it was.

## The workspaces this device knows

The service works on one workspace at a time: `settings.json`'s `workspace` in the app's data folder.
Every workspace `start_write` or `create_write` writes is added to that file's `workspaces` list, so nothing needs importing afterwards.

| Method | Gives |
|---|---|
| `workspaces` | The open workspace, then the others this device knows that are still folders |
| `workspace_open {path}` | Makes a known workspace the open one. The service exits once it has answered, and the app's next call starts it on the new folder; the app waits until `overview` names it |
| `create_dest` | The home folder, and the first free folder for a new workspace in it |

The workspace menu lists `workspaces` and opens a row with `workspace_open`. The code is `sy-service`'s `workspaces` module.

## Until L6.8 lands (PR #164)

L6.8 gives Create an `adopted` list and a seed record. Until it is merged, this item puts the copies into Create's plan itself.
The seam is clearly named on both sides:

- `sy_plan::start::adopted(item, files, date)` makes one item into a `start::Copy`: its place, its files and its lock entry from `Provenance::lock_entry`.
  A `Copy` has the same fields as #164's `create::Adopted`.
- `sy_plan::preview::place(plan, copies, seed)` puts the copies into the plan Create built, gives each markdown file its permanent ID, and writes `sources.lock`.

**When #164 lands, connect it like this:**

1. In `preview::build`, set `spec.adopted` from the copies (each `Copy` becomes an `Adopted`, field for field) and call `create::build` alone. Delete `preview::place` and `id_for_copy`.
2. Create then joins copied skills to the registry, writes the seed record, and gives each file its catalog source. `seed.provenance` checks them.
3. Check #164's handling of a copied `SKILL.md`. With no `metadata` block (most of the catalog's skills), `sy_model::id::with_id` puts the ID at the top of the frontmatter, which `skills.spec` refuses. With a `metadata` block but no `tier`, the skill schema refuses it. `preview::id_for_copy` gives both an ID and `tier: cross-cutting` under `metadata`. #164 needs the same answer, or the gate fails on real catalog skills.
4. `sy create --persona` can then copy the items too, through the same fetch.

## How a request finds a copied skill

A catalog skill has a name and a description, and no `triggers`. A request is matched against the triggers in `03-skills/skills.registry.json`, so without any, nothing finds the skill ([D298](../plan/decisions.md#d298)).

- `preview::place` adds each copied skill to the registry, the skills index and the paste pack.
- The registry gives a skill with no triggers and no hub up to four phrases from its own words. The copy's file isn't touched, so it still matches its pin.
- The phrases are its name ("design critique"), then what its description quotes ("review this design"). A one-word name is asked for as "the pdf skill", because one word alone fires on ordinary sentences.
- A phrase another skill has is left to that skill.

The rules are the workspace project's ([connections.md](https://github.com/snds/workspace/blob/main/02-shared-references/connections.md)); the code is `sy_plan::phrases`.

A workspace made before this gets the same phrases from `sy registry build <workspace>`, which saves one proposal to review. A registry another tool builds is left to that tool.

A plugin copied whole has no `SKILL.md` at its top, so it isn't a skill in the registry and gets no phrases.

## On the real catalog

`cargo test -p sy-plan --lib real_catalog -- --ignored --nocapture` reads every persona's items from GitHub at their pins (it needs the network).
On 2026-11-17 every item of all nine personas was read. Five fell back to links because they hold a binary file: superpowers and claude-md-management (developer), canvas-design and theme-factory (designer), jupyter-notebook (data).
All nine persona workspaces now pass the Create gate. Three things the catalog's own files hold used to fail it; each is now handled without changing a copy's bytes:

- **Claude Code's own frontmatter fields** (`argument-hint`, `user-invocable`, `disable-model-invocation`, `version` and the rest Claude Code documents) at a skill's top level. The skill schema and `skills.spec` now allow them, each with its type (model-v1 §4.2). Unknown keys are still refused.
- **A folder name that isn't the skill's name.** `blader-humanizer` holds a skill named `humanizer`. A copied skill now goes under its own frontmatter `name` (`start::skill_name`, applied in `start::adopted`), else the catalog item's name. Before its files are read, a placement still shows the catalog's name. A copy whose name is already taken, by one of Create's skills or another copy, is refused.
- **A link to a note that isn't there.** `second-brain` (founder) links `[[Microplastics Detox]]`. A broken link inside an adopted copy (a `mode: copy` entry in `sources.lock`) is now info that names the source and its commit, not an error. The person's own files' broken links still fail. Cleanup offers no fix for it.

## Open questions

- **The tier of a copied skill.** A catalog skill names no tier, so it gets `cross-cutting`, the one tier the skill schema allows with no hub and no triggers in its file. A person may want to place it under a hub later.
- **The done screen's apps.** SY-88 shows each agent app this computer has, and "Connected" when Synapse's entries are in it (`surface_records`). Wiring the new workspace into the apps is L6.1 and SY-81; the "tested 14:19" time the design shows needs a test run that doesn't exist yet.
- **Opening the new workspace.** The app can't switch workspaces yet, so "Open Synapse" goes to the open one.
