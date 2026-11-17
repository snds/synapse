import assert from "node:assert/strict";
import { test } from "node:test";
import {
  batchMeta, batchState, filterItems, folderKind, folderToAsk, gitLine, holdingFooter, itemMeta, lookHint, mapFooter, overline,
  promotable, promoteLabel, routingLines, size, type Batch, type LayoutMap, type Look, type Sorted,
} from "./holding.ts";

const item = (path: string, verdict: Sorted["verdict"], headline: string, kind = "skill"): Sorted => ({
  path, kind, name: path.split("/").pop()!, hash: "sha256:00", verdict, headline, evidence: { loads: { recent: 0, total: 0 }, why: [headline], lines: [] },
});

test("the overline names the step, as SY-100 to SY-104 draw it", () => {
  assert.equal(overline("pick"), "Import // Step 1 of 4");
  assert.equal(overline("sort"), "Import // Step 3 of 4 // Holding area");
  assert.equal(overline("promote"), "Import // Step 3 of 4 // Promote");
  assert.equal(overline("map"), "Import // Step 4 of 4");
});

test("a row's meta line is its kind, then its strongest evidence", () => {
  assert.equal(itemMeta(item("03-skills/figma-use", "live", "Loaded 41 times in 90 days")), "Skill // loaded 41 times in 90 days");
  assert.equal(itemMeta(item("03-skills/legion-project", "dead", "Not loaded in 214 days")), "Skill // not loaded in 214 days");
});

test("the filters narrow by verdict, and all shows everything", () => {
  const all = [item("a", "live", "x"), item("b", "dead", "y"), item("c", "unsure", "z")];
  assert.equal(filterItems(all, "all").length, 3);
  assert.deepEqual(filterItems(all, "dead").map((i) => i.path), ["b"]);
});

test("the holding area's footer says what moved and whether the originals still match", () => {
  const sort = { items: Array.from({ length: 1412 }, (_, n) => item(`i${n}`, "live", "x")) } as never;
  assert.equal(holdingFooter({ sort, promoted: [], originals_unchanged: true }), "1,412 items · nothing has moved · originals unchanged (fingerprints match)");
  assert.equal(holdingFooter({ sort, promoted: ["a", "b"], originals_unchanged: false }), "1,412 items · 2 promoted · the original folder changed since the scan");
});

const batch: Batch = {
  n: 2,
  title: "Skills",
  items: [
    { item: "03-skills/figma-use", name: "figma-use", kind: "skill", place: "03-skills/figma-use" },
    { item: "03-skills/ds-advisor", name: "ds-advisor", kind: "skill", place: "03-skills/ds-advisor" },
    { item: "03-skills/lead-art-director", name: "lead-art-director", kind: "skill", place: "03-skills/lead-art-director", held: "Something is already at 03-skills/lead-art-director" },
  ],
};

test("a batch is promoted once every item it can promote is in", () => {
  assert.equal(batchState(batch, [], true), "Previewing");
  assert.equal(batchState(batch, [], false), "Waiting");
  assert.equal(batchState(batch, ["03-skills/figma-use", "03-skills/ds-advisor"], false), "Promoted");
  assert.equal(batchMeta(batch), "3 items // figma-use, ds-advisor…");
});

test("held-back rows don't go in, and the tools of the rest wait for a yes", () => {
  const rows = [
    { item: "a", place: "a", gate: { tools: [{ id: "script:run.sh", kind: "script", name: "run.sh", file: "run.sh", detail: [] }] } as never },
    { item: "b", place: "b", held: "Hidden text in 1 place" },
    { item: "c", place: "c", gate: { tools: [] } as never },
  ];
  const p = promotable(rows, new Set(["c"]));
  assert.deepEqual(p.going.map((r) => r.item), ["a"]);
  assert.deepEqual(p.tools, [{ id: "script:run.sh", label: "Script run.sh", item: "a" }]);
  assert.equal(promoteLabel(23), "Promote 23 items");
  assert.equal(promoteLabel(1), "Promote 1 item");
  assert.deepEqual(routingLines({ routing: [{ folder: "03-skills", lands_as: "skill", items: 23 }] }), [{ kind: "added", text: "03-skills/: 23 skill items" }]);
});

const map: LayoutMap = {
  dialect: "layered",
  files: 1412,
  accounted: 1412,
  folders: [
    { folder: "03-skills/", kind: "skill", sure: "sure", why: "362 skills, each with a SKILL.md", files: 630 },
    { folder: "02-shared-references/", sure: "unsure", why: "Mixed", files: 89 },
    { folder: "00-bootstrap/", sure: "unsure", why: "Mixed", files: 40 },
    { folder: "(top level)", sure: "unsure", why: "Mixed", files: 22 },
  ],
};

test("the layout map asks about the biggest folder it couldn't map, and counts what's mapped", () => {
  assert.equal(folderToAsk(map)?.folder, "02-shared-references/");
  assert.equal(folderKind(map.folders[0]), "Skills");
  assert.equal(folderKind(map.folders[1]), "Not mapped yet");
  assert.equal(mapFooter(map), "1 of 4 folders mapped · nothing lost against the original index (1,412 of 1,412)");
});

test("the quick look reads as SY-100 draws it", () => {
  const look: Look = {
    folder: "/Users/x/Projects/Workspace", files: 1412, folders: 214, bytes: 38 * 1024 * 1024,
    git: { remote: "git@github.com:snds/workspace.git", branch: "main", head: "ae77f599", dirty: false },
    apps: ["Claude Code", "Cursor"], contract: ["AGENTS.md", "CLAUDE.md"], dialect: "layered",
  };
  assert.equal(gitLine(look), "snds/workspace · main @ ae77f599 · no unsaved changes");
  assert.equal(lookHint(look), "Agent workspace: has AGENTS.md and CLAUDE.md");
  assert.equal(size(look.bytes), "38 MB");
  assert.equal(gitLine({ ...look, git: null }), "Not a git repository");
});
