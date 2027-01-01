// Each check in plain words, and the request that hands one over. Run with `npm test`.
import assert from "node:assert/strict";
import fs from "node:fs";
import { test } from "node:test";
import { LINK_MAX } from "./ask.ts";
import { plainLine, plainMore, plainTitle, WORDED } from "./check-words.ts";
import { requestText, requestUrl } from "./hand-over.ts";

const a = (n: number, files = n, summary = "") => ({ n, files, summary });

test("the rows the approved drawing shows", () => {
  assert.equal(plainTitle("walls.persona-content", a(1, 56)), "Work details in your personal files");
  assert.equal(plainLine("walls.persona-content", a(1, 56)), "56 files name your employer's servers, files, or plans.");
  assert.match(plainMore("walls.persona-content", a(1, 56))!, /Anyone who can open this repository can read them\.$/);
  assert.equal(plainTitle("links.resolve", a(1)), "A link that goes nowhere");
  assert.equal(plainTitle("skills.description-length", a(3)), "3 skill descriptions are too long");
  assert.equal(plainLine("facts.markers", a(1, 1, "Line 12: a fact marker that doesn't close.")), "Line 12 opens a fact and never closes it.");
  assert.equal(plainTitle("coverage.should-move", a(1)), "A project in the wrong folder");
  assert.equal(plainTitle("no.such", a(1)), undefined);
});

test("every check the engine knows a fix for has plain words, and none cites a decision or a rule", () => {
  const src = fs.readFileSync(new URL("../../../crates/sy-check/src/change.rs", import.meta.url), "utf8");
  const known = [...src.slice(0, src.indexOf("#[cfg(test)]")).matchAll(/"([a-z-]+\.[a-z-]+)"/g)].map((m) => m[1]);
  assert.ok(known.length > 40);
  // frontmatter.portable names the kind of file, in remedy.ts.
  assert.deepEqual(known.filter((c) => c !== "frontmatter.portable" && !WORDED.includes(c)), []);
  for (const c of WORDED) for (const n of [1, 3]) {
    const all = [plainTitle(c, a(n)), plainLine(c, a(n)), plainMore(c, a(n))];
    for (const s of all) assert.ok(s && !/§|\(D\d|`|undefined/.test(s), `${c}: ${s}`);
    assert.ok(all[1]!.endsWith("."), `${c}: ${all[1]}`);
  }
});

const ask = { title: "A project in the wrong folder", why: "It belongs in Projects.", fix: "Move it.", files: ["07-projects/03-example"], more: 0 };

test("a request says what is wrong, where, and to change nothing without approval", () => {
  const text = requestText(ask);
  assert.match(text, /A project in the wrong folder/);
  assert.match(text, /change nothing until I approve/);
  assert.match(text, /- 07-projects\/03-example$/);
  assert.match(requestText({ ...ask, files: ["a.md", "b.md"], more: 54 }), /- b\.md\n- and 54 more$/);
});

test("the Warpcore link always fits what the service opens, with the files that don't fit counted", () => {
  const files = Array.from({ length: 200 }, (_, i) => `08-knowledge/reference/note-${i}.md`);
  const url = requestUrl("https://warpcore.example.com", { ...ask, files }, "Synapse")!;
  assert.ok(url.length <= LINK_MAX);
  assert.match(new URL(url).searchParams.get("q")!, /- and \d+ more/);
  assert.equal(requestUrl("https://warpcore.example.com", { ...ask, why: "x".repeat(3000) }, "Synapse"), null);
});
