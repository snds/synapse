// Import through the holding area (Stage L item L6.9, plan 18 §7.4; screens SY-100 to SY-104). A
// long-grown workspace comes in as a read-only snapshot: every item is sorted live, dead or unsure
// from evidence (the route log, the change ledger, git, links), live items move into the
// workspace in batches through the adopt gate, and dead ones stay in the holding area, archived.
//
// These are the plain parts, so `npm test` checks them with no browser: the words each screen
// shows and the counts it adds up. The engine is `sy_plan::holding`; the service's methods are
// `holding_look`, `holding_start`, `holding_get`, `holding_overrule`, `holding_layout`,
// `holding_connect`, `holding_preview` and `holding_promote`.
import type { Gate } from "./adopt.ts";
import { counted } from "./remedy.ts";

export type Verdict = "live" | "dead" | "unsure";
export type Sure = "sure" | "fairly-sure" | "unsure";

/** `holding_look`: SY-100's quick look, read only. */
export type Look = {
  folder: string;
  files: number;
  folders: number;
  bytes: number;
  git: { remote?: string | null; branch?: string | null; head?: string | null; dirty: boolean } | null;
  apps: string[];
  contract: string[];
  dialect: string;
};

export type Info = {
  id: string;
  source: string;
  snapshot: string;
  created: string;
  commit?: string;
  deep_tokens: number;
  deep_files: number;
  chosen: Record<string, string>;
};

export type Evidence = {
  loads: { recent: number; total: number; last?: string; apps?: string[] };
  changed?: string;
  ledger?: [string, string];
  retired?: string;
  named_by?: string[];
  linked_from?: string[];
  why: string[];
  lines: [string, string][];
};

export type Sorted = { path: string; kind: string; name: string; hash: string; verdict: Verdict; headline: string; evidence: Evidence };

export type Sort = {
  dialect: string;
  items: Sorted[];
  live: number;
  dead: number;
  unsure: number;
  route_log_from?: string;
  route_log_covers: boolean;
  history: boolean;
};

export type FolderMap = { folder: string; kind?: string; sure: Sure; why: string; files: number; chosen?: boolean };
export type LayoutMap = { dialect: string; folders: FolderMap[]; files: number; accounted: number; own_dialect?: unknown };

export type Placed = { item: string; name: string; kind: string; place: string; held?: string };
export type Batch = { n: number; title: string; items: Placed[] };

/** `holding_get`. */
export type Holding = {
  info: Info;
  sort: Sort;
  archived: { path: string; pin: string; day: string; why: string[] }[];
  layout: LayoutMap;
  batches: Batch[];
  connected: boolean;
  promoted: string[];
  originals_unchanged: boolean | null;
};

/** `holding_preview`: each item's gate, held back or going in, and the batch's digest. */
export type PreviewRow = { item: string; place: string; name?: string; held?: string; gate?: Gate };
export type Preview = {
  batch: Batch;
  items: PreviewRow[];
  digest: string;
  promoting: number;
  routing: { folder: string; lands_as: string; items: number }[];
};

/** The four steps, as the stepper and the overline name them. */
export const STEPS = ["Pick", "Scan", "Sort and promote", "Map layout"] as const;
export type StepName = "pick" | "scan" | "sort" | "promote" | "map";

/** Which of the four steps a screen is (Sort and Promote share the third). */
export function stepIndex(s: StepName): number {
  return { pick: 0, scan: 1, sort: 2, promote: 2, map: 3 }[s];
}

/** `IMPORT // STEP 3 OF 4 // HOLDING AREA`, in the words Unicron sets in caps. */
export function overline(s: StepName): string {
  const tail = s === "sort" ? " · Holding area" : s === "promote" ? " · Promote" : "";
  return `Import · Step ${stepIndex(s) + 1} of 4${tail}`;
}

export const VERDICT_WORDS: Record<Verdict, string> = { live: "Live", dead: "Dead", unsure: "Unsure" };
export const SURE_WORDS: Record<Sure, string> = { sure: "Sure", "fairly-sure": "Fairly sure", unsure: "Unsure" };

/** A kind as the screens write it: `skill` → `Skill`, `mcp-server` → `Mcp server`. */
export function kindWord(kind: string): string {
  const w = kind.replace(/-/g, " ");
  return w.charAt(0).toUpperCase() + w.slice(1);
}

/** The node types a folder can map to, as SY-104 writes them. */
export const KIND_WORDS: Record<string, string> = {
  skill: "Skills",
  knowledge: "Knowledge",
  framework: "Frameworks",
  tool: "Tools",
  project: "Projects",
  context: "Context",
  reference: "References",
  archive: "Archive",
  adapter: "Agent app settings",
  "app-config": "App settings",
  data: "Data",
  note: "Notes",
};

export function folderKind(f: FolderMap): string {
  return f.kind ? KIND_WORDS[f.kind] ?? kindWord(f.kind) : "Not mapped yet";
}

/** A row's meta line: `Skill // loaded 41 times in 90 days`. */
export function itemMeta(i: Sorted): string {
  const h = i.headline ? i.headline.charAt(0).toLowerCase() + i.headline.slice(1) : "";
  return h ? `${kindWord(i.kind)} · ${h}` : kindWord(i.kind);
}

export type VerdictFilter = "all" | Verdict;

export function filterItems(items: Sorted[], f: VerdictFilter): Sorted[] {
  return f === "all" ? items : items.filter((i) => i.verdict === f);
}

/** SY-102's footer: `1,412 items · nothing has moved · originals unchanged (fingerprints match)`. */
export function holdingFooter(h: Pick<Holding, "sort" | "promoted" | "originals_unchanged">): string {
  const n = counted(h.sort.items.length, "item");
  const moved = h.promoted.length === 0 ? "nothing has moved" : `${h.promoted.length.toLocaleString("en-US")} promoted`;
  const orig =
    h.originals_unchanged === true
      ? "originals unchanged (fingerprints match)"
      : h.originals_unchanged === false
        ? "the original folder changed since the scan"
        : "originals never touched";
  return `${n} · ${moved} · ${orig}`;
}

/** The batch's state word: Promoted, Previewing or Waiting. */
export function batchState(b: Batch, promoted: readonly string[], open: boolean): "Promoted" | "Previewing" | "Waiting" {
  const live = b.items.filter((i) => !i.held);
  if (live.length > 0 && live.every((i) => promoted.includes(i.item))) return "Promoted";
  return open ? "Previewing" : "Waiting";
}

/** A batch row's meta: `24 items // figma-use, ds-advisor…`. */
export function batchMeta(b: Batch): string {
  const names = b.items.slice(0, 2).map((i) => i.name);
  const more = b.items.length > 2 ? "…" : "";
  return `${b.items.length} item${b.items.length === 1 ? "" : "s"} · ${names.join(", ")}${more}`;
}

/** Which rows of a previewed batch can go in, and which tools still wait for a yes. */
export function promotable(rows: PreviewRow[], hold: ReadonlySet<string>): { going: PreviewRow[]; tools: { id: string; label: string; item: string }[] } {
  const going = rows.filter((r) => !r.held && !hold.has(r.item));
  const tools = going.flatMap((r) => (r.gate?.tools ?? []).map((t) => ({ id: t.id, label: `${t.kind === "mcp-server" ? "MCP server" : t.kind === "hook" ? "Hook" : "Script"} ${t.name}`, item: r.item })));
  return { going, tools };
}

/** The primary button: `Promote 23 items`. */
export function promoteLabel(n: number): string {
  return `Promote ${n} item${n === 1 ? "" : "s"}`;
}

/** SY-103's diff: what the batch adds, folder by folder. */
export function routingLines(p: Pick<Preview, "routing">): { kind: "added" | "context"; text: string }[] {
  return p.routing.map((r) => ({ kind: "added" as const, text: `${r.folder}/: ${r.items} ${r.lands_as === "not typed" ? "items, not typed by your routing map" : `${r.lands_as} item${r.items === 1 ? "" : "s"}`}` }));
}

/** SY-104's footer: `8 of 9 folders mapped · nothing lost against the original index (1,412 of 1,412)`. */
export function mapFooter(m: LayoutMap): string {
  const mapped = m.folders.filter((f) => f.kind).length;
  const lost = m.files - m.accounted;
  const index = lost === 0 ? `nothing lost against the original index (${m.accounted.toLocaleString("en-US")} of ${m.files.toLocaleString("en-US")})` : `${counted(lost, "file has", "files have")} no kind yet`;
  return `${mapped} of ${counted(m.folders.length, "folder")} mapped · ${index}`;
}

/** The one folder SY-104 asks about: the first that isn't mapped, by most files. */
export function folderToAsk(m: LayoutMap): FolderMap | undefined {
  return [...m.folders].filter((f) => !f.kind && f.folder !== "(top level)").sort((a, b) => b.files - a.files)[0];
}

/** Bytes as SY-100 writes them: `38 MB`. */
export function size(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
  if (bytes >= 1024 ** 2) return `${Math.round(bytes / 1024 ** 2)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} bytes`;
}

/** SY-100's git line: `snds/workspace · main @ ae77f599 · no unsaved changes`. */
export function gitLine(l: Look): string {
  if (!l.git) return "Not a git repository";
  const remote = (l.git.remote ?? "").replace(/^.*github\.com[:/]/, "").replace(/\.git$/, "");
  const parts = [remote || "local only", `${l.git.branch ?? "?"} @ ${l.git.head ?? "?"}`, l.git.dirty ? "unsaved changes are left out" : "no unsaved changes"];
  return parts.join(" · ");
}

/** SY-100's hint under the folder: `Agent workspace: has AGENTS.md and CLAUDE.md`. */
export function lookHint(l: Look): string {
  if (l.contract.length === 0) return `No AGENTS.md: read as a ${l.dialect} folder`;
  return `Agent workspace: has ${l.contract.join(" and ")}`;
}
