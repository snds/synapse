// Exit test S3, editor round trip: the Library's editor opens and saves files with no byte changed.
// This is the editor's half; the service's half is crates/sy-service/tests/service.rs
// (s3_the_edge_cases_round_trip). Run with `npm test`. With S3_ROOT set to a folder, every text
// file under it is checked too, and only counts are printed.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { buildTree, docState, factSlots, linkName, minimalChange, mixedEndings, outline, readBack, resolveLink, resolveMerge } from "./doc.ts";

const FIXTURES = new URL("../../../spikes/editor-roundtrip/fixtures/", import.meta.url);
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

/** What the service's `file` method sends: the text without the BOM, and the ending (sy-write's rules). */
function open(bytes: Uint8Array): { text: string; ending: string; bom: boolean } | null {
  let text: string;
  try {
    text = decoder.decode(bytes);
  } catch {
    return null;
  }
  const bom = text.startsWith("﻿");
  if (bom) text = text.slice(1);
  const crlf = (text.match(/\r\n/g) ?? []).length;
  const lf = (text.match(/\n/g) ?? []).length - crlf;
  const cr = (text.match(/\r/g) ?? []).length - crlf;
  const ending = crlf + lf + cr === 0 ? "\n" : crlf >= lf && crlf >= cr ? "\r\n" : lf >= cr ? "\n" : "\r";
  return { text, ending, bom };
}

/** Opens, round-trips, edits and undoes, as the editor would; returns what went wrong. */
function roundTrip(bytes: Uint8Array): string | null {
  const o = open(bytes);
  if (!o) return null;
  const state = docState(o.text, o.ending);
  const back = (o.bom ? "﻿" : "") + readBack(state);
  if (!Buffer.from(back, "utf8").equals(Buffer.from(bytes))) return "changed on a plain round trip";
  const mid = Math.floor(state.doc.length / 2);
  const edited = state.update({ changes: { from: mid, insert: "x" } }).state;
  const undone = edited.update({ changes: { from: mid, to: mid + 1 } }).state;
  if (readBack(undone) !== o.text) return "changed after an edit and its undo";
  return null;
}

test("S3: every edge case round-trips, and the invalid one is refused", () => {
  let checked = 0;
  let refused = 0;
  for (const name of fs.readdirSync(FIXTURES)) {
    const bytes = fs.readFileSync(new URL(name, FIXTURES));
    if (!open(bytes)) {
      refused++;
      continue;
    }
    assert.equal(roundTrip(bytes), null, name);
    checked++;
  }
  assert.deepEqual([checked, refused], [14, 1]);
});

test("S3 over S3_ROOT, when set", { skip: !process.env.S3_ROOT }, () => {
  const root = process.env.S3_ROOT!;
  const text = new Set([".md", ".json", ".jsonl", ".yaml", ".yml", ".toml", ".txt", ".py", ".js", ".ts", ".tsx", ".rs", ".sh", ".css", ".html", ".csv", ".mdc"]);
  let files = 0, refused = 0, changed = 0;
  const walk = (dir: string) => {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      if (e.name === ".git" || e.name === "node_modules") continue;
      const p = path.join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else if (e.isFile() && text.has(path.extname(e.name).toLowerCase())) {
        const bytes = fs.readFileSync(p);
        if (!open(bytes)) refused++;
        else if (roundTrip(bytes)) changed++;
        files++;
      }
    }
  };
  walk(root);
  console.log(`S3 editor: ${files} files, ${changed} changed, ${refused} read-only (not UTF-8)`);
  assert.equal(changed, 0);
});

test("a form edit lands as the smallest change, in document positions", () => {
  for (const ending of ["\n", "\r\n", "\r"]) {
    const before = ["---", "title: Old", "---", "Body", ""].join(ending);
    const after = before.replace("Old", "New title");
    const state = docState(before, ending);
    const change = minimalChange(before, after, ending);
    assert.equal(readBack(state.update({ changes: change }).state), after, JSON.stringify(ending));
    assert.ok(change.to - change.from <= 3, "only the changed letters");
  }
  // Adding a line to a CRLF file never splits a CRLF.
  const before = "a\r\nb\r\n";
  const after = "a\r\nnew\r\nb\r\n";
  const change = minimalChange(before, after, "\r\n");
  assert.equal(readBack(docState(before, "\r\n").update({ changes: change }).state), after);
});

test("outline: headings outside frontmatter and code", () => {
  const text = "---\ntitle: '# not a heading'\n---\n# One\ntext\n```\n# code\n```\n## Two ##\n#nope\n";
  assert.deepEqual(
    outline(text).map((h) => [h.level, h.text]),
    [[1, "One"], [2, "Two"]],
  );
  const h = outline(text)[1];
  assert.ok(text.slice(h.from).startsWith("## Two"));
});

test("endings, links, the tree and merges", () => {
  assert.equal(mixedEndings("a\r\nb\n"), true);
  assert.equal(mixedEndings("a\r\nb\r\n"), false);
  const entries = ["03-skills/qa/SKILL.md", "notes/a.md", "notes/sub/b.md", "README.md"].map((p) => ({
    path: p, title: null, node_type: null, class: "typed", size: 1,
  }));
  assert.equal(linkName("03-skills/qa/SKILL.md"), "qa");
  assert.equal(resolveLink("qa", entries), "03-skills/qa/SKILL.md");
  assert.equal(resolveLink("b#Heading|alias", entries), "notes/sub/b.md");
  assert.equal(resolveLink("notes/a", entries), "notes/a.md");
  assert.equal(resolveLink("missing", entries), undefined);
  const tree = buildTree(entries);
  assert.deepEqual(tree.folders.map((f) => f.name), ["03-skills", "notes"]);
  assert.deepEqual(tree.files.map((f) => f.path), ["README.md"]);
  const chunks = [
    { kind: "same" as const, text: "a\n" },
    { kind: "conflict" as const, base: "b\n", mine: "mine\n", theirs: "theirs\n" },
    { kind: "same" as const, text: "c\n" },
  ];
  assert.equal(resolveMerge(chunks, ["theirs"]), "a\ntheirs\nc\n");
  assert.equal(resolveMerge(chunks, ["both"]), "a\nmine\ntheirs\nc\n");
});

test("fact slots in the text", () => {
  const text = "The app is <!-- sy:fact n-22222222.name -->Quokka<!-- /sy:fact -->, due <!-- sy:fact n-1.due fmt=long -->1 May<!-- /sy:fact -->.";
  assert.deepEqual(
    factSlots(text).map((s) => [s.fact, s.value]),
    [["n-22222222.name", "Quokka"], ["n-1.due", "1 May"]],
  );
  assert.ok(text.slice(factSlots(text)[0].from).startsWith("<!-- sy:fact n-22222222.name"));
});
