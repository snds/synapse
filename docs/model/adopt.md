# The adopt gate

Adopting brings an item from a connected source into your workspace.
It always goes through the adopt gate, and the gate ends in one proposal you review.
Nothing is written until you apply that proposal, and undo puts every byte back.
This is Stage L item L2.4 ([plan 18 §4.3](../plan/18-workspace-layers.md#43-what-the-user-can-do), §4.5; D236, D246; security review LS3, LS4; exit tests X6, X7). Screen SY-26.

The engine is `sy_source::adopt`. The service's methods are `adopt_preview` and `adopt_propose`. On the command line it is `sy sources adopt`.

## Two steps

1. **Preview.** The gate fetches the item into a scratch folder in the cache, never into the workspace. It shows:
   - every file it would write, as new, changed, unchanged or removed, with its text;
   - hidden text (below), which stops the gate;
   - HTML comments, word for word;
   - the skill scan: network calls, shell calls and things that look like secrets, file by file;
   - each hook, MCP server and script it brings, with what it runs;
   - its licence, with a warning for AGPL, BSL, an unknown licence or none;
   - where it lands, and what your routing map makes of it there;
   - the commit and content hash it would be pinned to.
2. **Propose.** The gate is built again from the source as it is now. A proposal is made only when all three hold:
   - the hash is the one the preview showed, so the bytes you approved are the bytes written;
   - nothing stopped the gate;
   - every hook, MCP server and script has your approval.

## Hidden text (LS4, X7)

These stop the gate. The preview names each one by file, line and column, with the line written out (`⟨U+200B⟩`).

- Zero-width and other invisible characters: zero-width space, joiners, word joiner, soft hyphen, fillers.
- Characters that change the direction text shows in (bidi controls).
- Unicode tag characters, which can spell out a whole hidden sentence.
- Control characters other than tab and line endings, and private-use characters.
- Full-width or styled letters.

These stop it wherever they are, except where a language is typed that way (2026-12-29, after a Chinese colon stopped a repository):

- Full-width signs (`：`, `，`, `（）`), except one that carries on a link (`https：//`, `good.com／evil`) or stands in for the dot or `@` in an address (`paypal．com`).
- Full-width letters in a line that has Chinese, Japanese or Korean, except beside plain Latin letters, or in a link, or alone in a name or code.
- One styled letter on its own (`𝕏`, `𝑥`). Several in a row spell a word, so they stop it.
- Joiners between Persian, Arabic, Hebrew or Indic letters; a zero-width space between Thai, Lao, Khmer or Burmese letters; one direction mark in a right-to-left line; the variant sign after a Chinese character.

Letters from another script that look Latin stop the gate only where they can deceive:

- **Inside a Latin word.** A Cyrillic letter, or a Greek letter that looks Latin (`ο`, `ρ`, `ν`, `ι`, `υ` and the capitals `Α Β Ε Η Ι Κ Μ Ν Ο Ρ Τ Χ`…), in a word that also has Latin letters: `p`+Cyrillic `а`+`ypal`.
- **In a name, link or code,** also a word made only of look-alikes (all-Cyrillic `раураl` reads as "paypal"). Names, links and code are: frontmatter `name`, triggers, aliases, commands and the other skill-name keys; the file's own name (reported as line 0); URLs and domains; slash commands; code spans and fenced code; and whole files that aren't prose (scripts, JSON, YAML).

Greek used as maths passes: `Δe`, `2π`, `cosθ`, `Hα`, `σ` and `λ`, in prose or in code.
Greek letters that don't look Latin (`Δ π σ θ λ α κ τ φ`…) never stop the gate.
A whole sentence in another language passes too, Russian or Greek, because its words aren't Latin words.

So does quoted text in a data file (JSON, YAML, TOML) that is plainly in that language: `"ru": "Сатира о коте"`.

Allowed: a byte-order mark at the very start of a file, emoji variation selectors, and a zero-width joiner between two emoji.

The first rule flagged every Greek letter beside a Latin one. The read-only dry run on the owner's workspace (L6.9) found that stopped about 24 of his own items, all Greek maths (`Δe` in colour checks, `cosθ`, `2π`). On a copy of his `03-skills`, `01-frameworks` and `02-shared-references`, the first rule stopped 22 items (60 letters); the rule above stops none.

When a whole repository is added, a part with hidden text is left out and the rest can be added. The person may add that part anyway, by a yes of its own (`<part>/anyway` in `consent`), except when the text was made to hide something: tag characters, characters that turn text around, or eight or more invisible characters on one line. The same goes for a package with a known security problem, except one reported as malware (an OSV id that starts with `MAL-`). An update never brings in a new version with hidden text or a known problem; the version already added stays.

HTML comments don't stop the gate. A rendered preview hides them, so the gate lists each one and the proposal's diff carries them.

## Tools need approval, one by one (LS3)

- **Hooks:** each `hooks.json`, a settings file with `hooks`, or a plugin manifest's `hooks`. Each hook's event and command is shown.
- **MCP servers:** each server in `.mcp.json`, `mcp.json`, a settings file or a plugin manifest.
- **Scripts:** files with a script's extension, or that start with `#!`.

Each is refused until you tick it. A file that should hold tools but doesn't read is still listed, so it can't slip through.

## Where it lands

A copy goes where your routing map says, unless you name a place.

| Kind | Tried in order |
|---|---|
| Skill | `03-skills/`, `skills/`, `.claude/skills/`, `.agents/skills/` |
| Agent | `.claude/agents/` |
| Command | `.claude/commands/` |
| Rule | `.cursor/rules/` for `.mdc`, else `rules/`, `.claude/rules/` |
| Plugin | `plugins/` |

The first folder that exists and that the routing map types as that kind wins.
A hook or MCP server on its own comes inside a plugin: adopt the plugin, or link it.
A place that is already taken stops the gate.

**Link instead of copy (D246).** A link copies nothing. It adds the pin and switches the item on in its source. While the source is muted, a linked item reaches no agent.

## The pin is the provenance stamp

The proposal adds the item's entry to `sources.lock`: source and key, kind, commit (or version), content hash, licence, date and place.
The copy's own bytes stay exactly the source's, so its hash equals the pin.
That is what lets the listener (L2.3) and the drift audit (L2.5) compare them.
A local folder that isn't a git repository has no commit, so it is pinned by its hash alone: `version` is `hash:` and the hash ([drift.md](drift.md#folders-pinned-by-their-hash)).
Any other source with nothing to pin by stops the gate.

## Licence notices

When the licence sits beside a `NOTICE` file that the item doesn't hold (impeccable's Apache-2.0 `NOTICE`, say), the notice travels with the copy.
It is written to `.sy/notices/<source>/<item>/NOTICE`, outside the copy, so the copy still matches its pin.

## Updates go through the same gate

An item adopted already gets an update gate.
Its place and mode stay as adopted.
Only hooks and MCP servers that are new or changed need approval.

The listener (L2.3) checks every update first.
An update with hidden text, or one that adds or changes a hook or an MCP server, is not proposed.
Its inbox entry says why (`gate`), and the person opens the gate for it.
See [listener.md](listener.md).

## What the proposal is saved with

Like every write (L1.5), it carries its review context and an evaluator record with origin `adopt`, whose test is `none`.
It also carries a fence: Synapse's own (no project work, no protected agent config), with two exceptions the gate grants.
A script inside the adopted item passes, and so does an agent config you approved at the gate.
Those agent configs change only through this gate or `sy setup` (L1.4).

## Exact revert (X6)

Applying the proposal writes the copy, any notice and the lock in one all-or-nothing write.
Undo puts every file back byte for byte, and removes the files and folders the adopt created.
Through the change ledger, undo also appends a closing verdict; it never edits the ledger.
Reverting one adoption after others, and the "where did this come from" answer, are in [provenance.md](provenance.md) (L2.6).
Tests: `sy-source` `tests/adopt.rs` (`x6_*`, `x7_*`, `ls3_*`, `ls4_*`).

## Not settled here

- The gate shows a hook's command, not its cost in tokens per session (SY-26 draws one). Measuring that needs a run of the hook.
- Folders and `LockEntry.change` are settled by L2.6: undo removes the folders an adopt made, and applying stamps the entry with its ledger row ([provenance.md](provenance.md)).
