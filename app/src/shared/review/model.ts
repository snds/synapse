// The one review pattern's rules (the briefs' Y-09; cross-app decisions 11 and 12), in plain
// functions: what a proposal's state is called, which actions its review offers, which chip of
// Fixes holds it, a unified diff split into files with each file's state and `+n −n`, and the
// words of a review's overline. ReviewLayout.tsx and its uses draw them.
//
// No React and no @unicron/ui at run time, so `npm test` runs it directly.
import type { DiffFile, DiffFileState, DiffLine } from "@unicron/ui";
import { count3 } from "../../shell/status.ts";

/** A proposal's state, as the service names it (`SavedProposal.state`). */
export type ProposalState = "proposed" | "applied" | "undone" | "dismissed" | "superseded";

/** The status word a row and the detail show for each state (Y-09: REVIEW, APPLIED, UNDONE, REJECTED, REPLACED). */
export const STATUS_WORD: Record<ProposalState, string> = {
  proposed: "Review",
  applied: "Applied",
  undone: "Undone",
  dismissed: "Rejected",
  superseded: "Replaced",
};

/** The STATE field row's words: what the state means for the person. */
export const STATE_WORDS: Record<ProposalState, string> = {
  proposed: "Waiting for you. Nothing is written until you approve it.",
  applied: "Applied. Undo puts the files back as they were.",
  undone: "Undone. The files are as they were before it.",
  dismissed: "Rejected. It won't be offered again.",
  superseded: "Replaced: the file changed after this was drafted, so a fresh one was made.",
};

/** A service state the app doesn't know yet reads as waiting: never as a decision it didn't see. */
export const asState = (s: string): ProposalState => (s in STATUS_WORD ? (s as ProposalState) : "proposed");

/** The action row a state offers (Y-09, rows 4 and 5): Approve and Reject while it waits, Undo once applied, nothing after. */
export type ReviewRow = { primary: "approve" | null; secondary: ("reject" | "undo")[] };

export function reviewRow(state: ProposalState): ReviewRow {
  if (state === "proposed") return { primary: "approve", secondary: ["reject"] };
  if (state === "applied") return { primary: null, secondary: ["undo"] };
  return { primary: null, secondary: [] };
}

/** Fixes' chips: what waits, what was applied, and what is closed (rejected, undone, replaced). */
export type Chip = "waiting" | "applied" | "closed";
export const CHIPS: readonly Chip[] = ["waiting", "applied", "closed"];
export const chipOf = (state: ProposalState): Chip => (state === "proposed" ? "waiting" : state === "applied" ? "applied" : "closed");

/** The order a list shows proposals in: waiting first, then applied, then the closed ones; newest first in each. */
const ORDER: Record<ProposalState, number> = { proposed: 0, applied: 1, undone: 2, dismissed: 3, superseded: 4 };
export function byReviewOrder<T extends { state: string; created: string; id: string }>(list: readonly T[]): T[] {
  return [...list].sort((a, b) => ORDER[asState(a.state)] - ORDER[asState(b.state)] || b.created.localeCompare(a.created) || b.id.localeCompare(a.id));
}

/** Counts in mono: the shell's one formatter, three digits as Unicron 1.1 draws them. */
export { count3 };

/** How many lines a file adds and removes, counted from its lines. */
export function diffStats(lines: readonly Pick<DiffLine, "kind">[]): { added: number; removed: number } {
  let added = 0;
  let removed = 0;
  for (const l of lines) {
    if (l.kind === "added") added++;
    else if (l.kind === "removed") removed++;
  }
  return { added, removed };
}

/** `+n −n`, with a true minus sign, as the file rows and the DiffBlock header write it. */
export const statsWords = (s: { added: number; removed: number }): string => `+${s.added} −${s.removed}`;

/** A file's state as its Badge says it (decisions 11). */
export const FILE_STATE_WORD: Record<DiffFileState, string> = { added: "Added", modified: "Modified", deleted: "Deleted", renamed: "Renamed" };

const strip = (p: string) => p.replace(/^[ab]\//, "").replace(/\t.*$/, "");

/**
 * A unified diff split into its files, each with its state and lines (`diff --git` headers, or
 * bare `---` / `+++` pairs as the service writes them). A new file's `---` is `/dev/null`, a
 * deleted file's `+++` is; `rename from` / `rename to` mark a rename. Lines before any file header
 * belong to one file with no path.
 */
export function splitDiff(text: string): DiffFile[] {
  const files: DiffFile[] = [];
  let cur: DiffFile | null = null;
  let from: string | null = null;
  let renameFrom: string | null = null;
  let oldN = 0;
  let newN = 0;
  const open = (): DiffFile => {
    if (!cur) {
      cur = { path: "", state: "modified", lines: [] };
      files.push(cur);
    }
    return cur;
  };
  const rows = text.split("\n");
  for (let i = 0; i < rows.length; i++) {
    const raw = rows[i];
    if (raw.startsWith("diff --git ")) {
      cur = null;
      from = null;
      renameFrom = null;
      continue;
    }
    if (raw.startsWith("rename from ")) {
      renameFrom = raw.slice(12);
      continue;
    }
    if (raw.startsWith("rename to ")) {
      const f = open();
      f.state = "renamed";
      f.previousPath = renameFrom ?? undefined;
      f.path = raw.slice(10);
      continue;
    }
    // A file's header only when the new side's follows: a removed line can start with "--- " too.
    if (raw.startsWith("--- ") && rows[i + 1]?.startsWith("+++ ")) {
      // A file's header: the old side's path. After a file's lines, it starts the next file.
      if ((cur as DiffFile | null)?.lines.length) cur = null;
      from = strip(raw.slice(4));
      continue;
    }
    if (raw.startsWith("+++ ") && rows[i - 1]?.startsWith("--- ")) {
      const to = strip(raw.slice(4));
      const f = open();
      if (from === "/dev/null") {
        f.state = "added";
        f.path = to;
      } else if (to === "/dev/null") {
        f.state = "deleted";
        f.path = from ?? "";
      } else {
        if (f.state !== "renamed" && from && from !== to) {
          f.state = "renamed";
          f.previousPath = from;
        }
        f.path = to;
      }
      continue;
    }
    if (/^(index |new file mode|deleted file mode|similarity index|old mode|new mode)/.test(raw)) continue;
    const hunk = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(raw);
    if (hunk) {
      oldN = Number(hunk[1]);
      newN = Number(hunk[2]);
      open().lines.push({ kind: "hunk", text: raw });
      continue;
    }
    if (raw === "" || raw.startsWith("\\")) continue;
    const f = open();
    if (raw.startsWith("+")) f.lines.push({ kind: "added", text: raw.slice(1), newNumber: newN++ });
    else if (raw.startsWith("-")) f.lines.push({ kind: "removed", text: raw.slice(1), oldNumber: oldN++ });
    else f.lines.push({ kind: "context", text: raw.slice(1), oldNumber: oldN++, newNumber: newN++ });
  }
  return files;
}

/** Past this many files a file list comes first (Y-09, row 3). */
export const FILE_LIST_PAST = 5;
/** A long diff shows this many lines, then "Show n more lines" (Y-09, states). */
export const MAX_LINES = 80;

/**
 * Whether a refused approve means the file changed since the draft (the writer's compare and
 * swap: "… changed since the proposal was made; re-plan it"). Then nothing was written.
 */
export const changedSinceDraft = (message: string): boolean => /changed since the proposal was made|changed since it was (?:read|drafted)/i.test(message);

/** What a failed call said, in its own words. */
export function serviceWords(e: unknown): string {
  const s = e instanceof Error ? e.message : String(e ?? "");
  return s.replace(/^Error:\s*/, "");
}

/**
 * The proposal that replaced a superseded one: the newest later proposal that touches one of its
 * files and isn't itself replaced. None when the service's list holds no such proposal.
 */
export function replacementOf<T extends { id: string; created: string; files: string[]; state: string }>(p: T, all: readonly T[]): T | undefined {
  if (p.state !== "superseded") return undefined;
  return [...all]
    .filter((o) => o.id !== p.id && o.state !== "superseded" && o.created >= p.created && o.files.some((f) => p.files.includes(f)))
    .sort((a, b) => b.created.localeCompare(a.created))[0];
}

/**
 * A review's overline, fact by fact (Y-09, row 1): the id as written, `{n} FILES`, `DRAFTED {ago}`,
 * and `CLAUDE CODE` when an agent fix run filed it. A fact with nothing to say is left out with its separator.
 */
export function overlineParts(input: { id?: string; files?: number; drafted?: string; by?: string | null }): { text: string; asWritten: boolean }[] {
  const out: { text: string; asWritten: boolean }[] = [];
  if (input.id) out.push({ text: input.id, asWritten: true });
  if (input.files !== undefined && input.files > 0) out.push({ text: `${count3(input.files)} ${input.files === 1 ? "file" : "files"}`, asWritten: false });
  if (input.drafted) out.push({ text: `Drafted ${input.drafted}`, asWritten: false });
  if (input.by) out.push({ text: input.by, asWritten: false });
  return out;
}

/** A row's meta (Y-09, the Fixes list): `{n} FILES // {ago}`, then `CLAUDE CODE` when an agent filed it. */
export function rowMeta(input: { files: number; ago?: string; by?: string | null }): string {
  return [`${count3(input.files)} ${input.files === 1 ? "file" : "files"}`, input.ago, input.by].filter(Boolean).join(" · ");
}

// Fixes and harness changes, told apart once: the harness changes are the ones Harnesses lists
// (the drawn Review), the rest are Checks' fixes. The needs-you block splits them the same way
// (shared/needs-you.ts), so a change is never counted in both places.

/** The fixes among the proposals: every one that isn't a harness change. */
export function fixesOf<T extends { id: string }>(all: readonly T[], harnessChanges: readonly { id: string }[] | undefined): T[] {
  const changes = new Set((harnessChanges ?? []).map((c) => c.id));
  return all.filter((p) => !changes.has(p.id));
}

/** Harness changes by the harness each one changes, in the order given. One harness is one file: `harnesses/<id>.json`. */
export function byHarness<T extends { id: string; files?: string[] }>(changes: readonly T[]): { harness: string; changes: T[] }[] {
  const groups = new Map<string, T[]>();
  for (const c of changes) {
    const harness = c.files?.[0]?.split("/").pop()?.replace(/\.json$/, "") ?? c.id;
    groups.set(harness, [...(groups.get(harness) ?? []), c]);
  }
  return [...groups].map(([harness, list]) => ({ harness, changes: list }));
}

/** The harness changes among the proposals, in the service's order. */
export function harnessChangesOf<T extends { id: string }>(all: readonly T[], harnessChanges: readonly { id: string }[] | undefined): T[] {
  const changes = new Set((harnessChanges ?? []).map((c) => c.id));
  return all.filter((p) => changes.has(p.id));
}

/**
 * A decision's toast names the thing (cross-app decisions §12; Synapse 23): "Approved: Fix 1 issue
 * in 1 file", "Rejected Harness research.finding v2". No full stop.
 */
export const decidedWords = (decision: "approved" | "rejected", title: string): string =>
  `${decision === "approved" ? "Approved" : "Rejected"}: ${title.trim().replace(/\.+$/, "")}`.trim();

/** The change evaluator's record a proposal carries (plan 16; Stage L L1.5): it becomes the change ledger's row when the proposal is applied. */
export type ChangeRecord = {
  origin: string;
  class: string;
  guess: string;
  test: { type: string; [k: string]: unknown };
  window_days: number;
  note?: string;
  /** The ledger row's id and time, once applied. */
  ledger_id?: string;
  ledger_ts?: string;
};

/** A ledger test in plain words: what will say whether the change worked. */
export function testWords(test: ChangeRecord["test"]): string {
  const str = (k: string) => (typeof test[k] === "string" ? (test[k] as string) : "");
  const list = (k: string) => (Array.isArray(test[k]) ? (test[k] as unknown[]).map(String) : []);
  switch (test.type) {
    case "route": {
      const loads = list("expect");
      return `“${str("utterance")}” loads ${loads.length ? loads.join(", then ") : "the expected skills"}`;
    }
    case "check":
      return `${str("tool") || "The named check"} passes`;
    case "repeat":
      return `The gap “${str("pattern")}” doesn't come back`;
    case "cost":
      return `${str("metric") || "The token cost"} stays inside its budget`;
    case "none":
      return "No test can prove it; your verdict closes it";
    default:
      return test.type;
  }
}

/** The day a verdict is due: the ledger row's day plus the window, as `YYYY-MM-DD`. */
export function verdictDay(ts: string, windowDays: number): string | null {
  const t = Date.parse(ts);
  if (Number.isNaN(t)) return null;
  return new Date(t + windowDays * 86_400_000).toISOString().slice(0, 10);
}

/** The window in words: its length, and the verdict's day once the row is written. */
export function windowWords(r: Pick<ChangeRecord, "window_days" | "ledger_ts">): string {
  const days = `${r.window_days} ${r.window_days === 1 ? "day" : "days"}`;
  const due = r.ledger_ts ? verdictDay(r.ledger_ts, r.window_days) : null;
  return due ? `${days} · verdict on ${due}` : `${days} · from when you approve`;
}

/** Where a change came from, in words (plan 18 §8). */
export const ORIGIN_WORDS: Record<string, string> = {
  adopt: "Brought in from a source",
  combine: "Combined from overlapping items",
  correct: "A course correction",
  drift: "A hand edit to an adopted item",
  grow: "The growth loop",
};

/** The change record's rows, in SY-04's order: guess, test, window, then where it came from. */
export function recordRows(r: ChangeRecord): { label: string; value: string }[] {
  return [
    { label: "Guess", value: r.guess },
    { label: "Test", value: testWords(r.test) },
    { label: "Window", value: windowWords(r) },
    { label: "Comes from", value: ORIGIN_WORDS[r.origin] ?? r.origin },
  ];
}

/** The review context's rows (plan 12): each part with what it found, or the one line saying none is needed. */
export function contextRows(c: { needed: boolean; reason: string; parts: { title: string; items: string[] }[] } | undefined): { label: string; value: string }[] {
  if (!c) return [];
  if (!c.needed || c.parts.length === 0) return [{ label: c.needed ? "What to weigh" : "No context needed", value: sentenceCase(c.reason) }];
  return c.parts.map((p) => ({ label: p.title, value: p.items.join("; ") || "Nothing found" }));
}

const sentenceCase = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);
