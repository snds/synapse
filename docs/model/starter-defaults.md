# The starter defaults

Some things a starter persona needs have no published source with a licence that allows use.
For those, Synapse writes small, generic defaults of its own.
This is Stage L item L6.5 ([plan 18a §4](../plan/18a-starter-personas.md), D252, D253).
The files are in `templates/defaults/`; the code is `sy_plan::defaults`.

## What there is

28 defaults, one for every id the persona manifests name (`catalog/starter/personas/`).
`templates/defaults/defaults.json` lists each one: its id, the gap it fills, its files and where each file goes in a new workspace.

- **Skills (12):** `done-gate`, `side-effects-safety`, `one-method-check`, `design-tokens`, `writing-harness`, `style-guide`, `coauthoring`, `claim-ledger`, `research-harness`, `spec-completeness`, `reproducibility-check`, `founder-harness`. The checks and methods are skills too, so an agent finds them by their triggers, like any other skill.
- **Filing (8):** `para`, `learning-routing`, `decision-log`, `prd-template`, `adr-folder`, `analysis-log`, `investor-update`, `fundraising-tracker`. These are folders with a short README, logs kept as plain tables, and note templates in `00-bootstrap/templates/`.
- **The contract (2):** `starter-contract` is a new `AGENTS.md` for people who don't write code: who I am, my tone, what each folder holds, and never send, pay or delete without asking. `contract-section` is the part that says how the workspace runs (sessions, skills, checks, the change ledger). It sits inside the starter contract.
- **Create's own (6):** `session-start`, `session-end`, `close-out`, `plan-ahead`, `self-improve` and `change-ledger` are files Create already writes from `templates/create/`. The default only stamps them, so there is no second copy. Create writes the five pattern skills into every workspace, so it always stamps them, with or without a persona (L6.8).

`adr-folder` and `analysis-log` have no row in 18a §4. The persona rows in §3 name them (the solo developer's ADR folder, the data persona's analysis log), so they are written like the rest.

## Written fresh (D252)

Every default was written for this repository, against the gap it fills.
Nothing is copied, adapted or paraphrased from Sean's library of skills, tools, harnesses or knowledge.
The folder layout and naming follow Create's, which D252 allows.
A test refuses any template that mentions an owner's name, handle or numbered project, or the app's name (the stamp adds that).
`scripts/template-check.py` checks the folder for personal or employer content in CI, as it does `templates/create/`.

## The licence

The defaults are **CC0-1.0**, a public-domain dedication (`templates/defaults/LICENSE`).
The repository's own licence isn't decided yet, so it couldn't be borrowed.
CC0 is on 18a §1.1's list, and it means a person's workspace carries no conditions from these files.
This choice is Sean's to confirm.

## How Create places them

There is one generator: `sy_plan::create::build`.
A spec's `defaults` field lists the ids to place, such as a persona's base and own defaults.
An unknown id is refused.

- The starter contract replaces Create's `AGENTS.md`. Its folder table gains a row for each folder the chosen defaults add, and its "Before you say it's done" part lists the chosen checks and names the method.
- Skills go in `03-skills/<id>/SKILL.md` and join the registry, the skills index and the paste pack, so the router loads them by their triggers. A person's skill can't take a default skill's name.
- Every other file goes where `defaults.json` places it, in the layered layout's own folders. PARA's four folders land where that layout keeps the same kind of thing: projects in `07-projects/`, areas in `06-context/areas/`, resources in `08-knowledge/resources/` and the archive in `_archive/`. These are the types the `para` dialect gives them.

Without any defaults, Create writes exactly what it wrote before.

## The stamp

Every placed file is listed in `workspace.json`'s seed record with its origin ([seed-provenance.md](seed-provenance.md)).
Every placed file but a template also says where it came from, in two ways.

- **In the frontmatter:** `origin: starter-default`, `default: <id>` and `license: CC0-1.0`. A skill keeps `license` at the top (the Agent Skills spec has that field) and puts the other two under `metadata`, where custom fields belong.
- **On the page:** a line under the title says it's a default, set up with the workspace, and the person's to change or replace.

Templates aren't stamped (L6.8): a note made from one would copy the stamp, and it would be wrong for the note.

The plan records each file's template as its source (`template`, `templates/defaults/<file>`), so the preview (SY-87) can show it.
The change ledger is a data file with no frontmatter; its plan source still records it.

## Checked

`cargo test -p sy-plan --lib defaults` builds a workspace for each of the nine personas (base plus its own defaults), and one with every default at once.
Each one passes every `sy check`, with no issue at any severity except the person's own unwritten skill outlines.
Every file is typed, every default file is there and stamped, and each default skill is loaded by its first trigger.
The tests also check that `defaults.json`, the template files and the persona manifests agree.

## For later items

- **L6.8, `seed.provenance`:** built; see [seed-provenance.md](seed-provenance.md). `templates/defaults/defaults.json` now has a schema, `starter-defaults.schema.json`, checked by `scripts/check-schemas.py`.
- **L6.6 and L6.7, the persona pick, preview and write:** put the bundle's default ids in the spec's `defaults`. `sy_source::catalog::bundle` lists them. Built in L6.6 as `sy_plan::start::apply` ([starter-pick.md](starter-pick.md)); `sy create --persona` now exists.

## Open questions

- **The licence** (above) is a choice made for Sean to confirm.
- **Templates copied their stamp** (settled in L6.8): Create no longer stamps templates; the seed record says where they came from, and `seed.provenance` warns about a stamp on a file Create didn't place.
- **Create's other pattern skills** (settled in L6.8): `close-out`, `plan-ahead` and `self-improve` were compared line by line with the owner's library and share no lines. They are treated as written fresh and stamped as Synapse defaults (CC0-1.0).
- **A real PARA layout.** PARA's folders are mapped into the layered layout. A workspace laid out as PARA from the root is a layout choice for a later item.
