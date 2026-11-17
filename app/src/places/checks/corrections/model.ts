// Course corrections (SY-51, Stage L item L3.7): the rules the log and its notice follow. Each row
// answers three things in one line: what changed, the rule it served, and whether the next agent
// has read the notice. Run with `npm test`.
import type { Correction } from "../../../generated/Correction.ts";

/** A chip over the log: everything, what no agent has read yet, or one project's corrections. */
export type Filter = "all" | "unread" | `project:${string}`;

/** When, as the log's first column says it: "Today 18:41", "Yesterday 09:12", "Thu 16:20", "2 Nov". */
export function whenWords(at: string, now: Date = new Date()): string {
  const t = new Date(at);
  if (Number.isNaN(t.getTime())) return "";
  const clock = t.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  const days = Math.round((new Date(t).setHours(0, 0, 0, 0) - new Date(now).setHours(0, 0, 0, 0)) / (24 * 3600 * 1000));
  if (days === 0) return `Today ${clock}`;
  if (days === -1) return `Yesterday ${clock}`;
  if (days > -7 && days < 0) return `${t.toLocaleDateString("en-GB", { weekday: "short" })} ${clock}`;
  return t.toLocaleDateString("en-GB", { day: "numeric", month: "short" });
}

/** The notice column: who has read it, or that nobody has. An undone correction says so instead. */
export function readWords(c: Correction): string {
  if (c.state === "undone") return "Undone";
  const n = new Set(c.read_by.map((r) => r.session)).size;
  return n === 0 ? "Not read yet" : `Read by ${n}`;
}

/** Whether no agent has read it yet (an undone one has nothing left to read). */
export const unread = (c: Correction) => c.state !== "undone" && c.read_by.length === 0;

/** The project a correction tells, when it tells one project only. */
export function projectOf(c: Correction): string | undefined {
  return c.scope.startsWith("project:") ? c.scope.slice("project:".length) : undefined;
}

/** The chips: all, not read yet, then each project with corrections, in name order. */
export function chips(list: Correction[]): { value: Filter; label: string; count: number }[] {
  const projects = new Map<string, number>();
  for (const c of list) {
    const p = projectOf(c);
    if (p) projects.set(p, (projects.get(p) ?? 0) + 1);
  }
  return [
    { value: "all", label: "All", count: list.length },
    { value: "unread", label: "Not read yet", count: list.filter(unread).length },
    ...[...projects.entries()].sort(([a], [b]) => a.localeCompare(b)).map(([p, count]) => ({ value: `project:${p}` as Filter, label: p, count })),
  ];
}

/** The rows a chip shows. */
export function shown(list: Correction[], f: Filter): Correction[] {
  if (f === "unread") return list.filter(unread);
  if (f.startsWith("project:")) return list.filter((c) => c.scope === f);
  return list;
}

/** Who is told, in words. */
export function scopeWords(scope: string): string {
  if (scope.startsWith("project:")) return `Agents on ${scope.slice(8)}`;
  if (scope.startsWith("surface:")) return `Agents in ${scope.slice(8)}`;
  return "Every agent in this workspace";
}

/** Where the correction's directions stand. */
export function directionsWords(c: Correction): string {
  if (c.directions === "updated") return "Updated; the old paths now fail their check";
  if (c.directions === "waiting") return "An update waits for your review";
  return "Nothing to update";
}

/** One reader as the "Read by" list says it: the app, then when. */
export function readerWords(r: { surface: string | null; session: string; at: string }, now: Date = new Date()): { who: string; when: string } {
  return { who: r.surface ?? r.session, when: whenWords(r.at, now) };
}

/** The undo button's words: a move says so, anything else is a correction. */
export function undoWords(c: Correction): string {
  return /^(move|moved)\b/i.test(c.title) ? "Undo this move" : "Undo this correction";
}

/** The correction the address names, when it is still in the log. */
export function chosen(list: Correction[], id: string | undefined): Correction | undefined {
  return (id && list.find((c) => c.id === id)) || undefined;
}
