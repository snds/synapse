import assert from "node:assert/strict";
import { test } from "node:test";
import type { MemoryRecord } from "../../generated/MemoryRecord.ts";
import { memoryHead, recordMeta, recordStatus } from "./memory.ts";

const rec = (over: Partial<MemoryRecord>): MemoryRecord => ({
  path: "06-context/memory/a.md", name: "a", description: "", kind: "", standing: false, tokens: 12, loads: true, modified: 0, ...over,
});

test("the head says what the load costs and how many records make it", () => {
  const v = { dir: "06-context/memory", budget: 4000, used: 1240, preview: "", records: [rec({}), rec({ loads: false }), rec({ standing: true })] };
  assert.equal(memoryHead(v), "1,240 of 4,000 tokens // 2 of 3 records load");
});

test("a record says whether it loads, and standing ones always do", () => {
  assert.equal(recordStatus(rec({ standing: true, loads: true })), "Every session");
  assert.equal(recordStatus(rec({})), "Loads");
  assert.equal(recordStatus(rec({ loads: false })), "Over budget");
});

test("a record's meta is its kind and cost", () => {
  assert.equal(recordMeta(rec({ kind: "fact", tokens: 1200 })), "fact // 1,200 tokens");
  assert.equal(recordMeta(rec({})), "record // 12 tokens");
});
