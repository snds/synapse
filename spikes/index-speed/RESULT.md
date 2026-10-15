# Spike: index speed

**Question:** Can the index read all of T1 in under 3 seconds?

**Answer: yes, with room to spare.** All of T1 is indexed in **0.37 seconds** with an in-memory database, and **0.60 seconds** with a database file on disk. That's 8 times faster than the target in memory, and 5 times faster with the file.

**Run:** 2026-10-15 on the Work MBP: Apple M3 Max, 14 cores, 36 GB, macOS 27.0.1, Rust 1.99, release build. Input: the T1 snapshot (workspace commit `4e2b6cf`).

## What it does

It does the same work the real index will do:

1. **Walk** the tree, respecting `.gitignore`, with the `ignore` crate.
2. **Read and parse in parallel** with `rayon`:
   - frontmatter with `serde-saphyr`, the library chosen in D74
   - links and wikilinks with `pulldown-cmark` (wikilinks on)
   - titles from frontmatter, or the first H1
3. **Load SQLite** (`rusqlite`, bundled) in one transaction:
   - a `nodes` table
   - a `links` table
   - an FTS5 full-text table (`unicode61`, diacritics removed)
4. **Run one full-text query.**

Code: [`src/main.rs`](src/main.rs). Run it with:

```bash
cd /Users/sean.sands/Projects/synapse/spikes && cargo run --release -p index-speed -- <workspace-root> [db-path]
```

## Results

| Measure | Value |
|---|---|
| Files walked | 2,161 |
| Files indexed (text) | 1,983 |
| Markdown | 1,303, of which 1,017 have frontmatter |
| Links found | 5,392 |
| Bytes read | 18.6 MB |
| Database on disk | 28.6 MB |

| Phase (ms) | Run 1 | Run 2 | Run 3 | File database |
|---|---|---|---|---|
| Walk | 130 | 122 | 114 | 118 |
| Read and parse (parallel) | 70 | 70 | 68 | 68 |
| SQLite insert | 184 | 181 | 184 | 410 |
| **Total** | **385** | **375** | **367** | **597** |

**SQLite inserts are the largest cost,** mostly building the full-text index. Parsing is cheap. The walk is second, so a file-watcher-driven index that updates only changed files will be far faster still.

**Caveat:** these runs had a warm file cache, because macOS can't be made to drop it without admin rights. A cold first launch will be slower. With 18.6 MB to read from an SSD, it should still sit well under 3 seconds. The Windows PC spike will give a second data point.

## What it found

`serde-saphyr` rejected the frontmatter of **5 files**. A second reader (PyYAML) rejects the same 5, so these are real YAML errors, not a strict parser:

| File kind | Problem |
|---|---|
| A skill template | Templater placeholders (`<% … %>`) inside a quoted value. Expected: templates become valid only when filled. The index should type it `template` and not parse it as data. |
| A project note title | An unquoted colon inside the value (`title: Curriculum — Subatomic: …`) |
| Two memory notes | A value starting with `@`, and a quoted string followed by more text |
| A memory note | An unquoted colon in a long description |

The first deep scan's pre-pass read frontmatter leniently and missed these. They are fix-backs (mechanical: quote the values). The real index reports them under `structure.schema`.

## Notes for the build

- **The reader to use is `serde-saphyr` into a generic value.** It works for indexing. Typed structs come later, per node type.
- **For languages written without spaces,** the plan names a second tokenizer. FTS5's `trigram` tokenizer is the likely choice. Not tested here.
- **Next speed step:** keep the database between launches, and re-read only files whose modified time or hash changed.
