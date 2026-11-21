// The chat scoped to an item (Stage L item L1.3, plan 18 §3.1; SY-02, SY-03): what the panel is
// about, read from the address, and what a run through the agent bridge says, as the thread shows
// it. Plain functions, so `npm test` checks them with no browser.
import type { BridgeAccount } from "../generated/BridgeAccount.ts";
import type { BridgeKind } from "../generated/BridgeKind.ts";
import type { BridgeRun } from "../generated/BridgeRun.ts";
import type { BridgeScope } from "../generated/BridgeScope.ts";
import type { OverlapRecord } from "./combine.ts";

/** What the chat is about: the scope the bridge gets, and the words the panel's header shows. */
export type ChatScope = BridgeScope & {
  /** The header's title: "figma-use (skill)", or "This workspace". */
  title: string;
  /** The kind in one word ("skill", "note"), or null for the whole workspace. */
  kind: string | null;
  /** The key a conversation is kept under: one thread per scope. */
  key: string;
  /** A chat about an overlap's cluster (L2.8): its first message drafts the combined item. */
  overlap?: OverlapRecord;
  /** Words put in the composer for the person to send (a harness gate's Fix, L4.5). Never sent by itself. */
  prompt?: string;
};

const WHOLE: ChatScope = { item: null, label: null, title: "This workspace", kind: null, key: "workspace" };

/** The name an item goes by: a skill's folder, or a file's name without `.md`. */
export function itemName(path: string): string {
  const parts = path.replace(/\/+$/, "").split("/");
  const last = parts[parts.length - 1] ?? path;
  // A folder's own file names the folder: a skill, a project.
  if (/^(SKILL|SESSION-STATE|README)\.md$/i.test(last) && parts.length > 1) return parts[parts.length - 2];
  return last.replace(/\.md$/i, "");
}

/** A plain path inside the workspace, as the bridge accepts it (no root, no `..`, one line). */
export function isItemPath(s: string): boolean {
  return s.length > 0 && !s.startsWith("/") && !/^[a-z]:/i.test(s) && !s.split("/").includes("..") && !/[\r\n]/.test(s);
}

function scopeOf(item: string, kind: string): ChatScope {
  if (!isItemPath(item)) return WHOLE;
  return { item, label: `this ${kind}`, title: `${itemName(item)} (${kind})`, kind, key: `item:${item}` };
}

/** The peeks whose id is a workspace path, and the kind each is called in the chat. */
const PEEK_KINDS: Record<string, string> = { skill: "skill", file: "file", node: "item" };

/**
 * What the chat is scoped to on the screen the address shows (SY-02): the item the screen has
 * open, or the whole workspace. A peek over the place wins, since it is what the person looked at
 * last.
 */
export function scopeFor(pathname: string, search: Record<string, unknown>): ChatScope {
  const str = (k: string) => (typeof search[k] === "string" ? (search[k] as string) : undefined);
  const peek = str("peek");
  if (peek) {
    const at = peek.indexOf(":");
    const kind = PEEK_KINDS[peek.slice(0, at)];
    const id = peek.slice(at + 1);
    if (at > 0 && kind && isItemPath(id)) return scopeOf(id, kind);
  }
  const path = pathname.replace(/\/+$/, "") || "/";
  const pick: [string, string, string][] = [
    ["/skill", "path", "skill"],
    ["/skills", "skill", "skill"],
    ["/library", "file", "note"],
    ["/graph", "node", "item"],
    ["/projects", "project", "project"],
    ["/merge", "path", "folder"],
    // The Workspace place (L3.10): an item's page, and a project on its Projects view.
    ["/workspace", "item", "item"],
    ["/workspace", "project", "project"],
  ];
  for (const [place, key, kind] of pick) {
    const v = str(key);
    if (path === place && v) return scopeOf(v, kind);
  }
  return WHOLE;
}

/** The bridge's scope for a chat: only the item and the label travel. */
export const bridgeScope = (s: ChatScope): BridgeScope => ({ item: s.item, label: s.label });

/** The agent apps the chat can start a run with: the bridge runs every one but a plain MCP client. */
export const runs = (kind: BridgeKind): boolean => kind !== "mcp-client";

/** The account the chat uses: the first connected one the bridge can run. */
export function chatAccount(accounts: BridgeAccount[]): BridgeAccount | null {
  return accounts.find((a) => runs(a.kind)) ?? null;
}

const KIND_LABEL: Record<BridgeKind, string> = {
  "claude-code": "Claude Code",
  "agent-sdk": "Agent SDK",
  codex: "Codex",
  "cursor-cli": "Cursor CLI",
  "gemini-cli": "Gemini CLI",
  "copilot-cli": "Copilot CLI",
  ollama: "Ollama",
  "mcp-client": "MCP client",
};

/** The agent's name in a message's meta ("Claude Code // 10:42"). */
export const agentLabel = (kind: BridgeKind): string => KIND_LABEL[kind];

/** A moment as a message's meta writes it: the clock, to the minute ("10:42"). */
export function clock(at: string | number | Date): string {
  const d = new Date(at);
  if (Number.isNaN(d.getTime())) return "";
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** What a run says, as the thread shows its reply. */
export type Reply = {
  /** The reply's text so far: the answer when it gave one, or what it wrote while running. */
  text: string;
  state: "streaming" | "done" | "error";
  /** While streaming: "waiting", "reading", "writing". */
  phase: string | null;
  /** Why it failed, in the bridge's words. */
  error: string | null;
  /** How it ended, when not with an answer: "stopped". */
  ended: string | null;
  /** The tools it used, in order, each once. */
  tools: string[];
  /** It used a tool that saves a proposal. */
  proposed: boolean;
};

/** The tools whose use leaves a proposal for review. */
export const PROPOSING = ["propose_change", "propose_retire"];

/** A tool's name as the bridge reports it: `mcp__sy__read` and `read` are the same tool. */
export const toolName = (name: string): string => name.replace(/^mcp__sy__/, "");

export function replyOf(run: BridgeRun): Reply {
  const texts: string[] = [];
  const tools: string[] = [];
  let failed: string | null = null;
  for (const e of run.events) {
    if (e.kind === "text") texts.push(e.text);
    else if (e.kind === "tool") {
      const t = toolName(e.name);
      if (!tools.includes(t)) tools.push(t);
    } else if (e.kind === "failed") failed = e.why;
  }
  const last = run.events[run.events.length - 1];
  const text = (run.answer ?? texts.join("\n\n")).trim();
  const proposed = tools.some((t) => PROPOSING.includes(t));
  if (run.state === "running") {
    const phase = !last || last.kind === "started" ? "waiting" : last.kind === "tool" ? "reading" : "writing";
    return { text, state: "streaming", phase, error: null, ended: null, tools, proposed };
  }
  if (run.state === "failed") return { text, state: "error", phase: null, error: failed ?? "The agent gave no answer.", ended: null, tools, proposed };
  return { text, state: "done", phase: null, error: null, ended: run.state === "stopped" ? "stopped" : null, tools, proposed };
}

/** A saved proposal, as much of it as the chat needs. */
export type ProposalRef = { id: string; title: string; created: string; files: string[]; state: string };

/**
 * The proposals a run left (SY-02's card): saved while it ran, by a run that used a proposing
 * tool. The bridge's events carry tool names only, so a run's proposals are told by their time.
 */
export function proposalsOf(run: BridgeRun, proposals: ProposalRef[], now = Date.now()): ProposalRef[] {
  if (!replyOf(run).proposed) return [];
  const from = new Date(run.started).getTime() - 1000;
  const to = run.ended ? new Date(run.ended).getTime() + 1000 : now;
  return proposals.filter((p) => {
    const at = new Date(p.created).getTime();
    return p.state === "proposed" && at >= from && at <= to;
  });
}

/** A proposal card's meta: "Proposal // 1 file // nothing written yet". */
export function proposalMeta(p: ProposalRef): string {
  const n = p.files.length;
  return `Proposal // ${n} ${n === 1 ? "file" : "files"} // nothing written yet`;
}

/** The composer's placeholder: "Ask about figma-use…", or "Ask about this workspace…". */
export function askPlaceholder(s: ChatScope): string {
  return s.item ? `Ask about ${itemName(s.item)}…` : "Ask about this workspace…";
}
