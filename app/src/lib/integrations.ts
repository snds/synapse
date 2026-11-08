// The Integrations screen (Stage 4 item 16, D113, D206): one list per persona of every MCP server
// and CLI, and the workspace's externals (D108). The service builds the data; this names things
// and checks a change before it's asked for.
import type { PolicyState } from "./access-screens.ts";

export type IntegrationRow = {
  kind: "mcp" | "cli";
  name: string;
  service: string;
  identity: string;
  account: string | null;
  status: "ok" | "problem" | "unchecked";
  status_detail: string | null;
  tool_policy: string[];
  placed_in: string[];
  endpoint: string | null;
};
export type PersonaIntegrations = { class: string; rows: IntegrationRow[] };
/** One external, as the manager's `list` gives it: its pin, what this device has, and whether they match. */
export type External = { id: string; kind?: string; pinned?: unknown; installed?: unknown; state?: "ok" | "missing" | "drift"; [k: string]: unknown };
export type ExternalsState = {
  present: boolean;
  trusted: boolean;
  hash: string | null;
  list: { ok?: boolean; externals?: External[] | Record<string, External>; error?: string | null } | null;
  trust: string;
};
export type Integrations = {
  access: { policy: PolicyState; device: string | null; personas: PersonaIntegrations[]; not_on_this_device: string[] };
  externals: ExternalsState;
};
/** The manager's answer to a change: its plan and the pin it resolved. */
export type ExternalPlan = {
  ok: boolean;
  action: string;
  id: string;
  plan: { op: string; path?: string; detail?: string }[];
  plan_sha256?: string;
  pin?: Record<string, unknown> | null;
  applied?: boolean;
  warnings?: string[];
  error?: string | null;
  exit?: number;
};
export type Change = { action: "add" | "update" | "rollback" | "remove" | "install"; id: string; npm?: string; git?: string; ref?: string; to?: string; reason?: string; purpose?: string };

/** A persona's heading: its class in words. */
export function personaTitle(cls: string): string {
  if (cls === "personal") return "Personal";
  if (cls === "employer") return "Work (employer)";
  return cls.charAt(0).toUpperCase() + cls.slice(1);
}

/** What a row is, in a few words. */
export function rowWhat(r: IntegrationRow): string {
  if (r.kind === "cli") return r.name === "gh" ? "GitHub's CLI, through the gh stand-in" : "git pushes and pulls, through the credential helper";
  return `${r.service}'s MCP server, through the gateway`;
}

/** The externals, as a list, whichever shape the manager's `list` gave. */
export function externalsOf(s: ExternalsState): External[] {
  const e = s.list?.externals;
  if (!e) return [];
  if (Array.isArray(e)) return e;
  return Object.entries(e).map(([id, v]) => ({ ...v, id }));
}

const ID = /^[a-z0-9][a-z0-9-]{0,40}$/;
const NPM = /^(@[a-z0-9][a-z0-9._-]*\/)?[a-z0-9][a-z0-9._-]*(@[A-Za-z0-9._+\/-]+)?$/;
const GIT = /^https:\/\/[A-Za-z0-9.-]+(:\d+)?\/[A-Za-z0-9/._~-]+$/;

/** Why a change can't be asked for yet, or null when it can. The service checks again. */
export function changeProblem(c: Change): string | null {
  if (!ID.test(c.id)) return "The id is lowercase letters, digits and dashes.";
  if (c.action === "add") {
    if (!!c.npm === !!c.git) return "Give an npm name or a git URL, one of them.";
    if (c.npm && !NPM.test(c.npm)) return "That isn't an npm package name.";
    if (c.git && !GIT.test(c.git)) return "Give an https git URL, with no sign-in in it.";
  }
  if (c.action === "remove" && !c.reason?.trim()) return "Say why it's removed; the reason is kept.";
  return null;
}

/** The plan's steps, in a line each. */
/** A pin in words: a version or a short commit. */
export function pinWords(p: unknown): string {
  if (p == null) return "none";
  if (typeof p === "string") return /^[0-9a-f]{40}$/.test(p) ? p.slice(0, 12) : p;
  if (typeof p === "object") {
    const o = p as Record<string, unknown>;
    const v = o.version ?? o.commit ?? o.ref;
    if (typeof v === "string") return pinWords(v);
  }
  return JSON.stringify(p);
}

export const planLines = (p: ExternalPlan) => p.plan.map((s) => [s.op, s.path, s.detail].filter(Boolean).join(" · "));
