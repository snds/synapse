import assert from "node:assert/strict";
import { test } from "node:test";
import { CREATE_PATH, IMPORT_PATH, MERGE_PATH, validateCreateSearch, validateImportSearch, validateMergeSearch } from "./route.ts";

test("the three addresses keep their names", () => {
  assert.deepEqual([IMPORT_PATH, MERGE_PATH, CREATE_PATH], ["/import", "/merge", "/create"]);
});

test("an import keeps which one, the finding open and the review's filter", () => {
  assert.deepEqual(validateImportSearch({ id: "imp-sample-1", finding: "f-imp-sample-1-0003", filter: "waiting" }), {
    id: "imp-sample-1", finding: "f-imp-sample-1-0003", filter: "waiting", new: undefined, peek: undefined, focus: undefined,
  });
  for (const filter of ["waiting", "accept", "edit", "reject"]) assert.equal(validateImportSearch({ filter }).filter, filter);
  // "all" is the address with no filter.
  assert.equal(validateImportSearch({ filter: "all" }).filter, undefined);
});

test("new=1 asks for the first step, picking a folder", () => {
  for (const on of [1, "1", true, "true"]) assert.equal(validateImportSearch({ new: on }).new, true);
  assert.equal(validateImportSearch({ new: 0 }).new, undefined);
  assert.equal(validateImportSearch({}).new, undefined);
});

test("Import into this workspace takes the folder to read; Create takes nothing", () => {
  assert.equal(validateMergeSearch({ path: "~/Projects/acme-notes" }).path, "~/Projects/acme-notes");
  assert.equal(validateMergeSearch({}).path, undefined);
  assert.deepEqual(validateCreateSearch({ name: "x" }), { peek: undefined, focus: undefined });
});

test("the holding area keeps its step, the item and batch open, and the verdict filter", async () => {
  const { HOLDING_PATH, validateHoldingSearch } = await import("./route.ts");
  assert.equal(HOLDING_PATH, "/import/holding");
  assert.deepEqual(validateHoldingSearch({ id: "workspace", step: "sort", item: "03-skills/legion-project", filter: "dead" }), {
    id: "workspace", step: "sort", item: "03-skills/legion-project", batch: undefined, filter: "dead", peek: undefined, focus: undefined,
  });
  assert.equal(validateHoldingSearch({ batch: 2 }).batch, 2);
  assert.equal(validateHoldingSearch({ batch: "3" }).batch, 3);
  assert.equal(validateHoldingSearch({ batch: "x" }).batch, undefined);
  assert.equal(validateHoldingSearch({ step: "nowhere", filter: "all" }).step, undefined);
  assert.equal(validateHoldingSearch({ filter: "all" }).filter, undefined);
});
