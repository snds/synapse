// The harness catalog (Stage L L4.1, SY-40): the words and counts the screen shows, from the
// service's `harness_catalog`. Pure, so the tests read it without a window.
import type { Catalog } from "../generated/Catalog.ts";
import type { CatalogEntry } from "../generated/CatalogEntry.ts";
import type { CatalogGroup } from "../generated/CatalogGroup.ts";
import type { CatalogRun } from "../generated/CatalogRun.ts";

export type { Catalog, CatalogEntry, CatalogGroup };

/** The groups in the order the screen lists them (SY-40). */
export const GROUP_ORDER: CatalogGroup[] = ["output", "domain", "role", "own"];

/** A group's chip label and its overline. The app's own group is named for the app (`app`). */
export function groupWords(id: CatalogGroup, app: string): { label: string; title: string } {
  switch (id) {
    case "output":
      return { label: "Output", title: "Output // makes a thing" };
    case "domain":
      return { label: "Domain", title: "Domain // a kind of work" };
    case "role":
      return { label: "Role", title: "Role // a way of working" };
    case "own":
      return { label: `${app}'s own`, title: `${app}'s own` };
  }
}

/** The kind filter: everything, or one group. */
export type Show = "all" | CatalogGroup;

export function isShow(v: unknown): v is Show {
  return v === "all" || GROUP_ORDER.some((g) => g === v);
}

/** How many harnesses each chip shows. */
export function groupCounts(c: Catalog): Record<Show, number> {
  const out: Record<Show, number> = { all: c.entries.length, output: 0, domain: 0, role: 0, own: 0 };
  for (const e of c.entries) out[e.group] += 1;
  return out;
}

/** The groups that hold a harness the filter shows, with their rows, in order. */
export function grouped(c: Catalog, show: Show, app: string): { id: CatalogGroup; title: string; rows: CatalogEntry[] }[] {
  return GROUP_ORDER.filter((g) => show === "all" || g === show)
    .map((g) => ({ id: g, title: groupWords(g, app).title, rows: c.entries.filter((e) => e.group === g) }))
    .filter((g) => g.rows.length > 0);
}

/** A row's key in the address: the id, and the source when it isn't the copy the gate uses. */
export function entryKey(e: CatalogEntry): { harness: string; from?: string } {
  return e.used ? { harness: e.id } : { harness: e.id, from: e.origin.source };
}

/** The row an address names: by its source when given, else the copy the gate uses, else the first. */
export function findEntry(c: Catalog | undefined, harness?: string, from?: string): CatalogEntry | undefined {
  if (!c || !harness) return undefined;
  const same = c.entries.filter((e) => e.id === harness);
  if (from) return same.find((e) => e.origin.source === from);
  return same.find((e) => e.used) ?? same[0];
}

/** A file's short name: a skill by its folder, anything else by its file name without `.md`. */
export function shortName(path: string): string {
  const parts = path.split("/");
  const last = parts.at(-1) ?? path;
  if (last === "SKILL.md" && parts.length > 1) return parts.at(-2) ?? path;
  return last.endsWith(".md") ? last.slice(0, -3) : last;
}

/** A list in a few words: the first `max`, then "+N more". */
export function fewWords(names: string[], max = 3): string {
  if (names.length <= max) return names.join(", ");
  return `${names.slice(0, max).join(", ")} +${names.length - max} more`;
}

/** What a harness loads, in order, by short name. */
export function controlsWords(e: CatalogEntry): string {
  return fewWords(e.controls.map(shortName));
}

/** Who decides its gates, in counts: "5 checked, 1 by a judge, 1 by you". */
export function gatesWords(e: CatalogEntry): string {
  const n = (cls: string) => e.gates.filter((g) => g.class === cls).length;
  const parts = [
    n("measured") && `${n("measured")} checked`,
    n("judged") && `${n("judged")} by a judge`,
    n("person") && `${n("person")} by you`,
    n("unbound") && `${n("unbound")} not set`,
  ].filter(Boolean);
  return parts.join(", ");
}

/** What it relies on, each with where it comes from: "research-methods // workspace". */
export function supportsWords(e: CatalogEntry, max = 2): string {
  return fewWords(e.supports.map((s) => `${s.kind === "reading" ? shortName(s.name) : s.name} // ${s.from}`), max);
}

/** Where the harness itself comes from, in a word. */
export function originWords(e: CatalogEntry): string {
  return e.origin.source === "library" ? "Built in" : e.origin.source;
}

/** A run's result as the row's word before its time. */
export function runWord(r: CatalogRun): string {
  if (r.result === "pass") return "Passed";
  if (r.result === "fail") return "Failed";
  if (r.result === "blocked") return "Blocked";
  return "Ran";
}

/** The apps where it can stop an agent, by name. */
export function blocksIn(e: CatalogEntry): string[] {
  return e.surfaces.filter((s) => s.can_block).map((s) => s.label || s.surface);
}

/** The four metrics over the catalog (SY-40). */
export function metrics(c: Catalog) {
  const blocked = c.entries.filter((e) => e.last_run?.result === "blocked");
  const newest = [...blocked].sort((a, b) => (b.last_run?.at ?? "").localeCompare(a.last_run?.at ?? ""))[0];
  return {
    harnesses: c.entries.length,
    sources: c.sources,
    gates: c.entries.reduce((n, e) => n + e.gates.length, 0),
    week: c.week,
    blocked: blocked.length,
    newestBlocked: newest,
  };
}

/** The week's runs in words: "36 passed, 2 blocked". */
export function weekWords(w: Catalog["week"]): string {
  if (w.runs === 0) return "None yet";
  return [w.passed && `${w.passed} passed`, w.failed && `${w.failed} failed`, w.blocked && `${w.blocked} blocked`].filter(Boolean).join(", ");
}
