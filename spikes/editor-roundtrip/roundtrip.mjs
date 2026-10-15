// Stage 0 spike: does CodeMirror 6 open and save workspace files without changing a byte?
//
// For every text file under <root>, compares the original bytes with what comes back after:
//   A. default:   EditorState.create({doc}) -> doc.toString()
//   B. preserved: the same, with the file's own line separator set (EditorState.lineSeparator),
//      read back with state.sliceDoc(), which joins lines with that separator. doc.toString()
//      always joins with "\n", which is the trap this spike exists to catch.
//   C. edit-undo: B, then insert a character in the middle and delete it again
//   D. real edit: B, then insert one character; only that character may differ
// Text is decoded strictly (invalid UTF-8 is reported, never "fixed") with the BOM kept.
//
// Usage: node roundtrip.mjs <root> [--out results.json]

import { EditorState } from "@codemirror/state";
import fs from "node:fs";
import path from "node:path";

const TEXT_EXT = new Set([".md", ".json", ".jsonl", ".yaml", ".yml", ".toml", ".txt", ".py", ".js", ".ts", ".tsx", ".rs", ".sh", ".css", ".html", ".csv", ".mdc"]);
const root = process.argv[2];
const outIdx = process.argv.indexOf("--out");
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

function* walk(dir) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (e.name === ".git" || e.name === "node_modules") continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else if (e.isFile() && TEXT_EXT.has(path.extname(e.name).toLowerCase())) yield p;
  }
}

function endings(text) {
  const crlf = (text.match(/\r\n/g) || []).length;
  const cr = (text.match(/\r(?!\n)/g) || []).length;
  const lf = (text.match(/(?<!\r)\n/g) || []).length;
  const kinds = [crlf && "crlf", cr && "cr", lf && "lf"].filter(Boolean);
  const sep = crlf >= lf && crlf >= cr && crlf > 0 ? "\r\n" : cr > lf ? "\r" : "\n";
  return { crlf, cr, lf, mixed: kinds.length > 1, sep };
}

const same = (a, b) => Buffer.compare(a, b) === 0;
const stats = { files: 0, nonUtf8: 0, bom: 0, crlfFiles: 0, crFiles: 0, mixedFiles: 0, changed: { A: 0, B: 0, C: 0, D: 0 } };
const examples = { A: [], B: [], C: [], D: [] };
const t0 = performance.now();

for (const file of walk(root)) {
  const bytes = fs.readFileSync(file);
  const rel = path.relative(root, file);
  let text;
  try { text = decoder.decode(bytes); } catch { stats.nonUtf8++; continue; }
  stats.files++;
  if (text.charCodeAt(0) === 0xfeff) stats.bom++;
  const e = endings(text);
  if (e.crlf) stats.crlfFiles++;
  if (e.cr) stats.crFiles++;
  if (e.mixed) stats.mixedFiles++;

  const note = (mode, why) => { stats.changed[mode]++; if (examples[mode].length < 6) examples[mode].push(`${rel}: ${why}`); };

  // A. defaults
  const a = EditorState.create({ doc: text });
  if (!same(Buffer.from(a.doc.toString(), "utf8"), bytes)) note("A", e.mixed ? "mixed line endings" : e.crlf ? "CRLF" : e.cr ? "CR" : "other");

  // B. the file's own separator
  const ext = [EditorState.lineSeparator.of(e.sep)];
  const b = EditorState.create({ doc: text, extensions: ext });
  if (!same(Buffer.from(b.sliceDoc(), "utf8"), bytes)) note("B", e.mixed ? "mixed line endings" : "other");

  // C. insert then delete in the middle
  const mid = Math.floor(b.doc.length / 2);
  const c = b.update({ changes: { from: mid, insert: "x" } }).state;
  const c2 = c.update({ changes: { from: mid, to: mid + 1 } }).state;
  if (!same(Buffer.from(c2.sliceDoc(), "utf8"), bytes)) note("C", e.mixed ? "mixed line endings" : "other");

  // D. a real one-character edit: everything else must be unchanged. Compared in document
  // positions (a line break counts as one position, whatever its bytes).
  const d = b.update({ changes: { from: mid, insert: "x" } }).state;
  const ok = d.sliceDoc(0, mid) === b.sliceDoc(0, mid) && d.sliceDoc(mid + 1) === b.sliceDoc(mid) && d.sliceDoc(mid, mid + 1) === "x";
  if (!ok) note("D", "edit spilled outside the change");
}

const result = { root, ms: Math.round(performance.now() - t0), codemirrorState: "6.7.6", ...stats, examples };
console.log(JSON.stringify({ ...result, examples: undefined }));
if (outIdx > 0) fs.writeFileSync(process.argv[outIdx + 1], JSON.stringify(result, null, 1));
// Path A (CodeMirror's defaults) changes CRLF files by design; it documents the trap. B, C and D are
// the byte-safety rules, so any change there fails the run.
const failed = stats.changed.B + stats.changed.C + stats.changed.D;
if (failed) {
  console.error(`${failed} file(s) changed under the byte-safety rules`);
  process.exit(1);
}
