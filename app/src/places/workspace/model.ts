// The Workspace place's rules (Stage L item L3.10, SY-30 to SY-33): which kinds the tree shows,
// the words each state reads as, and how each table is ordered. Plain functions, no React and no
// engine call, so `npm test` runs them directly. State is always a word, never a colour alone
// (D271, and the design notes under each frame).
import type { Correction } from "../../generated/Correction.ts";
import type { DirectionStep } from "../../generated/DirectionStep.ts";
import type { DirectionsCheck } from "../../generated/DirectionsCheck.ts";
import type { FindingAsk } from "../../generated/FindingAsk.ts";
import type { IndexItem } from "../../generated/IndexItem.ts";
import type { ItemValidity } from "../../generated/ItemValidity.ts";
import type { KindCount } from "../../generated/KindCount.ts";
import type { ProjectChecks } from "../../generated/ProjectChecks.ts";
import type { ProjectFinding } from "../../generated/ProjectFinding.ts";
import type { StepFault } from "../../generated/StepFault.ts";
import type { SummaryFolder } from "../../generated/SummaryFolder.ts";
import type { SummaryRow } from "../../generated/SummaryRow.ts";
import type { SummaryState } from "../../generated/SummaryState.ts";
import type { WorkspaceStructure } from "../../generated/WorkspaceStructure.ts";

/** The four kinds SY-30 leads with, in its order, whatever they hold. */
export const MAIN_KINDS = ["skill", "knowledge", "framework", "tool"] as const;

const PLURAL: Record<string, string> = {
  skill: "Skills", knowledge: "Knowledge", framework: "Frameworks", tool: "Tools", rule: "Rules", harness: "Harnesses",
  reference: "References", plugin: "Plugins", "mcp-server": "MCP servers", hook: "Hooks", command: "Commands", agent: "Agents",
  baton: "Batons", "plan-item": "Plan items", project: "Projects", folder: "Folders",
};
const SINGULAR: Record<string, string> = {
  skill: "Skill", knowledge: "Note", framework: "Framework", tool: "Tool", rule: "Rule", harness: "Harness", reference: "Reference",
  plugin: "Plugin", "mcp-server": "MCP server", hook: "Hook", command: "Command", agent: "Agent", baton: "Baton",
  "plan-item": "Plan item", project: "Project", folder: "Folder",
};

/** A kind as the tree and the overline name it: "Skills", "MCP servers". */
export const kindLabel = (kind: string): string => PLURAL[kind] ?? kind;
/** One item of a kind, as a column head and a contradicts row say it: "Skill", "Note". */
export const kindOne = (kind: string): string => SINGULAR[kind] ?? kind;

/** One row of the kinds tree: a kind, or one of its folders one step in. */
export type TreeRow = { id: string; kind: string; folder?: string; label: string; count: number; level: 0 | 1 };

/**
 * The tree on SY-30's left: the four main kinds first, with their counts (zero included, since
 * "how much of each do I have" is the question), then any other kind that holds items. Knowledge
 * folders sit one step in under Knowledge.
 */
export function treeRows(s: Pick<WorkspaceStructure, "kinds" | "folders">): TreeRow[] {
  const count = (k: string) => s.kinds.find((c) => c.kind === k)?.items ?? 0;
  const kinds = [...MAIN_KINDS, ...s.kinds.map((c) => c.kind).filter((k) => !(MAIN_KINDS as readonly string[]).includes(k) && count(k) > 0)];
  const rows: TreeRow[] = [];
  for (const kind of kinds) {
    rows.push({ id: kind, kind, label: kindLabel(kind), count: count(kind), level: 0 });
    for (const f of s.folders.filter((f) => f.kind === kind)) {
      rows.push({ id: `${kind}:${f.folder}`, kind, folder: f.folder, label: f.label, count: f.items, level: 1 });
    }
  }
  return rows;
}

/** The kind on show: the address's, else the first main kind with items, else skills. */
export function shownKind(kinds: KindCount[], asked?: string): string {
  if (asked) return asked;
  return MAIN_KINDS.find((k) => kinds.some((c) => c.kind === k && c.items > 0)) ?? kinds[0]?.kind ?? "skill";
}

/** A summary's state as the tables say it. Another source's item isn't summarised. */
export function summaryWords(state: SummaryState | null | undefined): string {
  switch (state) {
    case "fresh": return "Current";
    case "stale": return "Out of date";
    case "missing": return "None yet";
    case "orphan": return "Item gone";
    default: return "Not summarised";
  }
}

/** Where an item came from, as the table says it: `obra/superpowers // v2`. */
export function cameFrom(item: Pick<IndexItem, "source" | "version">): string {
  return item.version ? `${item.source} · ${item.version}` : item.source;
}

/** A hash as people read it: the first seven of its hex, with no `sha256:`. */
export function shortHash(hash: string | null | undefined): string {
  if (!hash) return "none";
  return hash.replace(/^sha256:/, "").slice(0, 7);
}

/** An item's switch state in words: on, muted (seen, never live), off, or its lifecycle step. */
export function stateWords(item: Pick<IndexItem, "state" | "by">): string {
  if (item.state === "on") return "On";
  if (item.state === "muted") return "Muted";
  if (item.by === "parked") return "Parked";
  if (item.by === "archived") return "Archived";
  if (item.by === "deleted") return "Deleted";
  if (item.by === "quarantined") return "Quarantined";
  if (item.by === "removed") return "Removed";
  return item.by === "not-turned-on" ? "Not turned on" : "Off";
}

/** One step's hash as SY-31 says it: does the file still match what the direction recorded? */
export function stepFault(check: DirectionsCheck | undefined, item: string, step: DirectionStep): StepFault | null {
  const stale = check?.stale.find((d) => d.item === item);
  return stale?.steps.find((s) => s.path === step.path)?.fault ?? null;
}

export function stepWords(fault: StepFault | null, routed: boolean): string {
  if (fault === "changed") return "Changed · recheck";
  if (fault === "gone") return "Gone · recheck";
  return routed ? "Hash matches" : "Not routed yet";
}

/** How far a step reads, in words. */
export function depthWords(depth: DirectionStep["depth"]): string {
  return depth === "l0" ? "One line" : depth === "l1" ? "Overview" : "Whole file";
}

/** The total an agent reads for an item, from its steps. */
export const directionTokens = (steps: DirectionStep[]): number => steps.reduce((n, s) => n + (s.tokens ?? 0), 0);

/** A count of tokens as SY-31 writes it: "1,840 tokens". */
export const tokenWords = (n: number): string => `${n.toLocaleString("en-GB")} ${n === 1 ? "token" : "tokens"}`;

/** A day (`2026-10-02`) as people read it: "2 Oct 2026". */
export function dayWords(day: string): string {
  const d = new Date(`${day}T12:00:00`);
  return Number.isNaN(d.getTime()) ? day : d.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
}

/** The validity rows: from, until, and where it stands today. */
export function validityWords(v: ItemValidity): { from: string; until: string; status: string } {
  if (v.problem) return { from: "Doesn't read", until: "Doesn't read", status: v.problem };
  const status = v.status === "expired" ? "Expired" : v.status === "not-yet" ? "Not yet in force" : "In force";
  return { from: v.from ? dayWords(v.from) : "No start date", until: v.until ? dayWords(v.until) : "No end date", status };
}

/** A contradicts target as a row names it: the item's name, else the target's last part. */
export function targetName(target: string, item: Pick<IndexItem, "name"> | null): string {
  if (item) return item.name;
  const key = target.includes(":") ? target.slice(target.indexOf(":") + 1) : target;
  return key.split("/").filter(Boolean).pop() ?? target;
}

// ---- Summaries (SY-32) ----

const RANK: Record<SummaryState, number> = { stale: 0, orphan: 1, missing: 2, fresh: 3 };

/** The entries, out of date first (then orphans, then missing), each group by name; the folder's own row last. */
export function staleFirst(rows: SummaryRow[]): SummaryRow[] {
  return rows
    .filter((r) => r.item !== ".")
    .slice()
    .sort((a, b) => RANK[a.state] - RANK[b.state] || a.item.localeCompare(b.item))
    .concat(rows.filter((r) => r.item === "."));
}

/** How many entries need writing: the out-of-date and the missing ones (an orphan is dropped, not written). */
export const toRegenerate = (f: Pick<SummaryFolder, "stale" | "missing" | "orphan">): number => f.stale + f.missing;

/** What a Regenerate press changes, or that nothing would. */
export function regenerateWords(f: Pick<SummaryFolder, "stale" | "missing" | "orphan">): string {
  const n = toRegenerate(f);
  return n > 0 ? `Regenerate ${n}` : f.orphan > 0 ? "Drop the gone" : "Regenerate";
}

/** The newest written time in a folder, or none. */
export function lastWritten(rows: SummaryRow[]): string | null {
  return rows.map((r) => r.written).filter((w): w is string => !!w).sort().at(-1) ?? null;
}

/** The folders to pick from: those with entries, most out of date first, then by name. */
export function folderOrder(folders: SummaryFolder[]): SummaryFolder[] {
  return folders.slice().sort((a, b) => b.stale + b.missing - (a.stale + a.missing) || a.folder.localeCompare(b.folder));
}

/** The folder on show: the address's when it is still listed, else the first in order. */
export function shownFolder(folders: SummaryFolder[], asked?: string): SummaryFolder | undefined {
  return (asked && folders.find((f) => f.folder === asked)) || folderOrder(folders)[0];
}

/** One entry as it sits in the folder's `_summaries.json`. */
export function entryText(r: SummaryRow): string {
  if (r.state === "missing") return `· No entry for "${r.item}" yet.`;
  const entry = { item: r.item, l0: r.l0 ?? "", l1: r.l1 ?? "", source_hash: r.recorded_hash ?? "", ...(r.written ? { written: r.written } : {}) };
  return JSON.stringify(entry, null, 2);
}

/** What the person needs to know about one entry, in a sentence. */
export function entryWords(r: SummaryRow): string {
  switch (r.state) {
    case "stale": return `Its source changed since this was written (${shortHash(r.recorded_hash)} then, ${shortHash(r.current_hash)} now). The summary may miss what changed.`;
    case "missing": return "No summary yet. An agent reads the whole file until there is one.";
    case "orphan": return "The item it summarises is gone. Regenerating drops it.";
    default: return "It matches its source.";
  }
}

// ---- Projects (SY-33) ----

/** The four context checks SY-33 names, with the check ids that find each. */
export const CONTEXT_CHECKS: { label: string; checks: string[] }[] = [
  { label: "Baton size", checks: ["batons.size"] },
  { label: "Wrong layer", checks: ["projects.wrong-layer"] },
  { label: "Dead links", checks: ["links.resolve"] },
  { label: "Next action", checks: ["projects.next-action"] },
];

/** A project's name, as corrections scope it (`project:26-synapse`): its folder's last part. */
export const projectName = (folder: string): string => folder.split("/").filter(Boolean).pop() ?? folder;

/** The corrections told to one project, newest first. */
export function projectCorrections(list: Correction[], folder: string): Correction[] {
  const scope = `project:${projectName(folder)}`;
  return list.filter((c) => c.scope === scope).sort((a, b) => b.at.localeCompare(a.at));
}

/** One context check's row: what was found, and who settles it. */
export type CheckRow = { label: string; found: string; result: string };

function resultWords(f: ProjectFinding): string {
  return f.route === "ask" ? "Asks you" : "A correction fixes it";
}

/**
 * The context-check rows: the four named checks always, each with what was found or "Nothing
 * found", then a row for any other finding the project has.
 */
export function checkRows(p: ProjectChecks): CheckRow[] {
  const named = new Set(CONTEXT_CHECKS.flatMap((c) => c.checks));
  const rows: CheckRow[] = CONTEXT_CHECKS.map((c) => {
    const f = p.project.findings.find((x) => c.checks.includes(x.issue.check));
    if (f) return { label: c.label, found: f.issue.summary, result: resultWords(f) };
    return { label: c.label, found: "Nothing found.", result: "Pass" };
  });
  for (const f of p.project.findings.filter((x) => !named.has(x.issue.check))) {
    rows.push({ label: checkLabel(f.issue.check), found: f.issue.summary, result: resultWords(f) });
  }
  return rows;
}

const OTHER: Record<string, string> = {
  "projects.baton": "Baton", "projects.readme": "README", "projects.name": "Folder name", "projects.stray": "Loose file",
  "batons.index": "History links", "batons.template": "Live handoff", "coverage.accounted": "Untyped file",
};
/** A check's id as a row names it. */
export const checkLabel = (check: string): string => OTHER[check] ?? check;

/** The project list's line under the name: how many checks, and how many asks or fixes. */
export function projectLine(p: ProjectChecks, fixed: Correction[]): { mark: string; line: string } {
  const asks = p.asks.length;
  const fixes = fixed.filter((c) => c.state === "applied").length;
  const checks = CONTEXT_CHECKS.length;
  const mark = asks > 0 ? `${asks} ${asks === 1 ? "ask" : "asks"}` : p.project.findings.length > 0 ? `${p.project.findings.length} found` : "Clear";
  const line = `${checks} checks · ${fixes > 0 ? `${fixes} fixed` : p.project.findings.length === 0 ? "all pass" : `${p.project.findings.length} found`}`;
  return { mark, line };
}

/** The projects SY-33 lists: real project folders, those with asks first, then by folder. */
export function projectOrder(list: ProjectChecks[]): ProjectChecks[] {
  return list.filter((p) => p.project.project).slice().sort((a, b) => (b.asks.length > 0 ? 1 : 0) - (a.asks.length > 0 ? 1 : 0) || a.project.folder.localeCompare(b.project.folder));
}

/** The finding asks that belong to no one project: they wait in the Workspace entry (L3.9). */
export function looseAsks(list: ProjectChecks[]): FindingAsk[] {
  return list.flatMap((p) => p.asks).filter((a) => !a.project);
}

/** The needs-you title for a project's first ask: `Only you can decide // 26-synapse // 1 ask`. */
export function askTitle(folder: string, asks: number): string {
  return `Only you can decide · ${projectName(folder)} · ${asks} ${asks === 1 ? "ask" : "asks"}`;
}

/** When a correction's notice went out, as the changes table says it. */
export function noticeWords(c: Pick<Correction, "state" | "at">): string {
  if (c.state === "undone") return "Undone";
  const t = new Date(c.at);
  return Number.isNaN(t.getTime()) ? "Sent" : `Sent ${t.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}`;
}
