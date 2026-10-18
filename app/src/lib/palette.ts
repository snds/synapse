// The command palette's search (Sean's review, F7): one ranking for commands, places, projects,
// skills, files and settings, and what you opened recently on this device.

/**
 * How well `text` matches `query`, 0 when it doesn't: the whole text starting with it beats a
 * word starting with it, which beats it anywhere, which beats every word of it somewhere, which
 * beats its letters in order. Case doesn't matter.
 */
export function score(text: string, query: string): number {
  const t = text.toLowerCase();
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  if (t.startsWith(q)) return 100;
  if (t.split(/[\s/._-]+/).some((w) => w.startsWith(q))) return 80;
  if (t.includes(q)) return 60;
  const words = q.split(/\s+/).filter(Boolean);
  if (words.length > 1 && words.every((w) => t.includes(w))) return 40;
  let at = 0;
  for (const c of q.replace(/\s+/g, "")) {
    at = t.indexOf(c, at);
    if (at < 0) return 0;
    at += 1;
  }
  // Letters in order only count when they're close together, or "abc" would match anything long.
  return q.length >= 3 && at - t.indexOf(q[0]) <= q.length * 3 ? 20 : 0;
}

/** The best score over an item's words (its label first, then anything it's found by). */
export function best(query: string, ...texts: (string | null | undefined)[]): number {
  return Math.max(0, ...texts.filter((t): t is string => !!t).map((t, i) => score(t, query) - (i === 0 ? 0 : 5)));
}

/** The top `n` of `items` for a query, best first, ties in their original order. */
export function top<T>(items: T[], query: string, texts: (item: T) => (string | null | undefined)[], n: number): { item: T; score: number }[] {
  return items
    .map((item, i) => ({ item, i, score: best(query, ...texts(item)) }))
    .filter((r) => r.score > 0)
    .sort((a, b) => b.score - a.score || a.i - b.i)
    .slice(0, n)
    .map(({ item, score }) => ({ item, score }));
}

/** Something you opened: a file, a skill or a project. */
export type Recent = { kind: "file" | "skill" | "project"; id: string; label: string; at: number };

const RECENT_KEY = "palette-recent";
const RECENT_MAX = 8;

/** What you opened lately on this device, newest first. Storage can be unavailable; then it's empty. */
export function recents(): Recent[] {
  try {
    const raw = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(raw) ? raw.filter((r) => r && typeof r.id === "string" && typeof r.label === "string") : [];
  } catch {
    return [];
  }
}

/** Notes that you opened something, so the palette can offer it again. */
export function remember(r: Omit<Recent, "at">): void {
  try {
    const next = [{ ...r, at: Date.now() }, ...recents().filter((x) => !(x.kind === r.kind && x.id === r.id))].slice(0, RECENT_MAX);
    localStorage.setItem(RECENT_KEY, JSON.stringify(next));
  } catch {
    // Not remembered this time; the palette still works without it.
  }
}
