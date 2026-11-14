// What Search finds: one ranking (lib/palette.ts, the command menu's own) over the workspace's
// skills, files and projects and Settings' sections, grouped by kind, the group with the best
// match first. No React and no engine call: the page hands it what it already loaded.
import { top } from "../../lib/palette.ts";
import type { Kind } from "./route.ts";

/** One thing found: what it is, the id its place opens it by, and the two lines its row shows. */
export type Result = { kind: Kind; id: string; title: string; meta?: string };
export type Group = { kind: Kind; results: Result[] };

/** What the page has loaded. A list still loading is left out, and its group shows when it arrives. */
export type Sources = {
  skills?: { path: string; name: string; description: string; tier: string | null; hub: string | null }[];
  files?: { path: string; title: string | null; node_type: string | null; class: string }[];
  projects?: { path: string; title: string; next?: string }[];
  settings?: { id: string; label: string; group: string; keywords: string }[];
};

/** How many rows a kind shows. The workspace has thousands of files; the best few are what's wanted. */
export const PER_KIND = 12;

/** Each kind's name over its results. */
export const KIND_LABEL: Record<Kind, string> = {
  knowledge: "Knowledge", skills: "Skills", checks: "Checks", harnesses: "Harnesses", projects: "Projects", settings: "Settings",
};

/** The groups for a search, best group first. Nothing for no words. `only` keeps one kind. */
export function results(query: string, from: Sources, only?: Kind): Group[] {
  const q = query.trim();
  if (!q) return [];
  const ranked: { kind: Kind; best: number; results: Result[] }[] = [];
  const add = <T>(kind: Kind, items: T[] | undefined, texts: (item: T) => (string | null | undefined)[], row: (item: T) => Omit<Result, "kind">) => {
    if (!items || (only && only !== kind)) return;
    const found = top(items, q, texts, PER_KIND);
    if (found.length) ranked.push({ kind, best: found[0].score, results: found.map(({ item }) => ({ kind, ...row(item) })) });
  };
  add("knowledge", from.files?.filter((f) => f.class !== "excluded"), (f) => [f.path.split("/").pop(), f.title, f.path],
    (f) => ({ id: f.path, title: f.path, meta: f.node_type ?? undefined }));
  add("skills", from.skills, (s) => [s.name, s.description],
    (s) => ({ id: s.path, title: s.name, meta: [s.tier, s.hub].filter(Boolean).join(" // ") || undefined }));
  add("projects", from.projects, (p) => [p.title, p.path], (p) => ({ id: p.path, title: p.title, meta: p.next }));
  add("settings", from.settings, (s) => [s.label, "settings", s.keywords], (s) => ({ id: s.id, title: s.label, meta: s.group }));
  // Ties keep the kinds' own order, so the same words give the same page.
  return ranked.sort((a, b) => b.best - a.best).map(({ kind, results }) => ({ kind, results }));
}

/** How many results there are in all. */
export const total = (groups: Group[]): number => groups.reduce((n, g) => n + g.results.length, 0);
