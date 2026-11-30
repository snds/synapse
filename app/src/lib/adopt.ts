// The adopt gate (Stage L item L2.4, plan 18 §4.3; screen SY-26). Adopting an item from a source
// opens the gate over wherever it was started (a source's tree, the listener's inbox, the chat).
// The gate lists every file the item would write, the checks (hidden text, the skill scan, the
// licence, where it lands, the pin), and anything that comes with it: each hook, MCP server and
// script is off until the person ticks it. One action, "Review changes", saves one proposal.
//
// These are the plain parts, so `npm test` checks them with no browser: the rows and words SY-26
// shows, and whether Adopt can be pressed. The engine is `sy_source::adopt`; the service's methods
// are `adopt_preview` and `adopt_propose`.
import { useSyncExternalStore } from "react";

/** What the person asks to adopt. */
export type AdoptAsk = { source: string; item: string; link?: boolean; place?: string | null };

export type FileWhat = "new" | "changed" | "same" | "removed" | "notice";

export type GateFile = {
  path: string;
  rel: string;
  what: FileWhat;
  lines: number;
  bytes: number;
  text?: string;
  binary?: boolean;
  tools?: string[];
};

export type HiddenKind = "invisible" | "bidi" | "tag" | "control" | "private-use" | "confusable";
export type Finding = { file: string; line: number; column: number; kind: HiddenKind; code: string; name: string; excerpt: string };
export type Comment = { file: string; line: number; text: string };
export type NoteKind = "network" | "shell" | "secret";
export type ScanNote = { file: string; line: number; kind: NoteKind; found: string };
export type ToolKind = "hook" | "mcp-server" | "script";
export type GateTool = { id: string; kind: ToolKind; file: string; name: string; detail: string[] };
export type Licence = { spdx: string; file?: string; class: "bundle" | "add-on" | "never"; warning?: string };

/** `adopt_preview`'s gate (`sy_source::adopt::Gate`). */
export type Gate = {
  source: string;
  item: string;
  kind: string;
  name: string;
  mode: "copy" | "link";
  update: boolean;
  place?: string;
  lands_as?: string;
  commit?: string;
  version?: string;
  hash: string;
  pinned?: string;
  files: GateFile[];
  hidden: Finding[];
  comments: Comment[];
  scan: ScanNote[];
  tools: GateTool[];
  licence: Licence;
  muted: boolean;
  blocked: string[];
};

/** `adopt_propose`'s answer: the saved proposal. */
export type Adopted = {
  proposal: { id: string; title: string; why: string; created: string; state: string; files: string[] };
  entry: { hash: string; path?: string; mode: "copy" | "link" };
};

/** The overline: `ADOPT // SKILL // OBRA/SUPERPOWERS`, in the words Unicron sets in caps. */
export function gateOverline(g: Gate): string {
  return `${g.update ? "Update" : "Adopt"} // ${g.kind.replace(/-/g, " ")} // ${g.source}`;
}

export function gateTitle(g: Gate): string {
  return `${g.update ? "Update" : "Adopt"} ${g.name}`;
}

/** The plain promise under the title. */
export function gatePromise(g: Gate): string {
  return g.mode === "link"
    ? "Nothing is copied. You review the change before it's saved, and it can be undone exactly."
    : "You review the change before it's saved, and it can be undone exactly.";
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** A file's WHAT cell: `New · 212 lines`, `Hook · needs your yes`. */
export function fileWhat(f: GateFile, tools: GateTool[]): string {
  const mine = tools.filter((t) => f.tools?.includes(t.id));
  if (mine.length) {
    const kind = mine[0].kind === "hook" ? "Hook" : mine[0].kind === "script" ? "Script" : "MCP server";
    return `${kind} · needs your yes`;
  }
  if (f.binary) return `${WHAT_WORD[f.what]} · not text`;
  if (f.what === "removed") return "Removed";
  return `${WHAT_WORD[f.what]} · ${plural(f.lines, "line")}`;
}

const WHAT_WORD: Record<FileWhat, string> = { new: "New", changed: "Changed", same: "Unchanged", removed: "Removed", notice: "Licence notice" };

/** `a3f9c21 · sha256 7c1e…94b2`. */
export function pinWords(g: Gate): string {
  const hex = g.hash.replace(/^sha256:/, "");
  const hash = hex.length >= 8 ? `sha256 ${hex.slice(0, 4)}…${hex.slice(-4)}` : g.hash;
  const at = g.commit ? g.commit.slice(0, 7) : g.version ? `version ${g.version}` : null;
  return at ? `${at} · ${hash}` : hash;
}

/** One row of the Checks table. `bad` rows are the ones that stop the gate or warn. */
export type CheckRow = { check: string; result: string; tone: "ok" | "warn" | "stop" };

export function checkRows(g: Gate): CheckRow[] {
  const rows: CheckRow[] = [];
  rows.push(
    g.hidden.length
      ? { check: "Hidden characters (invisible Unicode)", result: `Stopped · ${plural(g.hidden.length, "found", "found")}`, tone: "stop" }
      : { check: "Hidden characters (invisible Unicode)", result: "Passed · none found", tone: "ok" },
  );
  rows.push({ check: "Skill scan: network calls, secrets, shell", result: scanWords(g), tone: g.scan.some((n) => n.kind === "secret") ? "warn" : "ok" });
  rows.push({
    check: "Licence",
    result: g.licence.warning ? `${licenceName(g.licence.spdx)} · check it first` : `${licenceName(g.licence.spdx)} · fine to copy`,
    tone: g.licence.warning ? "warn" : "ok",
  });
  if (g.mode === "copy") {
    rows.push({ check: "Where it lands (your routing map)", result: g.place ? landsIn(g.place) : "—", tone: "ok" });
  } else {
    rows.push({ check: "Where it lands", result: g.muted ? "Read in place · source muted" : "Read in place", tone: g.muted ? "warn" : "ok" });
  }
  rows.push({ check: "Pinned to", result: pinWords(g), tone: "ok" });
  return rows;
}

/** The folder a copy lands in, as SY-26 shows it: `skills/engineering/`. */
export function landsIn(place: string): string {
  const i = place.lastIndexOf("/");
  return i > 0 ? `${place.slice(0, i)}/` : `${place}/`;
}

function licenceName(spdx: string): string {
  if (spdx === "NONE") return "No licence";
  if (spdx === "NOASSERTION") return "Unknown licence";
  return spdx;
}

/** `Passed · 1 shell call, in the hook`, or `Passed · nothing found`. */
export function scanWords(g: Gate): string {
  if (!g.scan.length) return "Passed · nothing found";
  const toolFiles = new Set(g.tools.map((t) => t.file));
  const by = new Map<NoteKind, ScanNote[]>();
  for (const n of g.scan) by.set(n.kind, [...(by.get(n.kind) ?? []), n]);
  const parts: string[] = [];
  for (const kind of ["shell", "network", "secret"] as NoteKind[]) {
    const ns = by.get(kind);
    if (!ns) continue;
    const word = kind === "shell" ? "shell call" : kind === "network" ? "network call" : "possible secret";
    const inTool = ns.every((n) => toolFiles.has(n.file));
    const tool = inTool ? g.tools.find((t) => t.file === ns[0].file) : undefined;
    parts.push(`${plural(ns.length, word)}${tool ? `, in the ${tool.kind === "mcp-server" ? "server" : tool.kind}` : ""}`);
  }
  const lead = by.has("secret") ? "Look" : "Passed";
  return `${lead} · ${parts.join(", ")}`;
}

/** A tool's checkbox label: `Run its hook: SessionStart: ./init.sh`. */
export function toolLabel(t: GateTool): string {
  const what = t.detail.length ? `: ${t.detail.join("; ")}` : "";
  switch (t.kind) {
    case "hook":
      return `Run its hook${what}`;
    case "mcp-server":
      return `Add its MCP server ${t.name}${what}`;
    case "script":
      return `Bring its script ${t.file}`;
  }
}

/** The line under the consent boxes when the item brings no MCP server. */
export function noServersLine(g: Gate): string | null {
  return g.tools.some((t) => t.kind === "mcp-server") ? null : `No MCP servers come with this ${g.kind.replace(/-/g, " ")}.`;
}

/** Why Adopt can't be pressed yet, or null when it can. */
export function adoptBlocked(g: Gate, yes: ReadonlySet<string>): string | null {
  if (g.blocked.length) return g.blocked[0];
  const waiting = g.tools.filter((t) => !yes.has(t.id));
  if (waiting.length) return `Tick ${waiting.length === 1 ? "what comes with it" : `all ${waiting.length} things that come with it`} to adopt, or cancel.`;
  return null;
}

/** The confirm button's label: it saves a proposal, so it says what comes next (Sean, canvas v66). */
export function adoptLabel(_g: Gate): string {
  return "Review changes";
}

// The gate is one layer for the whole app (the shell draws it); anything can open it.
let current: AdoptAsk | null = null;
const listeners = new Set<() => void>();
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

/** Opens the gate for an item, or closes it with null. */
export function openAdoptGate(ask: AdoptAsk | null): void {
  current = ask;
  listeners.forEach((l) => l());
}

/** The item the gate is open for. */
export function useAdoptAsk(): AdoptAsk | null {
  return useSyncExternalStore(subscribe, () => current, () => null);
}
