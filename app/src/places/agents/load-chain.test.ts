import assert from "node:assert/strict";
import { test } from "node:test";
import type { LoadChain } from "../../generated/LoadChain.ts";
import type { LoadedFile } from "../../generated/LoadedFile.ts";
import { folderChoices, headline, rowsOf, tokensOf } from "./load-chain.ts";

const file = (over: Partial<LoadedFile>): LoadedFile => ({
  level: "folder", folder: ".", path: "AGENTS.md", bytes: 4000, limit_bytes: null, loaded_bytes: 4000,
  cut: false, limit_shared: false, replaced_by: null, counted: false, imports: [], ...over,
});

const chain = (files: LoadedFile[], cut = 0): LoadChain => ({
  surface: "codex", label: "Codex", folder: ".", files, cut,
  loaded_bytes: files.reduce((n, f) => n + f.loaded_bytes, 0),
});

test("tokens round up, as the harness estimates them", () => {
  assert.equal(tokensOf(0), 0);
  assert.equal(tokensOf(1), 1);
  assert.equal(tokensOf(4000), 1000);
});

test("a file with a limit shows a budget bar; one without shows its share", () => {
  const rows = rowsOf(chain([
    file({ level: "user", folder: "", path: "~/.codex/AGENTS.md", bytes: 8192, loaded_bytes: 8192, limit_bytes: 32768 }),
    file({ bytes: 8192, loaded_bytes: 8192 }),
  ]));
  assert.deepEqual(rows[0].bar, { value: 8192, max: 32768, tone: "budget", label: "8.0 KB of its 32 KB limit" });
  assert.equal(rows[0].meta, "The app's own // 2,048 tokens");
  assert.deepEqual(rows[1].bar, { value: 8192, max: 16384, tone: "neutral", label: "50% of what it loads" });
  assert.equal(rows[1].meta, "Workspace root // 2,048 tokens");
});

test("cut, replaced and already-loaded files say so, and only a cut one warns", () => {
  const rows = rowsOf(chain([
    file({ path: "a/AGENTS.md", folder: "a", bytes: 40960, loaded_bytes: 32768, limit_bytes: 32768, limit_shared: true, cut: true }),
    file({ path: "b/AGENTS.md", folder: "b", loaded_bytes: 0, replaced_by: "b/AGENTS.override.md" }),
    file({ path: "AGENTS.md", loaded_bytes: 0, counted: true }),
  ], 1));
  assert.deepEqual(rows[0].flag, { words: "Cut off: reads 32 KB of 40 KB", tone: "warning" });
  assert.match(rows[0].bar!.label, /shared by every folder/);
  assert.deepEqual(rows[1].flag, { words: "Replaced by b/AGENTS.override.md", tone: "neutral" });
  assert.equal(rows[1].bar, null);
  assert.equal(rows[2].flag!.words, "Already loaded above");
  assert.equal(rows[2].meta, "Workspace root // 0 tokens");
});

test("imports say what they add", () => {
  const [row] = rowsOf(chain([file({ path: "CLAUDE.md", imports: [
    { path: "AGENTS.md", bytes: 400, counted: false },
    { path: "gone.md", bytes: null, counted: false },
    { path: "twice.md", bytes: 10, counted: true },
  ] })]));
  assert.deepEqual(row.imports.map((i) => i.words), ["100 tokens", "Not there", "Already loaded"]);
  assert.equal(row.meta, "Workspace root // 1,000 tokens // 100 tokens imported");
  assert.equal(row.bar!.value, 4400, "the bar counts what the file brings in");
});

test("the headline gives the cost before the first message", () => {
  assert.equal(headline(chain([file({})], 2)), "1,000 tokens before the first message");
});

test("folder choices: the root, then each project folder once", () => {
  assert.deepEqual(folderChoices(["07-projects/b/SESSION-STATE.md", "07-projects/a/SESSION-STATE.md", "07-projects/a/README.md"]), [
    { value: ".", label: "Workspace root" },
    { value: "07-projects/a", label: "07-projects/a" },
    { value: "07-projects/b", label: "07-projects/b" },
  ]);
});
