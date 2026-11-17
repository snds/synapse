// The Sources place in a plain browser (L2.9, SY-20 to SY-25), drawn from the Figma frames: your
// workspace, obra/superpowers (adopted, one update waiting), anthropics/skills (one hand edit),
// two muted sources with changes in the inbox, and one overlap (figma-use, three copies). Every
// change answers with a sample proposal, as the service would; nothing here writes anything.
import type { SavedProposal } from "../lib/engine.ts";
import type { IndexItem } from "../generated/IndexItem.ts";
import type { InboxEntry } from "../generated/InboxEntry.ts";
import type { SourceDetail } from "../generated/SourceDetail.ts";
import type { SourceDetected } from "../generated/SourceDetected.ts";
import type { SourceRow } from "../generated/SourceRow.ts";
import type { SourcesList } from "../generated/SourcesList.ts";
import type { Cluster, OverlapsAnswer } from "../lib/sources.ts";

const NOW = "2026-11-16T09:12:00Z";

function src(id: string, kind: string, over: Partial<SourceRow> & { muted?: boolean; rank: number; items: number; on: number; commit?: string }): SourceRow {
  const { muted = false, rank, items, on, commit = null, ...rest } = over;
  return {
    source: { id, kind, location: id, enabled: true, muted, rank, items, on, live: muted ? 0 : on, format: kind === "workspace" ? "workspace" : "git", commit, version: null, listed_at: 1794800000, error: null, notes: [] },
    git_ref: null, every: kind === "workspace" ? "off" : "P1D", last_checked: kind === "workspace" ? null : NOW, check_error: null, licences: [], adopted: 0, updates: 0, drift: 0,
    connected: "2026-11-02", ranks: {}, kinds: [{ kind: "skill", items, on: muted ? 0 : on, muted: muted ? on : 0, off: items - on }],
    ...rest,
  };
}

const ROWS: SourceRow[] = [
  src("workspace", "workspace", { rank: 1, items: 214, on: 214 }),
  src("obra-superpowers", "plugin-marketplace", { rank: 2, items: 27, on: 3, licences: ["MIT"], adopted: 3, updates: 1, commit: "a3f9c21d0e" }),
  src("anthropics-skills", "git-repo", { rank: 3, items: 17, on: 2, licences: ["Apache-2.0"], adopted: 2, drift: 1, commit: "77be01c9aa" }),
  src("anthropics-knowledge-work-plugins", "git-repo", { rank: 4, items: 64, on: 0, muted: true, updates: 2, commit: "9c02f5a0bb" }),
  src("skills-sh-design", "skill-index", { rank: 5, items: 41, on: 0, muted: true, updates: 1 }),
  src("mcp-registry", "mcp-registry", { rank: 6, items: 10, on: 1, licences: ["MIT"], adopted: 1 }),
];

function item(source: string, path: string, over: Partial<IndexItem> = {}): IndexItem {
  const row = ROWS.find((r) => r.source.id === source);
  const muted = !!row?.source.muted;
  const state = over.state ?? (muted ? "muted" : "on");
  return {
    source, source_kind: row?.source.kind ?? "git-repo", path, kind: "skill", name: path.split("/").pop()!, description: null, hash: null, plugin: null, category: null,
    version: null, dir: null, by: "item", rank: row?.source.rank ?? 9, preferred: null, order: 1, ...over, state, live: state === "on",
  };
}

const SP = "obra-superpowers";
const ITEMS: Record<string, IndexItem[]> = {
  [SP]: [
    item(SP, "superpowers", { kind: "plugin", name: "superpowers" }),
    item(SP, "plugins/superpowers/skills/brainstorming", { plugin: "superpowers", category: "Planning" }),
    item(SP, "plugins/superpowers/skills/writing-plans", { plugin: "superpowers", category: "Planning", state: "off" }),
    item(SP, "plugins/superpowers/skills/executing-plans", { plugin: "superpowers", category: "Planning", state: "off" }),
    item(SP, "plugins/superpowers/skills/test-driven-development", { plugin: "superpowers", category: "Testing and debugging" }),
    item(SP, "plugins/superpowers/skills/systematic-debugging", { plugin: "superpowers", category: "Testing and debugging", state: "off" }),
    item(SP, "plugins/superpowers/skills/figma-use", { plugin: "superpowers", category: "Design" }),
    item(SP, "plugins/superpowers/hooks/hooks.json", { plugin: "superpowers", category: "Hooks", kind: "hook", name: "session-start hook", state: "off" }),
  ],
  "anthropics-knowledge-work-plugins": [
    item("anthropics-knowledge-work-plugins", "design/skills/accessibility-review"),
    item("anthropics-knowledge-work-plugins", "product/skills/write-spec", { state: "off" }),
  ],
};

const INBOX: InboxEntry[] = [
  {
    id: "in-4", source: "anthropics-knowledge-work-plugins", at: NOW, muted: true, from: { commit: "e41b7d0aa" }, to: { commit: "9c02f5abb" },
    changes: [{ path: "design/skills/accessibility-review", kind: "skill", name: "accessibility-review", how: "added" }],
  },
  {
    id: "in-3", source: "anthropics-knowledge-work-plugins", at: "2026-11-16T08:40:00Z", muted: true, from: { commit: "c0ffee1" }, to: { commit: "e41b7d0aa" },
    changes: [{ path: "product/skills/write-spec", kind: "skill", name: "write-spec", how: "changed" }],
  },
  {
    id: "in-2", source: "skills-sh-design", at: "2026-11-16T07:00:00Z", muted: true, from: { version: "3" }, to: { version: "3" },
    changes: [{ path: "skills/design-tokens-audit", kind: "skill", name: "design-tokens-audit", how: "added" }],
  },
  {
    id: "in-1", source: SP, at: "2026-11-15T10:00:00Z", muted: false, from: { commit: "a3f9c21d0e" }, to: { commit: "b81c3e7aa" },
    changes: [{ path: "plugins/superpowers/skills/figma-use", kind: "skill", name: "figma-use", how: "changed", adopted: true, proposal: "sample-figma-use-update" }],
  },
];

const CLUSTER: Cluster = {
  overlap: {
    id: "ov-figma-use-1a2b3c4d",
    kind: "duplicate",
    members: [
      { item: { source: "workspace", path: "skills/design/figma-use", kind: "skill", name: "figma-use" }, evidence: { loads: 41, verdict: "holds", updated: "2026-11-10" } },
      { item: { source: SP, path: "plugins/superpowers/skills/figma-use", kind: "skill", name: "figma-use" }, evidence: { loads: 0, updated: "2026-11-13" } },
      { item: { source: "anthropics-skills", path: "skills/figma-use", kind: "skill", name: "figma-use" }, evidence: { loads: 0, updated: "2026-10-06" } },
    ],
    signals: [],
    recommendation: { outcome: "combine", reason: "Keep your workspace's copy first and add the component-set gate from obra/superpowers. Switch the other two off." },
    state: "open",
    found: NOW,
  },
  why: [
    { signal: "name", score: 1, shared: ["figma", "use"] },
    { signal: "triggers", score: 0.82, shared: ["figma", "in figma", "component set"] },
    { signal: "description", score: 0.91, shared: ["figma", "frames", "components"] },
    { signal: "embedding", score: 0.88, shared: ["variant", "auto-layout"] },
    { signal: "body-diff", score: 0.72, shared: ["Check the component set first"] },
  ],
  in_use: { source: "workspace", path: "skills/design/figma-use" },
};
CLUSTER.overlap.signals = CLUSTER.why.map(({ signal, score }) => ({ signal, score }));

let overlaps: OverlapsAnswer = { at: NOW, report: { clusters: [CLUSTER], notes: [] } };
const read = new Set<string>();

function proposal(saved: SavedProposal[], title: string, why: string): { proposal: SavedProposal } {
  const p: SavedProposal = {
    id: `sample-sources-${saved.length + 1}`, title, why, created: new Date().toISOString(), state: "proposed", files: ["sources.lock"], written: [],
    diff: `--- a/sources.lock\n+++ b/sources.lock\n@@\n-  (before)\n+  ${title}\n`,
  };
  saved.unshift(p);
  return { proposal: p };
}

function list(): SourcesList {
  const sources = ROWS.map((r) => ({ ...r, updates: INBOX.filter((e) => e.source === r.source.id && !read.has(e.id)).length }));
  const open = overlaps.report.clusters.filter((c) => c.overlap.state === "open");
  return {
    sources,
    unread: INBOX.filter((e) => !read.has(e.id)).length,
    overlaps_open: open.length,
    first_overlap: open[0] ? { id: open[0].overlap.id, name: "figma-use", sources: open[0].overlap.members.map((m) => m.item.source) } : null,
  };
}

function detail(id: string): SourceDetail {
  const row = list().sources.find((r) => r.source.id === id);
  if (!row) throw new Error(`no source ${id}`);
  const items = ITEMS[id] ?? [item(id, "skills/example")];
  return {
    row,
    items,
    switches: { categories: {}, items: {} },
    pins: id === SP ? ["brainstorming", "test-driven-development", "figma-use"].map((n) => ({ item: `plugins/superpowers/skills/${n}`, hash: "sha256:7c1e94b2", licence: "MIT", commit: "a3f9c21d0e", version: null, adopted: "2026-11-02", mode: "copy", path: `skills/${n}` })) : [],
    drift: id === "anthropics-skills" ? [{ kind: "local", source: id, item: "skills/pdf", path: "skills/pdf", pinned: "sha256:aa11", found: "sha256:bb22", summary: "skills/pdf was edited by hand since it was pinned." }] : [],
    inbox: INBOX.filter((e) => e.source === id && !read.has(e.id)).map((e) => ({ ...e, read: false })),
  };
}

function detect(location: string): SourceDetected {
  const here = ROWS.find((r) => r.source.location === location);
  if (here) return { kind: here.source.kind, id: null, listing: null, error: `${location} is already connected, as ${here.source.id}` };
  const market = /plugins/.test(location);
  return {
    kind: location.startsWith("https://") && !location.replace("https://", "").includes("/") ? "mcp-registry" : market ? "plugin-marketplace" : "git-repo",
    id: location.split("/").filter(Boolean).slice(-2).join("-").toLowerCase(),
    listing: {
      source: "new", kind: market ? "plugin-marketplace" : "git-repo", format: market ? "marketplace" : "git", commit: "1234567abc",
      items: [
        ...Array.from({ length: market ? 38 : 0 }, (_, i) => ({ path: `plugin-${i}`, kind: "plugin", name: `plugin-${i}`, hash: null })),
        ...Array.from({ length: 12 }, (_, i) => ({ path: `skills/s${i}`, kind: "skill", name: `s${i}`, hash: null })),
      ],
      notes: [],
    },
    error: null,
  };
}

/** The `sources_*` methods, or undefined for any other. */
export function sourcesApi(method: string, p: Record<string, unknown>, saved: SavedProposal[]): unknown {
  if (!method.startsWith("sources_")) return undefined;
  const s = (k: string) => String(p[k] ?? "");
  switch (method) {
    case "sources_list":
      return list();
    case "sources_source":
      return detail(s("source"));
    case "sources_detect":
      return detect(s("location"));
    case "sources_items":
      return Object.values(ITEMS).flat().filter((i) => i.kind === s("kind"));
    case "sources_inbox":
      return { entries: INBOX.map((e) => ({ ...e, read: read.has(e.id) })), unread: INBOX.filter((e) => !read.has(e.id)).length };
    case "sources_inbox_read":
      for (const id of (p.ids as string[]) ?? []) read.add(id);
      return { marked: ((p.ids as string[]) ?? []).length };
    case "sources_file":
      return { path: `${s("item")}/SKILL.md`, text: `---\nname: ${s("item").split("/").pop()}\ndescription: Check contrast, focus order and labels before a design ships.\ntriggers: [accessibility, a11y, contrast, WCAG]\n---\n` };
    case "sources_overlaps":
      return overlaps;
    case "sources_overlaps_run":
      return (overlaps = { ...overlaps, at: new Date().toISOString() });
    case "sources_refresh":
      return { refreshed: [{ source: s("source"), items: (ITEMS[s("source")] ?? []).length }] };
    case "sources_keep_first": {
      const r = proposal(saved, "Keep workspace's copy of figma-use first", "Agents load workspace/skills/design/figma-use first. The other 2 copies are switched off.");
      overlaps = { ...overlaps, report: { ...overlaps.report, clusters: overlaps.report.clusters.map((c) => ({ ...c, overlap: { ...c.overlap, state: "proposed" as const, proposal: r.proposal.id } })) } };
      return r;
    }
    case "sources_connect":
      return { ...proposal(saved, `Connect ${s("location")}, muted`, "A new source starts muted: nothing from it reaches an agent until you adopt it."), source: s("location") };
    case "sources_switch":
      return proposal(saved, `Switch ${s("item") || s("category") || s("source")} ${s("set")}`, "A switch copies nothing.");
    case "sources_order":
      return proposal(saved, `Set the order for ${s("kind") || "every kind"}`, "The first one wins; the rest are fallbacks.");
    case "sources_prefer":
      return proposal(saved, "Set a preference", "These items are used in this order.");
    case "sources_mute":
      return proposal(saved, `${p.muted ? "Mute" : "Unmute"} ${s("source")}`, "A muted source reaches no agent.");
    case "sources_listen":
      return proposal(saved, `Check ${s("source")} ${s("every")}`, "The listener's schedule.");
    case "sources_drift_keep":
      return proposal(saved, `Keep the edits to ${s("item")}`, "The pin stays; upstream changes still show.");
    case "sources_drift_put_back":
      return proposal(saved, `Put back ${s("item")} as pinned`, "The hand edits go.");
    default:
      throw new Error(`no method ${method}`);
  }
}
