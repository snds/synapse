// Memory as records (pi-desktop teardown; harness research): the words for the Memory view. Pure,
// so they are tested without a screen.
import type { MemoryRecord } from "../../generated/MemoryRecord.ts";
import type { MemoryView } from "../../generated/MemoryView.ts";

/** What a session start may spend on memory. The engine's default is 4,000. */
export const BUDGETS = [1000, 2000, 4000, 8000] as const;

const n = (x: number) => x.toLocaleString("en-US");

/** The head: what the load costs against its budget, and how many records make it. */
export function memoryHead(v: MemoryView): string {
  const loading = v.records.filter((r) => r.loads).length;
  return `${n(v.used)} of ${n(v.budget)} tokens // ${n(loading)} of ${n(v.records.length)} records load`;
}

/** Why a record that doesn't hold today stays out of every load (dated facts, landscape pick 7). */
const NOT_HELD: Record<string, string> = { expired: "Out of date", superseded: "Replaced", "not-yet": "Not yet" };

/** A record's status: one that doesn't hold today never loads; standing ones always do; the rest load while they fit. */
export const recordStatus = (r: MemoryRecord) => NOT_HELD[r.holds] ?? (r.standing ? "Every session" : r.loads ? "Loads" : "Over budget");

export const recordMeta = (r: MemoryRecord) =>
  [r.kind || "record", `${n(r.tokens)} tokens`, r.superseded_by ? `replaced by ${r.superseded_by.replace(/^\[\[|\]\]$/g, "")}` : r.valid_until ? `until ${r.valid_until}` : null]
    .filter(Boolean)
    .join(" // ");
