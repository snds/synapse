// The agent bridge in a plain browser (L1.3, SY-02): one connected account, and runs that answer
// as a real one does, in steps over a few seconds. A question about an item reads its directions,
// then answers, and a question that asks for a change also leaves a proposal, so the chat's card
// can be tried. Each call is noted for `syDev.calls()` by the sample's own entry point.
import type { BridgeAccount } from "../generated/BridgeAccount.ts";
import type { BridgeEvent } from "../generated/BridgeEvent.ts";
import type { BridgeRun } from "../generated/BridgeRun.ts";
import type { BridgeScope } from "../generated/BridgeScope.ts";
import type { SavedProposal } from "../lib/engine.ts";
import type { CombineResult, OverlapRecord } from "../lib/combine.ts";

const ACCOUNT: BridgeAccount = {
  id: "claude-code@personal", kind: "claude-code", program: null, command: [], folder: "~/.claude-personal",
  identity: null, model: null, endpoint: null, signed_in_as: "sean@example.com · max plan",
};

type Planned = { run: BridgeRun; at: number; proposes: boolean; overlap?: OverlapRecord };
const runs = new Map<string, Planned>();
let counter = 0;

/** The words a change asks for: a run whose prompt has one leaves a proposal. */
const CHANGE = /\b(make|change|add|mute|fix|draft|write|rename|retire|move)\b/i;

const name = (item: string | null) => (item ? (item.split("/").filter(Boolean).slice(-2).find((p) => !/\.md$/i.test(p)) ?? item) : "this workspace");

function answer(scope: BridgeScope, proposes: boolean): string {
  const n = name(scope.item);
  const first = scope.item
    ? `I read ${n}'s directions first, then the file itself. It does one job, and nothing else in the workspace loads it twice.`
    : "I read the workspace's rules first. Everything checks out, and nothing waits on you.";
  return proposes ? `${first}\n\nI've drafted the change as a proposal. Nothing is written until you approve it.` : first;
}

/** Where a sample run stands `ms` after it started. */
function step(p: Planned, now: number, proposals: SavedProposal[]): BridgeRun {
  const ms = now - p.at;
  const r = p.run;
  if (r.state === "stopped") return r;
  const events: BridgeEvent[] = [{ kind: "started", session: "sample", tools: ["mcp__sy__read", "mcp__sy__directions"] }];
  if (ms > 600) events.push({ kind: "tool", name: "mcp__sy__directions" });
  if (ms > 1200) events.push({ kind: "tool", name: "mcp__sy__read" });
  if (p.proposes && ms > 1800) events.push({ kind: "tool", name: "mcp__sy__propose_change" });
  const text = p.overlap ? combineAnswer(p.overlap) : answer(r.scope, p.proposes);
  if (ms > 2200) events.push({ kind: "text", text });
  if (ms <= 3000) return { ...r, events };
  if (r.state === "running") {
    if (p.proposes) {
      const n = name(r.scope.item);
      proposals.push({
        id: `9${String(++counter).padStart(2, "0")}-chat-${n}`, title: `Tidy ${n}'s description`, why: "Asked in the chat (proposed by claude-code through Synapse's MCP tools)",
        created: new Date(p.at + 1900).toISOString(), state: "proposed", files: [r.scope.item ?? "AGENTS.md"], written: [],
      });
    }
    p.run = { ...r, state: "done", ended: new Date(p.at + 3000).toISOString(), events: [...events, { kind: "done", answer: text, cost_usd: 0.02, tokens: 1840 }], answer: text };
  }
  return p.run;
}

/** Answers the `bridge_*` methods the chat uses; anything else is left to the rest of the sample. */
export function chatApi(method: string, p: Record<string, unknown>, proposals: SavedProposal[]): unknown {
  switch (method) {
    case "bridge_agents":
      return { kinds: [], accounts: [ACCOUNT], sy_beside: true };
    case "bridge_start": {
      const at = Date.now();
      const scope = (p.scope ?? { item: null, label: null }) as BridgeScope;
      const prompt = String(p.prompt ?? "");
      const id = `sample-${at}-${runs.size}`;
      const run: BridgeRun = { id, account: ACCOUNT.id, kind: ACCOUNT.kind, scope, state: "running", started: new Date(at).toISOString(), ended: null, events: [], answer: null };
      runs.set(id, { run, at, proposes: CHANGE.test(prompt) });
      return run;
    }
    case "bridge_run": {
      const planned = runs.get(String(p.id));
      if (!planned) throw new Error(`no run ${String(p.id)}`);
      return step(planned, Date.now(), proposals);
    }
    // Combine through chat (L2.8): the sample drafts from the cluster's first two items.
    case "overlap_combine_start": {
      const at = Date.now();
      const overlap = p.overlap as OverlapRecord;
      const id = `sample-${at}-${runs.size}`;
      const scope: BridgeScope = { item: null, label: `overlap ${overlap.id}` };
      const run: BridgeRun = { id, account: ACCOUNT.id, kind: ACCOUNT.kind, scope, state: "running", started: new Date(at).toISOString(), ended: null, events: [], answer: null };
      runs.set(id, { run, at, proposes: false, overlap });
      return { run, target: target(overlap) };
    }
    case "overlap_combine_finish": {
      const planned = runs.get(String(p.run));
      if (!planned?.overlap) throw new Error(`run ${String(p.run)} isn't a combine this service started`);
      if (planned.run.state !== "done") throw new Error("The agent is still drafting.");
      return combineResult(planned.overlap, proposals);
    }
    case "bridge_runs":
      return [...runs.values()].map((r) => step(r, Date.now(), proposals)).reverse();
    case "bridge_stop": {
      const planned = runs.get(String(p.id));
      if (!planned || planned.run.state !== "running") return false;
      planned.run = { ...planned.run, state: "stopped", ended: new Date().toISOString() };
      return true;
    }
    default:
      return undefined;
  }
}

const itemName = (o: OverlapRecord, i: number) => {
  const item = o.members[i]?.item;
  return item?.name ?? item?.path.split("/").pop() ?? "item";
};

function target(o: OverlapRecord) {
  const first = o.members[0]?.item.path ?? "skills/item";
  return { key: `${first}-combined`, file: `${first}-combined/SKILL.md`, kind: "skill" };
}

const SAMPLE_LINES = (o: OverlapRecord) => [
  { text: "---", from: [] },
  { text: `name: ${itemName(o, 0)}`, from: [0] },
  { text: "---", from: [] },
  { text: `# ${itemName(o, 0)}`, from: [0] },
  { text: "", from: [] },
  { text: "Read the file's pages and components before changing anything.", from: [0] },
  { text: "Check the component set first, and reuse a library component over a new one.", from: [1] },
  { text: "Say what changed when you finish.", from: [] },
];

function combineAnswer(o: OverlapRecord): string {
  const draft = SAMPLE_LINES(o).map((l) => l.text).join("\n");
  return `I kept ${itemName(o, 0)} first and added the component-set check from the second copy.\n\n<draft>\n${draft}\n</draft>\n<took from="1">\nRead the file's pages and components before changing anything.\n</took>\n<took from="2">\nCheck the component set first, and reuse a library component over a new one.\n</took>`;
}

function combineResult(o: OverlapRecord, proposals: SavedProposal[]): CombineResult {
  const t = target(o);
  const proposal: SavedProposal = {
    id: `9${String(++counter).padStart(2, "0")}-combine-${itemName(o, 0)}`, title: `Combine ${o.members.map((_, i) => itemName(o, i)).join(" and ")} into ${t.key}`,
    why: `Overlap ${o.id}: one item from ${o.members.length} items that do the same job.`, created: new Date().toISOString(), state: "proposed", files: [t.file, "sources.lock"], written: [],
  };
  proposals.push(proposal);
  const lines = SAMPLE_LINES(o);
  return {
    proposal: { id: proposal.id, title: proposal.title, why: proposal.why, created: proposal.created, state: "proposed", files: proposal.files },
    draft: {
      text: lines.map((l) => l.text).join("\n") + "\n",
      lines,
      taken: o.members.map((m, i) => ({
        item: m.item,
        quotes: i === 0 ? ["Read the file's pages and components before changing anything."] : i === 1 ? ["Check the component set first, and reuse a library component over a new one."] : [],
        left_out: i === 0 ? ["triggers: figma, in figma"] : [],
        more_left_out: 0,
      })),
      notes: o.members.length > 2 ? o.members.slice(2).map((_, i) => `Nothing was taken from ${itemName(o, i + 2)}.`) : [],
    },
    target: t,
    overlap: { ...o, state: "proposed", proposal: proposal.id },
  };
}
