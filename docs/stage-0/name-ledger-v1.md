# Name ledger v1: the name as the first fact

**The app's name now has one home, and every other place it appears is listed and checked.** Renaming the app for branding or legal reasons becomes an ordinary fact change with an impact review, as decisions D37 and D43 asked. This is the first fact built to model v1's rules (§7), so it also proves those rules work.

| Part | File | Role |
|---|---|---|
| The home | [`brand/brand.json`](../../brand/brand.json) | The fact `n-v1jhd2e8.name` = "Synapse". It also holds the former name, the name per locale and the neutral `sy` identifiers. |
| The ledger | [`brand/name-ledger.json`](../../brand/name-ledger.json) | Every file where the name appears, counted by class. It also lists places outside the scanned files, and mentions that mean something else. |
| The check | [`scripts/name-ledger.py`](../../scripts/name-ledger.py) | Scans, classifies, compares with the ledger, previews a rename and repairs slots |
| The schemas | [`brand.schema.json`](../../schemas/v1/brand.schema.json), [`name-ledger.schema.json`](../../schemas/v1/name-ledger.schema.json) | Both files are validated by `check-schemas.py` |

## How each appearance is classified

| Class | What it is | What a rename does |
|---|---|---|
| **slot** | `<!-- sy:fact n-v1jhd2e8.name -->Synapse<!-- /sy:fact -->`, for example the README title | Updated automatically |
| **mention** | The name in prose or user-facing text | Proposes an edit, reviewed file by file |
| **route** | A routing word (`triggers`, aliases) | Adds the new word and keeps the old one as an alias |
| **path** | Lowercase forms in paths, repo and folder names (`~/Projects/synapse`, `26-synapse`) | A manual step: rename the folder first, then re-point |
| **pinned** | History: decision-log rows, `## History` sections, sessions, archives, `sy:pinned` regions | Nothing. History keeps the name it had. |
| **identifier** | The name in a code identifier, a JSON key or a non-text JSON field | **Always an error.** Identifiers use the neutral `sy` prefix (D37). |

The former name, Switchyard, is counted in the same classes under `former_`.

**Code is read with care.** In code files the name may appear in comments, docstrings and strings, but not in bare code. A scanner tracks quotes and comments across the whole file, so a string spanning several lines stays a string. It also knows that Rust's `'` marks a character or lifetime, not a string. So `OUT = "~/Projects/synapse"  # Synapse output` counts as one path and one mention, not as an identifier. The first version read one line at a time and wrongly flagged a multi-line Rust string, which the spikes caught.

**Generated pages read the name from the home.** The plan page builder now takes its title and heading from `brand/brand.json`, so a rename changes the next build with no code edit.

## What the check enforces

`python3 scripts/name-ledger.py --vault <workspace>` fails (exit 1) on:

1. **Any file that mentions the name but isn't in the ledger.** That is how new appearances get noticed.
2. **Any identifier carrying the name.**
3. **Any slot whose text differs from the brand file.** `--apply-slots` repairs them.

It warns about ledger entries with no appearances left. When counts change, it says so as information only, so everyday edits don't break it. `--write` refreshes the list after review.

**Its self-test** (`--self-test`) proves 10 cases. A JSON key, a non-text field and a code variable must be flagged as identifiers. A drifted slot must be caught, while a slot shown inside code is only text. Decision rows and History must count as pinned. Prose, paths, routes and the former name must be told apart.

**End-to-end test, done once by hand:**

- A new file saying "Synapse lives here." failed the check.
- A README slot changed to "Synapsis" failed it too.
- `--apply-slots` restored the slot, and the check passed again.
- The repo was left exactly as before.

## What it found

**First, two slips of my own.**

- The standards register used a JSON key named `synapse_uses`, which is exactly what D37 forbids. It's now `used_for`.
- While this was being built, the check caught the brand file's schema examples copying the name into data fields. That breaks the one-source rule, so they now use a sample name.

Identifiers found today: none.

**Repo and vault, 2026-10-15:**

| Class | Appearances | Files |
|---|---|---|
| slot | 1 | 1 |
| mention | 186 | 35 |
| route | 3 | 3 |
| path | 81 | 36 |
| pinned | 14 | 2 |
| former name (mention, path, pinned) | 12, 2, 9 | — |
| identifier | **0** | — |

The ledger lists 43 files: 38 in the repo, including the brand file itself, and 5 in the vault.

**The vault files:**

- the project's README and baton
- the project registry
- the project-context line
- the `.gitignore` allowlist

**Only the Synapse repo and those vault files mention the name.** The vault holds one unrelated "Synapse": Microsoft's Azure Synapse, in a data skill. It's listed under `unrelated` with that reason, so the check skips it, and it would still catch a new file.

**Places outside the scanned files** are listed with what a rename needs:

- the private GitHub repo `snds/synapse` (rename in settings, then update remotes)
- the local repo and sandbox folders
- the vault project folder, which may keep its name because it's a path, not the brand
- the published plan page (rebuild and republish)
- the local page files
- the origin proposal page, which is history

## A rename, previewed

`--rename <name>` prints the impact review without changing anything. For a sample name it says:

1. **Change one value** in `brand/brand.json`, and record the old name under `former_names` with the date and decision.
2. **1 slot updates itself.**
3. **186 mentions in 35 files become proposed edits** for review.
4. **3 routing words gain the new name** and keep the old one as an alias.
5. **81 path appearances wait for the manual folder and repo renames.**
6. **History stays as it was.**
7. **No identifier changes,** because none carries the name.

## Limits

- **Today it's a script, not the index.** In the app, the index records mentions as files change (model §7.2), and this check becomes `names.ledger` in the check list (model §12).
- **Mentions are found by exact word match,** ignoring case. A name split across lines, or written with odd spacing or punctuation, would be missed.
- **Translation files don't exist yet.** When the interface is built, each locale's text takes the name from `localized` in the brand file.
- **The trademark check is still "not done".** It's recorded in the brand file, and it gates any public use (D2).
