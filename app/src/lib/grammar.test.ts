// The app's words agree in number (Sean's notes, 2026-11-07, f-grammar: "Copy a link to this
// issues"). A count goes through `counted`, never a bare "{n} files", and nothing says "this" before
// a plural. Run with `npm test`.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

// Every screen's file, wherever it lives: the views in components/, and each place's own in places/.
const root = new URL("../", import.meta.url).pathname;
const files = (dir: string): string[] =>
  readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? files(p) : p.endsWith(".tsx") ? [p] : [];
  });

// A number, then a plural noun: "{x.length} files", "${n} issues".
const BARE_PLURAL = /[{$]\{?[\w.()?!]+(?:\.length|[Cc]ount|\.files|\.issues)\}\s+(files|issues|fixes|items|skills|links|runs|steps|projects)\b/;
// "this" or "these" next to a noun of the wrong number, in fixed text.
const THIS_PLURAL = /\bthis (files|issues|fixes|items|skills|links|runs|steps|projects)\b/i;

test("counts in the app's words agree in number", () => {
  const found: string[] = [];
  const scanned = files(root);
  // Screens move between folders; a move must never leave this rule reading nothing.
  assert.ok(scanned.some((f) => f.slice(root.length).startsWith("places/")), "the scan found no screen under places/");
  assert.ok(scanned.some((f) => f.slice(root.length).startsWith("components/")), "the scan found no screen under components/");
  for (const f of scanned) {
    readFileSync(f, "utf8").split("\n").forEach((line, i) => {
      // A line that already chooses by count ("n === 1 ? … : …") agrees by construction.
      if (/===\s*1\s*\?/.test(line)) return;
      if (BARE_PLURAL.test(line) || THIS_PLURAL.test(line)) found.push(`${f.slice(root.length)}:${i + 1}: ${line.trim()}`);
    });
  }
  assert.deepEqual(found, [], "use counted(n, \"file\") so 1 reads \"1 file\"");
});
