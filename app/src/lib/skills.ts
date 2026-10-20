/**
 * Domains & skills as a structure (Sean's UI review round 2, F23). A flat list of 348 skills with a
 * tier chip on each read as one long column. The workspace's own structure says how to read it:
 * a domain's foundations come first (they load before anything else in it), each hub carries its
 * spokes, and cross-cutting skills (lenses) and the rest come last.
 *
 * - **Foundations:** tier `foundation`, in their own domain.
 * - **Hubs:** tier `hub`, or any skill another names as its hub. Each holds the skills that name it,
 *   wherever those live, so a spoke is always found inside its hub; a spoke from another domain
 *   says which.
 * - **Cross-cutting:** tier `cross-cutting`.
 * - **Other:** everything else: no tier and no hub, or a hub that names no skill here.
 */
import type { Skill } from "@/generated/Skill";

export const NO_DOMAIN = "No domain";

export type HubGroup = { hub: Skill; spokes: Skill[] };
export type DomainTree = {
  domain: string;
  foundations: Skill[];
  hubs: HubGroup[];
  crossCutting: Skill[];
  other: Skill[];
  /** Every skill shown in this domain, nested ones included. */
  total: number;
};

const byNameOf = (a: Skill, b: Skill) => a.name.localeCompare(b.name);

/** The skills by domain, each as foundations, hubs with their spokes, cross-cutting and the rest. */
export function domainTree(skills: Skill[]): DomainTree[] {
  const byName = new Map(skills.map((s) => [s.name, s]));
  // A hub is what the workspace says it is, or what another skill names as its hub.
  const named = new Set(skills.map((s) => s.hub).filter((h): h is string => !!h && byName.has(h)));
  const isHub = (s: Skill) => s.tier === "hub" || (named.has(s.name) && s.tier !== "foundation");
  const spokesOf = new Map<string, Skill[]>();
  const nested = new Set<string>();
  for (const s of skills) {
    const hub = s.hub ? byName.get(s.hub) : undefined;
    if (!hub || hub === s || isHub(s) || s.tier === "foundation" || s.tier === "cross-cutting" || !isHub(hub)) continue;
    spokesOf.set(hub.path, [...(spokesOf.get(hub.path) ?? []), s]);
    nested.add(s.path);
  }
  const domains = new Map<string, DomainTree>();
  const tree = (d: string) => {
    const t = domains.get(d) ?? { domain: d, foundations: [], hubs: [], crossCutting: [], other: [], total: 0 };
    domains.set(d, t);
    return t;
  };
  for (const s of skills) {
    if (nested.has(s.path)) continue;
    const t = tree(s.domain ?? NO_DOMAIN);
    if (s.tier === "foundation") t.foundations.push(s);
    else if (isHub(s)) t.hubs.push({ hub: s, spokes: (spokesOf.get(s.path) ?? []).sort(byNameOf) });
    else if (s.tier === "cross-cutting") t.crossCutting.push(s);
    else t.other.push(s);
  }
  const out = [...domains.values()];
  for (const t of out) {
    t.foundations.sort(byNameOf);
    t.hubs.sort((a, b) => byNameOf(a.hub, b.hub));
    t.crossCutting.sort(byNameOf);
    t.other.sort(byNameOf);
    t.total = t.foundations.length + t.crossCutting.length + t.other.length + t.hubs.reduce((n, h) => n + 1 + h.spokes.length, 0);
  }
  return out.sort((a, b) => (a.domain === NO_DOMAIN ? 1 : b.domain === NO_DOMAIN ? -1 : a.domain.localeCompare(b.domain)));
}

/** A domain's makeup in words: `2 foundations · 3 hubs with 14 spokes · 4 cross-cutting`. */
export function makeup(t: DomainTree): string {
  const spokes = t.hubs.reduce((n, h) => n + h.spokes.length, 0);
  const n = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;
  return [
    t.foundations.length && n(t.foundations.length, "foundation"),
    t.hubs.length && `${n(t.hubs.length, "hub")}${spokes ? ` with ${n(spokes, "spoke")}` : ""}`,
    t.crossCutting.length && `${t.crossCutting.length} cross-cutting`,
    t.other.length && `${t.other.length} other`,
  ].filter(Boolean).join(" · ");
}
