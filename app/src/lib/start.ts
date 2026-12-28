// Skip to a starter persona, or a blank workspace (Stage L item L6.6; SY-80, SY-85, SY-86): the
// words each card and row shows, from the engine's own shapes. No imports but types, so `npm test`
// runs it directly.
import type { SkeletonPart } from "../generated/SkeletonPart.ts";
import type { StartCard } from "../generated/StartCard.ts";
import type { StartOptions } from "../generated/StartOptions.ts";
import { counted } from "./remedy.ts";

/** A number as an index (`01`). */
export const index = (n: number): string => String(n).padStart(2, "0");

/** A sentence's first clause, starting lower case unless it starts with a name ("validate-data" stays). */
function clause(s: string): string {
  const first = s.split(";")[0].trim();
  return /^[A-Z][a-z]/.test(first) ? first[0].toLowerCase() + first.slice(1) : first;
}

/** The two lines under a persona card's name: what it gives, then what it connects to and checks. */
export function evidence(c: StartCard): [string, string] {
  const skills = `${c.skills} ${c.skills === 1 ? "skill" : "skills"}`;
  const names = c.skill_names.slice(0, 3);
  const connects = c.connectors.slice(0, 2).join(", ");
  return [names.length ? `${skills}: ${names.join(", ")}` : skills, [connects, clause(c.gate)].filter(Boolean).join(" · ")];
}

/** The line under the cards: what every persona shares, and which is lightest. */
export function shared(o: StartOptions): string {
  const lightest = o.personas.find((p) => p.default)?.name;
  const { skills, connectors } = o.base;
  const parts = [`AGENTS.md`, skills.length ? `${counted(skills.length, "skill")} (${skills.join(", ")})` : "", connectors.length ? `the ${connectors.join(" and ")} ${connectors.length === 1 ? "connector" : "connectors"}` : ""].filter(Boolean);
  const all = parts.length > 1 ? `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}` : parts[0];
  return `All include ${all}.${lightest ? ` Lightest: ${lightest}.` : ""}`;
}

/** What each part of the baseline is for (SY-86's table). */
export const PART_USE: Record<string, string> = {
  contract: "The contract: who you are, and what agents must never do",
  context: "Facts every session should know, in short notes",
  routing: "Where each kind of thing lives, so agents look there first",
  handoff: "Where the last session stopped, so the next one picks up",
  session: "What an agent does when a session starts and ends",
  checks: "The checks to run before calling work done",
  ledger: "A record of every change and whether it helped",
  other: "Other files",
};

/** A part's row: its path, whether it's a folder, and how many files it holds. */
export function partRow(p: SkeletonPart): { path: string; folder: boolean; files: number; use: string } {
  return { path: p.path, folder: p.path.endsWith("/"), files: p.files.length, use: PART_USE[p.id] ?? PART_USE.other };
}

/** `blank`, or a persona id: what the address's `pick` may hold. */
export function isPick(s: string, o: StartOptions | undefined): boolean {
  return s === "blank" || !!o?.personas.some((p) => p.id === s);
}

/**
 * Where the person is in the start flow (X16 fixes): the section, and the place within it when a
 * section has several parts ("4 of 7" questions). Every start screen's header and overline say it.
 */
export type FlowStep = { current: number; total: number; title: string; sub?: { current: number; total: number } | string };

/** The section's name with the place within it: "About you · 4 of 7". */
export function stepTitle(s: FlowStep): string {
  if (!s.sub) return s.title;
  return `${s.title} · ${typeof s.sub === "string" ? s.sub : `${s.sub.current} of ${s.sub.total}`}`;
}

/** The page's overline: "Step 2 of 4 // About you · question 4 of 7". `unit` names the parts. */
export function stepOverline(s: FlowStep, unit?: string): string {
  const within = !s.sub ? "" : typeof s.sub === "string" ? ` · ${s.sub}` : ` · ${unit ? `${unit} ` : ""}${s.sub.current} of ${s.sub.total}`;
  return `Step ${s.current} of ${s.total} · ${s.title}${within}`;
}
