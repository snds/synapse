// Combine through chat (Stage L item L2.8, plan 18 §4.4; SY-24's combine draft). An overlap's
// "Combine" opens the chat scoped to the cluster; the agent drafts one item through the bridge, and
// the service turns the draft into one proposal. These are the plain parts, so `npm test` checks
// them with no browser: the scope, and the draft as SY-24 shows it, each line with where it came
// from. The engine is `sy_overlap::combine`; the service's methods are `overlap_combine_start` and
// `overlap_combine_finish`.
import type { DiffLine } from "./engine.ts";
import { counted } from "./remedy.ts";

/** One item, as an overlap record names it. */
export type OverlapItem = { source: string; path: string; kind?: string | null; name?: string | null };

/** An overlap record (`overlap.schema.json`), as much of it as combine needs. The service reads the rest. */
export type OverlapRecord = {
  id: string;
  kind: "duplicate" | "conflicting-rules";
  members: { item: OverlapItem; evidence?: unknown }[];
  recommendation: { outcome: "keep-first" | "combine" | "split-triggers" | "retire"; reason: string };
  state: "open" | "proposed" | "applied" | "dismissed";
  proposal?: string | null;
  [k: string]: unknown;
};

/** Where the combined item goes. */
export type CombineTarget = { key: string; file: string; kind: string };

/** One line of the draft, and the members (0-based, ranked) it came from. None: the agent's own words. */
export type DraftLine = { text: string; from: number[] };

/** What the draft took from one member, and what it left out. */
export type Taken = { item: OverlapItem; quotes: string[]; left_out: string[]; more_left_out: number };

/** `overlap_combine_finish`'s answer. */
export type CombineResult = {
  proposal: { id: string; title: string; why: string; created: string; state: string; files: string[] };
  draft: { text: string; lines: DraftLine[]; taken: Taken[]; notes: string[] };
  target: CombineTarget;
  overlap: OverlapRecord;
};

/** The name an item goes by: its name, or the last part of its key. */
export function memberName(item: OverlapItem): string {
  if (item.name) return item.name;
  const parts = item.path.replace(/\/+$/, "").split("/");
  return (parts[parts.length - 1] ?? item.path).replace(/\.mdc?$/i, "");
}

/** Whether an overlap can be combined: two or more duplicates. Contradicting rules never are. */
export function canCombine(o: OverlapRecord): boolean {
  return o.kind === "duplicate" && o.members.length >= 2 && o.state === "open";
}

/** What the first message says when the person sends nothing of their own. */
export const COMBINE_ASK = "Combine these into one, quoting what you take from each.";

/** The chat's scope for an overlap: one thread per cluster. Only the label travels to the bridge. */
export function combineScope(o: OverlapRecord) {
  const first = o.members[0]?.item;
  const name = first ? memberName(first) : o.id;
  return {
    item: null,
    label: `overlap ${o.id}`,
    title: `${name}: ${counted(o.members.length, "copy", "copies")}`,
    kind: "overlap",
    key: `overlap:${o.id}`,
    overlap: o,
  };
}

/**
 * The draft as SY-24's combine block shows it: the target file, the first item's lines it dropped
 * as removed, then every draft line. A line from the first item is context; any other line is
 * added, and says which source it came from ("# from team"), or that it is new.
 */
export function draftDiff(r: CombineResult): DiffLine[] {
  const out: DiffLine[] = [{ kind: "file", text: r.target.file }];
  const first = r.draft.taken[0];
  for (const l of first?.left_out ?? []) out.push({ kind: "remove", text: l });
  const lines = [...r.draft.lines];
  while (lines.length && !lines[lines.length - 1].text.trim()) lines.pop();
  for (const l of lines) {
    // Blank lines and marks such as a frontmatter's `---` carry nothing to attribute.
    if (!/[\p{L}\p{N}]/u.test(l.text) || l.from.includes(0)) {
      out.push({ kind: "context", text: l.text });
      continue;
    }
    const sources = l.from.map((i) => r.draft.taken[i]?.item.source).filter((s): s is string => !!s);
    const note = sources.length ? `  # from ${[...new Set(sources)].join(", ")}` : "";
    out.push({ kind: "add", text: `${l.text}${note}` });
  }
  return out;
}

/** One line per member: what was kept from it and what it lost ("tdd (team): 2 passages kept, 1 line left out"). */
export function takenSummary(r: CombineResult): string[] {
  return r.draft.taken.map((t) => {
    const n = t.quotes.length;
    const kept = n === 0 ? "nothing kept" : `${n} ${n === 1 ? "passage" : "passages"} kept`;
    const lost = t.left_out.length + t.more_left_out;
    const left = lost === 0 ? "" : `, ${lost} ${lost === 1 ? "line" : "lines"} left out`;
    return `${memberName(t.item)} (${t.item.source}): ${kept}${left}`;
  });
}

/** The draft card's meta: "Combine draft // 2 files // nothing written yet". */
export function combineMeta(r: CombineResult): string {
  const n = r.proposal.files.length;
  return `Combine draft · ${n} ${n === 1 ? "file" : "files"} · nothing written yet`;
}

/** The agent's words around the draft, with the `<draft>` and `<took>` blocks the card shows taken out. */
export function replyWords(text: string): string {
  return text
    .replace(/<draft>[\s\S]*?<\/draft>/g, "")
    .replace(/<took from="[^"]*">[\s\S]*?<\/took>/g, "")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}
