# Spike: editor round trip

**Question:** Can CodeMirror 6 open and save T1 files without changing a byte?

**Answer: yes, provided Synapse follows five rules.** With the rules, all **1,983** T1 text files and all **14** decodable edge-case files come back byte-identical. That holds after an edit plus its undo. A real one-character edit changes only that character. Without the rules, every file with Windows or old-Mac line endings is silently rewritten.

**Run:** 2026-10-15, Node 25.9, `@codemirror/state` 6.7.6, on the Work MBP. Code: [`roundtrip.mjs`](roundtrip.mjs). Edge cases: [`fixtures/`](fixtures/).

```bash
cd /Users/sean.sands/Projects/synapse/spikes/editor-roundtrip && npm install && node roundtrip.mjs <folder>
```

## What was tested

Each file is decoded strictly: invalid UTF-8 is reported, never repaired, and a byte-order mark is kept. It then goes through four paths:

| Path | What happens |
|---|---|
| A. Defaults | `EditorState.create({doc})`, read back with `doc.toString()` |
| B. Own line ending | `EditorState.lineSeparator` set to the file's own ending, read back with `state.sliceDoc()` |
| C. Edit and undo | B, then insert a character mid-file and delete it |
| D. Real edit | B, then insert one character. Everything else must be unchanged, compared in document positions. |

**T1 has no hard cases.** It is all UTF-8 with LF endings, no byte-order marks and no mixed endings. So 15 edge-case files were added:

- CRLF
- CR-only (old Mac)
- mixed endings
- byte-order mark, alone and with CRLF
- decomposed accents (NFD)
- emoji with joiners and flags
- right-to-left text
- no final newline
- tabs and trailing spaces
- a NUL byte
- a 100 KB line
- Unicode line and paragraph separators
- invalid UTF-8

## Results

| Set | Files | A changed | B changed | C changed | D wrong |
|---|---|---|---|---|---|
| T1 snapshot | 1,983 | 0 | 0 | 0 | 0 |
| Edge cases | 14 (+1 refused) | **4** (CRLF ×2, CR, mixed) | 0 | 0 | 0 |

The invalid-UTF-8 file was refused, as intended. The whole T1 set takes about 0.7 seconds.

## The five rules

1. **Set the file's own line ending.** Detect it when opening, and set `EditorState.lineSeparator` to it. Mixed files use the most common ending, with CRLF winning a tie.
2. **Save with `state.sliceDoc()`, never `state.doc.toString()`.** `toString()` always joins lines with `\n`. This spike fell into that trap on its first run: it "proved" CRLF files can't round-trip until the read-back was fixed.
3. **Never decode lossily.** A file that isn't valid UTF-8 opens read-only with a notice. Synapse never writes it.
4. **Never normalize silently.** No line-ending, Unicode (NFC/NFD) or BOM changes. A file with mixed endings shows a quiet notice, and normalizing is an explicit action the person chooses.
5. **Skip unchanged saves.** Compare bytes before writing, and don't write when nothing changed. This avoids needless watcher events and clashes with Obsidian.

**Why mixed endings survive:** with the separator set to `\r\n`, a lone `\n` stays inside its line as a character instead of being converted. The bytes are kept, though such a line looks odd in the editor. That's why the notice exists.

## Not covered here

- **The editor view.** Typing, IME composition and paste go through `EditorView`, which needs a DOM. Paste normalizes pasted line breaks to the document's ending, which is the desired behavior. That is checked in the app shell, not here.
- **The Tauri bridge.** Text crosses from Rust to the web view as JSON, and UTF-8, NUL and every Unicode character survive JSON. The first app build adds a byte-compare test across the bridge.
- **The byte-order mark on screen.** It is kept in the document as character 0. The editor should hide it from view without removing it.
