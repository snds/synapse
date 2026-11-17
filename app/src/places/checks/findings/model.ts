// Findings (SY-50) and the weekly digest (SY-55), Stage L item L7.2 (D267): the rules in plain
// functions. What blocks or misleads agents is live; the rest waits for the weekly digest, by area.
// The service's scheduled lint keeps both (crates/sy-service/src/findings.rs).
//
// No React and no @unicron/ui, so `npm test` runs it directly.
import type { Digest } from "../../../generated/Digest.ts";
import type { Finding } from "../../../generated/Finding.ts";

/** The areas in the order the screens list them; the service names the same seven. */
export const AREAS = ["workspace", "knowledge", "projects", "sources", "harnesses", "coordination", "devices"] as const;

const AREA_WORD: Record<string, string> = {
  workspace: "Workspace",
  knowledge: "Knowledge",
  projects: "Projects",
  sources: "Sources",
  harnesses: "Harnesses",
  coordination: "Coordination",
  devices: "Devices",
};

export const areaWord = (area: string): string => AREA_WORD[area] ?? area[0]?.toUpperCase() + area.slice(1);

/** Where a finding is: its first file, and how many more. */
export function whereOf(f: Pick<Finding, "nodes" | "count">): string {
  const first = f.nodes[0] ?? "";
  const more = Math.max(f.count, f.nodes.length) - 1;
  return more > 0 ? `${first} and ${more.toLocaleString()} more` : first;
}

/** A row's meta line: `WORKSPACE // 03-skills/figma-use/SKILL.md`. */
export const metaOf = (f: Pick<Finding, "area" | "nodes" | "count">): string => [areaWord(f.area), whereOf(f)].filter(Boolean).join(" // ");

/** The digest's findings in groups by area, in the screens' order. Areas with none are left out. */
export function byArea<T extends Pick<Finding, "area">>(findings: T[]): { area: string; findings: T[] }[] {
  const order = [...AREAS, ...new Set(findings.map((f) => f.area).filter((a) => !(AREAS as readonly string[]).includes(a)))];
  return order.map((area) => ({ area, findings: findings.filter((f) => f.area === area) })).filter((g) => g.findings.length > 0);
}

/** A finding the app can draft a fix for by itself: mechanical, and a check it knows how to fix. Ticked at first. */
export const isSafe = (f: Pick<Finding, "fix_kind" | "check">, automatic: readonly string[] = []): boolean =>
  f.fix_kind === "mechanical" && automatic.includes(f.check);

/** What a finding's button does: draft the app's own fix, or open the check, where its remedy is. */
export type FindingAction = { kind: "draft"; label: "Fix" } | { kind: "open"; label: "Open" };
export const actionOf = (f: Pick<Finding, "fix_kind" | "check">, automatic: readonly string[] = []): FindingAction =>
  isSafe(f, automatic) ? { kind: "draft", label: "Fix" } : { kind: "open", label: "Open" };

/** The checks to draft for the ticked findings, each once. */
export const checksOf = (findings: Pick<Finding, "check">[]): string[] => [...new Set(findings.map((f) => f.check))];

/** The change against the last digest, in words, or nothing when there was none. */
export function trendWords(open: number, before: number | null | undefined): string | undefined {
  if (before === null || before === undefined) return undefined;
  const d = open - before;
  if (d === 0) return "Same as the last digest";
  return `${d > 0 ? "+" : "−"}${Math.abs(d).toLocaleString()} since the last digest`;
}

const day = (d: Date) => d.getDate();
const month = (d: Date) => d.toLocaleString("en-GB", { month: "short" });

/** A week's dates as "9–15 Nov", or "26 Oct–1 Nov" across a month. `to` is the next week's start. */
export function weekWords(from: string, to: string): string {
  const a = new Date(from);
  const b = new Date(new Date(to).getTime() - 24 * 3600 * 1000);
  if (Number.isNaN(a.getTime()) || Number.isNaN(b.getTime())) return "";
  return a.getMonth() === b.getMonth() ? `${day(a)}–${day(b)} ${month(b)}` : `${day(a)} ${month(a)}–${day(b)} ${month(b)}`;
}

/** The day a digest's week began, as its address names it (`2026-11-09`). */
export const digestId = (d: Pick<Digest, "from">): string => d.from.slice(0, 10);

/** A count with its noun: "1 finding", "6 findings". */
const counted = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString()} ${n === 1 ? one : many}`;

/** The digest's one opening sentence: how the week went, in plain words. */
export function headline(d: Pick<Digest, "open" | "open_before" | "new_count" | "cleared_count" | "live">): string {
  const lead =
    d.open_before === null || d.open_before === undefined
      ? `${counted(d.open, "finding")} open.`
      : d.open < d.open_before
        ? `A quieter week. Findings fell from ${d.open_before} to ${d.open}.`
        : d.open > d.open_before
          ? `A busier week. Findings rose from ${d.open_before} to ${d.open}.`
          : `A steady week. Findings held at ${d.open}.`;
  const moved = d.new_count === 0 && d.cleared_count === 0 ? "Nothing new was found and nothing was cleared." : `${counted(d.new_count, "new finding")}, ${d.cleared_count.toLocaleString()} cleared.`;
  const live = d.live === 0 ? "None needed you at once." : `${counted(d.live, "finding")} reached you live.`;
  return `${lead} ${moved} ${live}`;
}

/** One line of "What changed": a finding that's new this week or went away. */
export type Changed = { key: string; title: string; meta: string; status: "New" | "Cleared"; live: boolean };

/** What changed this week: the new findings, then the cleared ones. */
export function changedOf(d: Pick<Digest, "new" | "cleared">): Changed[] {
  const row = (f: Finding, status: Changed["status"]): Changed => ({ key: `${status}:${f.key}`, title: f.summary, meta: `${areaWord(f.area)} // ${f.check}`, status, live: f.live });
  return [...d.new.map((f) => row(f, "New")), ...d.cleared.map((f) => row(f, "Cleared"))];
}

/** How many more changed than the digest lists. */
export const unlisted = (d: Pick<Digest, "new" | "cleared" | "new_count" | "cleared_count">): number =>
  Math.max(0, d.new_count - d.new.length) + Math.max(0, d.cleared_count - d.cleared.length);

/** A time as "07:00 today", "07:00 yesterday" or "Monday 07:00", against `now`. */
export function whenWords(at: string, now: Date = new Date()): string {
  const t = new Date(at);
  if (Number.isNaN(t.getTime())) return "";
  const clock = t.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  const days = Math.round((new Date(t).setHours(0, 0, 0, 0) - new Date(now).setHours(0, 0, 0, 0)) / (24 * 3600 * 1000));
  if (days === 0) return `${clock} today`;
  if (days === -1) return `${clock} yesterday`;
  if (days === 1) return `${clock} tomorrow`;
  return `${t.toLocaleDateString("en-GB", { weekday: "long" })} ${clock}`;
}

/** The schedule line under the trend: when the last check ran and when the next digest goes out. */
export function scheduleWords(v: { last_lint: string | null; next_lint: string; next_digest: string }, now: Date = new Date()): string {
  const last = v.last_lint ? `Last check ${whenWords(v.last_lint, now)}.` : `First check ${whenWords(v.next_lint, now)}.`;
  return `${last} Next digest ${whenWords(v.next_digest, now)}.`;
}

/** The areas where nothing was found, as one sentence, or nothing when every area has a finding. */
export function quietWords(quiet: string[]): string | undefined {
  if (quiet.length === 0) return undefined;
  const words = quiet.map(areaWord);
  const list = words.length === 1 ? words[0] : `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}`;
  return `${list}: nothing found.`;
}
