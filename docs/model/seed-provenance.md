# Seed provenance

A new workspace must hold nothing taken from anyone's own library (D252).
The `seed.provenance` check proves it, file by file.
This is Stage L item L6.8 ([plan 18a §5](../plan/18a-starter-personas.md), security review LS20, exit test X18).
The check is in `sy-check` (`provenance.rs`); the record it reads is `sy_model::seed`.

## The seed record

Create writes a record of what it placed, once, in `workspace.json` under `seed`.
Each entry is a file's path and its origin.

- **`starter-default`:** one of Synapse's defaults, written fresh (`templates/defaults/`, [starter-defaults.md](starter-defaults.md)). The entry names the default's id.
- **`catalog`:** a copy of a public catalog item ([starter-catalog.md](starter-catalog.md)). The workspace's `sources.lock` pins it: source, commit, hash and licence.

These are the only two origins 18a §5 allows.

```json
"seed": {
  "by": "create",
  "date": "2026-11-16",
  "files": [
    { "path": "03-skills/done-gate/SKILL.md", "origin": "starter-default", "default": "done-gate" },
    { "path": "03-skills/pdf/SKILL.md", "origin": "catalog" }
  ]
}
```

The record lists only what came from a default or the catalog.
The filing rules aren't in it: they keep a record of their own, `.sy/rules/filing/installed.json` ([filing-rules.md](filing-rules.md)).
Create's own scaffolding (the front page, preferences, batons) isn't in it.
Neither are the person's own skill outlines and notes, written from their own answers.
Nothing adds to the record later, so a file the person writes after Create is theirs and never checked.

## What the check does

It runs only on a workspace with a seed record.
A workspace Create didn't make, such as Sean's own, is never checked.

| It fails when | Severity |
|---|---|
| A skill, tool, plugin, framework or knowledge file in the record has an origin other than the two allowed | error |
| A default's file has lost its stamp, names another default, or isn't CC0-1.0 | error |
| A catalog copy has no entry in `sources.lock`, no commit, or a licence that doesn't allow use | error |
| Any item in `sources.lock` carries a licence that doesn't allow use | error |
| `workspace.json`'s seed record or `sources.lock` doesn't read | error |
| A file carries a default's stamp, but Create didn't place it there (it was copied) | warning |

"A licence that allows use" is the catalog's own policy (`sy_model::licence`): a bundle licence (MIT, Apache-2.0, BSD, ISC, CC0) or an add-on licence (share-alike and copyleft).
Non-commercial, no-derivatives, source-available, unknown and missing licences never do.

## The stamp in the file

A default's markdown file says where it came from in its frontmatter: `origin: starter-default`, `default: <id>` and `license: CC0-1.0`.
A skill keeps `license` at the top and the other two under `metadata`.
A line under the title tells the person it's a default and theirs to change.

A catalog copy carries no stamp of its own.
Its pin in `sources.lock` is its stamp, so the copy keeps the source's text.

## Templates

Templates are exempt from the check (18a §5), and since L6.8 Create doesn't stamp them.
A note made from a stamped template would copy the stamp, and the stamp would be wrong for the note.
The seed record still says where each template came from.

The harness draft writer (`sy-harness`) learns a workspace's frontmatter from its files.
It skips `origin`, `default` and `license`, so a new draft never copies another file's stamp.

## Create's pattern skills

Every workspace gets five pattern skills: `session-start`, `session-end`, `close-out`, `plan-ahead` and `self-improve`.
They were written fresh for this repository.
A line-by-line comparison with the owner's library found no shared lines.
So Create stamps all five as Synapse defaults (CC0-1.0), with or without a persona, and each has an entry in `defaults.json` and in the base persona.

## Catalog copies in Create

A spec's `adopted` lists the catalog items to copy in or link, each with its `sources.lock` entry.
`Provenance::lock_entry` (`sy_source::catalog::bundle`) makes the entry.
Create places each copy's files, writes `sources.lock`, and records the files with origin `catalog`.
A copy's top-level `SKILL.md` joins the skills registry like any other skill.
Create refuses an item whose licence doesn't allow use, a copy without a commit, and a link with files.

## X18

`cargo test -p sy-plan --test x18` builds every persona's workspace offline.
Each one has Create's base, the persona's defaults and its bundle's items.
The items' files come from fixtures that stand in for each pinned source.
Each workspace is written, indexed and run through every check.
It must pass with no issue at any severity.
Every skill, tool, plugin, framework and knowledge file must be in the seed record with an allowed origin.
Every pin must allow use.
A second test tampers with one workspace (a stamp removed, a pin's licence changed) and the check must fail both.

## For later items

- **L6.6 and L6.7 (the persona pick, preview and write):** fill the spec's `adopted` from the bundle. Where each kind of item goes is the write's decision; the X18 fixtures put skills and plugins in `03-skills/<name>/`, template folders in `00-bootstrap/templates/<name>/`, and link connectors.
- **The pin's hash:** Create adds a permanent ID to every markdown file it writes, a copy too. The pinned hash is of the source's file, so a hash check of a copy (L2's listener) must allow for that ID line.
- **Real upstream skills** often have no `triggers`. The fixtures do, so X18 doesn't show what the checks say about a real one.
