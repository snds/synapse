// The Coordination place's words (SY-60 to SY-64), from the service's answers. Plain functions, no
// React, so `npm test` runs them. The UI shows state and actions, not reasons (D271): each row is a
// word, a time or a count; the one reason on screen is the score's own deciding factor.
import type { CoordClaim } from "../../generated/CoordClaim.ts";
import type { CoordPause } from "../../generated/CoordPause.ts";
import type { CoordSession } from "../../generated/CoordSession.ts";
import type { FamilyEdge } from "../../generated/FamilyEdge.ts";
import type { FamilyHow } from "../../generated/FamilyHow.ts";
import type { FamilyNode } from "../../generated/FamilyNode.ts";

const APPS: Record<string, string> = {
  "claude-code": "Claude Code",
  codex: "Codex",
  cursor: "Cursor",
  "gemini-cli": "Gemini CLI",
  windsurf: "Windsurf",
  cli: "Terminal",
};

/** An app's name from its surface id: `claude-code` → Claude Code. */
export function appName(surface: string | null | undefined): string {
  if (!surface) return "Another place";
  return APPS[surface] ?? surface.split(/[-_]/).map((w) => (w ? w[0].toUpperCase() + w.slice(1) : w)).join(" ");
}

/** A machine's name, as a person calls it, else its id. */
export const machineName = (name: string | null | undefined, device: string) => name || device;

/** `Enforced` or `Advised`: whether Synapse can stop the app's writes (D239, D266). */
export const controlWord = (control: string) => (control === "enforced" ? "Enforced" : "Advised");

/** A session's state as one word or two. */
export function stateWord(s: Pick<CoordSession, "state" | "idle_s">): string {
  switch (s.state) {
    case "working":
      return "Working";
    case "paused":
      return "Write paused";
    case "idle":
      return `Idle ${Math.max(1, Math.round((s.idle_s ?? 0) / 60))} min`;
    default:
      return "Live";
  }
}

/** What a session is working on: `26-synapse · building the tray popover`. */
export const workingOn = (s: Pick<CoordSession, "project" | "title">) => (s.title ? `${s.project} · ${s.title}` : s.project);

/** `1 claim`, `3 claims`. */
export const claimsWord = (n: number) => `${n} claim${n === 1 ? "" : "s"}`;

/** A time of day from seconds since 1970, in the person's own clock: `10:48`. */
export function clock(at: number): string {
  const d = new Date(at * 1000);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** Seconds left, as a plain duration: `18 min`, `1 h 05 min`, `under a minute`. */
export function left(s: number | null | undefined): string {
  if (s === null || s === undefined) return "While it runs";
  if (s < 60) return "Under a minute";
  const m = Math.round(s / 60);
  if (m < 60) return `${m} min`;
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min`;
}

/** The end time of a hold that has `s` seconds left: `11:30`. */
export const until = (s: number | null | undefined, now = Date.now() / 1000) => (s === null || s === undefined ? null : clock(now + s));

/** The paused write's sentence for the Needs You block on SY-60. */
export function pauseSentence(p: CoordPause, now = Date.now() / 1000): string {
  const who = appName(p.surface);
  const holder = appName(p.holder_surface);
  const end = until(p.held_s, now);
  const claimed = end ? `${holder} has claimed until ${end}` : `${holder} carries on with`;
  const after = `${who} was ${p.control === "enforced" ? "stopped" : "warned"}, and git will block its commit to that file until you decide.`;
  return `${who} tried to edit ${p.path}, which ${claimed}. ${after}`;
}

/** The claims table's kinds, as filter chips and as the Kind column says them. */
export const KINDS = ["skill", "baton", "file", "plan-item", "branch"] as const;
export type KindFilter = (typeof KINDS)[number];

const KIND_WORDS: Record<string, string> = {
  skill: "Skill",
  rule: "Rule",
  harness: "Harness",
  baton: "Baton",
  file: "File",
  files: "Files",
  "plan-item": "Plan item",
  branch: "Branch",
  main: "Main branch",
  note: "Note",
};

export const kindWord = (k: string) => KIND_WORDS[k] ?? k[0].toUpperCase() + k.slice(1);

/** Which filter chip a row's kind falls under. Files and a file are one chip. */
export function kindGroup(k: string): KindFilter | "other" {
  if (k === "files" || k === "file") return "file";
  if (k === "main") return "branch";
  return (KINDS as readonly string[]).includes(k) ? (k as KindFilter) : "other";
}

export const KIND_CHIPS: Record<KindFilter, string> = { skill: "Skills", baton: "Batons", file: "Files", "plan-item": "Plan items", branch: "Branches" };

/** The item as the table names it: a baton by its project, the rest as written. */
export function itemWords(c: Pick<CoordClaim, "item" | "kind" | "project">): string {
  if (c.kind === "baton") return `${c.project} baton`;
  if (c.kind === "files") return `${c.item} in ${c.project}`;
  return c.item;
}

/** Who may write: `Only holder` or `Shared`. */
export const writeWord = (w: string) => (w === "shared" ? "Shared" : "Only holder");

/** A claim's state word: `Held`, `Contested`, `Codex waiting`, `Ending soon`. */
export function claimState(c: Pick<CoordClaim, "state" | "waiting" | "left_s">): string {
  if (c.state === "contested") return "Contested";
  if (c.state === "waiting") return `${appName(c.waiting)} waiting`;
  if (c.left_s !== null && c.left_s < 5 * 60) return "Ending soon";
  return "Held";
}

/** Rows for one filter chip. */
export const filtered = (rows: CoordClaim[], kind: KindFilter | undefined) => (kind ? rows.filter((r) => kindGroup(r.kind) === kind) : rows);

/** Each chip's count. */
export function kindCounts(rows: CoordClaim[]): Record<KindFilter | "all", number> {
  const out = { all: rows.length, skill: 0, baton: 0, file: 0, "plan-item": 0, branch: 0 } as Record<KindFilter | "all", number>;
  for (const r of rows) {
    const g = kindGroup(r.kind);
    if (g !== "other") out[g] += 1;
  }
  return out;
}

/** The score's factors, in the order the hub weighs them, with the label a person reads. */
export const FACTOR_LABELS: Record<string, string> = {
  word: "Put first by you",
  attended: "Someone is there",
  critical: "Work waiting on it",
  goal: "In the current goal",
  done: "Close to done",
  risk: "Work not yet saved here",
  unreachable: "Can Synapse stop its writes?",
  first: "Claimed this file first",
};

/** How a session began, as the tree's head line says it. */
export const HOW: Record<FamilyHow, string> = { started: "Started", forked: "Forked", "side-chat": "Side chat", "took-over": "Took over" };

/** The tree's node state, in words. */
export const NODE_STATE: Record<string, string> = { live: "Live", waiting: "Waiting", ended: "Ended", elsewhere: "On another machine" };

/** An edge's label: `Handoff · baton …`, `Fork · branch codex/x`, `Handoff, not sent yet · …`. */
export function edgeWords(e: FamilyEdge): string {
  const how = e.how === "took-over" ? (e.pending ? "Handoff, not taken yet" : "Handoff") : e.how === "forked" ? "Fork" : e.how === "side-chat" ? "Side chat" : "Started";
  return e.via ? `${how} · ${e.via}` : how;
}

/** The tree's layout: each node's row (its depth) and column, parents above children. */
export function layoutTree(nodes: FamilyNode[], edges: FamilyEdge[]): Map<string, { row: number; col: number }> {
  const parent = new Map<string, string>();
  for (const e of edges) if (e.to) parent.set(e.to, e.from);
  const ids = nodes.map((n) => n.member.session);
  const depth = (id: string, seen = new Set<string>()): number => {
    const p = parent.get(id);
    if (!p || seen.has(p) || !ids.includes(p)) return 0;
    seen.add(id);
    return depth(p, seen) + 1;
  };
  const out = new Map<string, { row: number; col: number }>();
  const used = new Map<number, number>();
  for (const id of ids) {
    const row = depth(id);
    const col = used.get(row) ?? 0;
    used.set(row, col + 1);
    out.set(id, { row, col });
  }
  return out;
}
