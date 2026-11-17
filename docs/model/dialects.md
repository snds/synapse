# The dialect layer

People keep their workspaces in different shapes.
A **dialect** is one shape, written down so the engine can read it.
It says two things: how to recognise the shape, and what type each file has in it.
Sean's numbered layout is one dialect among several, not an assumption ([plan 18 §5.1](../plan/18-workspace-layers.md#51-the-live-parser), D244).

This is Stage L item L0.3. The schema is [`dialect.schema.json`](../../schemas/v1/dialect.schema.json) (model v1 §17).

## The four built-in dialects

Each one is a JSON file in [`dialects/`](dialects/).

| Dialect | Recognised by | What its files become |
|---|---|---|
| [`layered`](dialects/layered.dialect.json) | `03-skills/`, plus `06-context/`, `07-projects/`, `08-knowledge/` or `.wsx/` | Sean's layout map, plus the few files `wsx` adds |
| [`para`](dialects/para.dialect.json) | `Areas` and `Resources` folders, plus `Projects` or an archive, plain or numbered | Projects, project notes, context, knowledge and archive |
| [`zettelkasten`](dialects/zettelkasten.dialect.json) | A note named by a 12-digit timestamp, or a slip-box folder | Permanent and literature notes (knowledge), fleeting notes, and structure notes (navigation) |
| [`neutral`](dialects/neutral.dialect.json) | Nothing: it is the fallback | Markdown as notes, known files by their usual type, and the rest as data |

## How a dialect is built

A dialect has its own layout rules.
It can also **extend** another dialect, or one of the older layout maps in `dialects/*.layout.json`.
Its own rules are tried first. Then the rules of what it extends are tried.
The first rule that matches a file wins, as in `workspace.json`.

So `layered` is six rules on top of `snds-workspace.layout.json`.
`para` and `zettelkasten` sit on top of `obsidian-vault.layout.json`, so images, settings, templates and code still get their usual types.

The layout maps stay where they are.
The command line, the importer and the Python scripts still read them directly.

## How the engine picks a dialect

1. It lists the files the index would read. It skips ignored files, `.git` and nested repositories.
2. It checks each dialect's signs. Every glob in `all` must match a file, and at least one glob in `any` must.
3. Each dialect whose signs hold gets a score: one point for each sign that held.
4. The highest score wins. A tie goes to the dialect listed first: layered, then PARA, then Zettelkasten.
5. If no dialect fits, the neutral fallback is used. So picking a dialect never fails.

The answer says why. It lists the winning signs, each with the first file that matched, and the other dialects that also fitted.

## What the fallback promises

The neutral dialect never drops a file and never leaves one unknown.
A file that none of its rules match becomes `data` with the subtype `unclassified`.
That one step is code, because a rule can't say "after everything else".

## Sean's workspace changes nothing

The `layered` dialect adds six rules for files that `wsx` writes: `.wsx/`, `wsx.py`, `wsx.cmd`, `COMMANDS.md`, `HOME.md` and `adapters/`.
None of them exist in Sean's workspace.
So his workspace gets exactly the index it got before.

## Rules every layout shares

Two rules came after L3.6 and L3.3 found gaps. Both sit in the layout maps, so the old index and the dialect layer read them the same way.

- **Summaries files.** Every built-in layout map and dialect types `**/_summaries.json` as `data`, subtype `summaries`, before any other rule ([summaries.md](summaries.md)). They are generated data, never unknown, and `sy check` raises nothing about them.
- **wsx's project file.** `07-projects/*/PROJECT.md` is a project in `snds-workspace.layout.json`, so in the `wsx` layout and the `layered` dialect too; `projects/*/PROJECT.md` is one in `wsx-flat`. `wsx project new` writes that file, so a wsx workspace's projects are projects to the engine: the project checks see them, and the steward's fence covers them (LS7).

In Sean's workspace this retypes one file: `07-projects/18-bootstrap-generator/PROJECT.md`, from `note` to `project`. That folder was already a project (its README and baton), so the fence and the project checks are unchanged.
A test proves this on Sean's committed sample paths, on a copy of his shape, and on all ten T2 workspaces, row for row.

A plain layout map still works as a dialect too.
Its cache key is unchanged, so an existing index is not rebuilt.

## Adding a dialect

A workspace can add its own dialect from JSON.
The engine checks it against the schema first.
It goes after the built-in dialects and before the fallback, so it wins only with a better score.

## Where the code lives

- `sy-model` (`dialect.rs`) reads a dialect file, checks its signs against a file list, and builds its full layout map.
- `sy-index` (`dialect.rs`) holds the `Dialect` trait, the built-in set and detection. The index reads every file through a dialect.
- The parity tests are in `crates/sy-plan/tests/dialect_parity.rs`.

## Parity (exit test X1, item L0.4)

The dialect layer must lose nothing against the index it replaced.
The parity test compares the two row for row: files, edges, coverage, the content hash and nested repos.

- **The ten T2 workspaces and a copy of Sean's layout** run in CI on every push (`cargo test --workspace`).
- **Sean's real workspace (T1)** can't run in CI, because it isn't in this repo. Run it by hand:
  `SY_T1_ROOT=<path to the workspace> cargo test -p sy-plan --test dialect_parity -- --ignored`.

Result on 2026-11-16: all ten T2 workspaces and Sean's workspace (`snds/workspace` at `450480cb`) match exactly. X1 passes.
