// The Workspace place's sample (Stage L item L3.10), for the browser build: the rows the Figma
// frames SY-30 to SY-33 draw. Its cases (mock/cases.ts says how they work):
//   workspace:empty    the index holds nothing yet
//   workspace:fresh    every summary matches its source; no direction is stale
import type { Patch } from "@/mock/cases";
import type { ChecksReport } from "@/generated/ChecksReport";
import type { DirectionsCheck } from "@/generated/DirectionsCheck";
import type { IndexItem } from "@/generated/IndexItem";
import type { IndexSource } from "@/generated/IndexSource";
import type { ItemDirections } from "@/generated/ItemDirections";
import type { SummaryFolder } from "@/generated/SummaryFolder";
import type { SummaryRow } from "@/generated/SummaryRow";
import type { WorkspaceItem } from "@/generated/WorkspaceItem";
import type { WorkspaceItems } from "@/generated/WorkspaceItems";
import type { WorkspaceStructure } from "@/generated/WorkspaceStructure";

const hash = (seed: string) => `sha256:${seed.padEnd(64, "0").slice(0, 64)}`;

const WS = "snds/workspace";
let order = 0;
const item = (source: string, kind: string, path: string, name: string, description: string, version: string | null = null, seed = "a41c9e2"): IndexItem => ({
  source, source_kind: source === WS ? "workspace" : "git-repo", path, kind, name, description, hash: hash(seed), plugin: null, category: null, version,
  dir: null, state: "on", by: "source", live: true, rank: source === WS ? 1 : 2, preferred: null, order: ++order,
});

const skills: IndexItem[] = [
  item(WS, "skill", "03-skills/close-out", "close-out", "Runs a skill's checks once it finishes", null, "a83f190"),
  item("obra/superpowers", "skill", "skills/figma-use", "figma-use", "Rules for writing to Figma safely", "v2"),
  item(WS, "skill", "03-skills/session-end", "session-end", "Records the session, then commits", null, "9c07f3e"),
  item(WS, "skill", "03-skills/plan-ahead", "plan-ahead", "Lists the steps before multi-step work", null, "03b9d6a"),
  item(WS, "skill", "03-skills/self-improve", "self-improve", "Fixes a workspace gap when it shows up", null, "6d20b4e"),
  item("obra/superpowers", "skill", "skills/brainstorming", "brainstorming", "Shapes a rough idea by asking questions", "v2"),
  item("anthropics/knowledge-work-plugins", "skill", "product/write-spec", "write-spec", "Turns a problem into a feature spec"),
  item("anthropics/skills", "skill", "pdf", "pdf", "Reads, fills and merges PDF files", null, "7a0e514"),
  item("obra/superpowers", "skill", "skills/writing-plans", "writing-plans", "Breaks work into small, testable steps", "v2"),
  item(WS, "skill", "03-skills/figma-canvas-designer", "figma-canvas-designer", "Draws shapes when a part is missing"),
];
const knowledge: IndexItem[] = [
  item(WS, "knowledge", "08-knowledge/design/brand-text-vs-fill.md", "brand-text-vs-fill", "Brand colour on text needs its own token"),
  item(WS, "knowledge", "08-knowledge/design/geist-pairing.md", "geist-pairing", "Geist and Geist Mono, and where each goes"),
  item(WS, "knowledge", "08-knowledge/engineering/tauri-overlay.md", "tauri-overlay", "The title bar's traffic lights sit at 20, 22"),
  item(WS, "knowledge", "08-knowledge/research/journeys.md", "journeys", "The seven journeys the screens come from"),
  item(WS, "knowledge", "08-knowledge/accessibility/apca.md", "apca", "Contrast is checked with APCA, not WCAG 2 ratios"),
];
const frameworks = [item(WS, "framework", "01-frameworks/06-qa.md", "06-qa", "How work is checked before it is called done")];
const tools = [item(WS, "tool", "09-tools/validate-links.py", "validate-links", "Finds links that point nowhere")];
const all = [...skills, ...knowledge, ...frameworks, ...tools];

const counts = (kind: string, of: IndexItem[]) => ({ kind, items: of.length, on: of.length, muted: 0, off: 0 });

const source = (id: string, rank: number, items: number): IndexSource => ({
  id, kind: id === WS ? "workspace" : "git-repo", location: id === WS ? "." : `https://github.com/${id}`, enabled: true, muted: false, rank, items, on: items,
  live: items, format: null, commit: null, version: null, listed_at: null, error: null, notes: [],
});

const structure: WorkspaceStructure = {
  kinds: [counts("skill", skills), counts("knowledge", knowledge), counts("framework", frameworks), counts("tool", tools)],
  sources: [source(WS, 1, 12), source("obra/superpowers", 2, 3), source("anthropics/skills", 3, 1), source("anthropics/knowledge-work-plugins", 4, 1)],
  folders: ["design", "engineering", "research", "accessibility"].map((label) => ({
    kind: "knowledge", folder: `08-knowledge/${label}`, label, items: knowledge.filter((k) => k.path.startsWith(`08-knowledge/${label}/`)).length,
  })),
};

const STALE = new Set(["session-end", "pdf", "plan-ahead"]);

const summaryRow = (i: IndexItem, fresh: boolean): SummaryRow => {
  const stale = !fresh && STALE.has(i.name);
  const then = stale ? "4be1a07" : i.hash!.slice(7, 14);
  return {
    item: i.path.split("/").pop()!, path: i.path, kind: i.kind, state: stale ? "stale" : "fresh", l0: `${i.description}.`,
    l1: `${i.description}. It is read before the work it covers, and names the checks that close it out.`, written: "2026-11-15T18:12:00Z",
    recorded_hash: hash(then), current_hash: i.hash,
  };
};

function folderOf(name: string, fresh: boolean): SummaryFolder {
  const members = all.filter((i) => i.source === WS && i.path.startsWith(`${name}/`) && i.path.split("/").length === name.split("/").length + 1);
  const rows = members.map((m) => summaryRow(m, fresh));
  return {
    folder: name, file: `${name}/_summaries.json`, exists: true, problems: [], rows,
    fresh: rows.filter((r) => r.state === "fresh").length, stale: rows.filter((r) => r.state === "stale").length, missing: 0, orphan: 0,
  };
}

const FOLDERS = ["03-skills", "08-knowledge/design", "08-knowledge/engineering"];

function items(p: Record<string, unknown>, fresh: boolean): WorkspaceItems {
  const of = all.filter((i) => !p.kind || i.kind === p.kind).filter((i) => !p.folder || i.path.startsWith(`${String(p.folder)}/`));
  const sources = [...new Set(of.map((i) => i.source))].map((s) => ({ source: s, items: of.filter((i) => i.source === s).length }));
  return {
    rows: of.map((i) => {
      const ours = i.source === WS;
      const r = ours ? summaryRow(i, fresh) : null;
      return { item: i, summary: r?.state ?? null, l0: r?.l0 ?? null };
    }),
    sources,
  };
}

function detail(p: Record<string, unknown>, fresh: boolean): WorkspaceItem {
  const found = all.find((i) => i.path === p.path && (!p.source || i.source === p.source)) ?? all.find((i) => i.path === p.path);
  if (!found) throw new Error(`no item ${String(p.path)}`);
  const ours = found.source === WS;
  const designer = all.find((i) => i.name === "figma-canvas-designer")!;
  return {
    item: found, file: ours ? (found.kind === "skill" ? `${found.path}/SKILL.md` : found.path) : null, bytes: 7360,
    validity: { from: "2026-10-02", until: null, superseded_by: null, status: "current", problem: null },
    contradicts: found.name === "figma-use" ? [{ target: `${WS}:${designer.path}`, item: designer }] : [],
    issues: [], summary: ours ? summaryRow(found, fresh) : null, folder: ours ? found.path.split("/").slice(0, -1).join("/") : null, today: "2026-11-16",
  };
}

function directions(p: Record<string, unknown>): ItemDirections {
  const path = String(p.item ?? "");
  const step = (path: string, why: string, depth: "l0" | "l1" | "full", tokens: number) => ({ path, hash: hash("a41c9e2"), depth, tokens, why });
  return {
    direction: {
      item: { source: "workspace", path, kind: "skill", name: path.split("/").pop() },
      steps: [
        step("AGENTS.md", "Workspace contract", "l1", 160),
        step("03-skills/figma", "Hub skill", "l1", 220),
        step(`${path}/SKILL.md`, "This skill", "full", 1840),
        step("08-knowledge/design/brand-text-vs-fill.md", "Knowledge", "full", 410),
      ],
      generated: "2026-11-16T14:20:00Z",
    },
    summaries: {}, missing: [],
  };
}

const check = (fresh: boolean): DirectionsCheck & { fails: boolean } => ({
  files: skills.filter((s) => s.source === WS).map((s) => `_directions/${s.path}.json`), directions: 5, steps: 20, problems: [],
  stale: fresh ? [] : [{
    file: "_directions/03-skills/session-end.json", item: "03-skills/session-end",
    steps: [{ path: "08-knowledge/design/brand-text-vs-fill.md", fault: "changed", recorded: hash("a41c9e2"), current: hash("b52d0f3") }],
  }],
  fails: !fresh,
});

const ask = (folder: string, id: string, question: string, fix: string, project = true) => ({
  id, folder, baton: `${folder}/SESSION-STATE.md`, project, kind: "do", question, fix, check: project ? "projects.next-action" : "projects.stray",
  rule: "layout:07-projects/*/SESSION-STATE.md", delivery: "live" as const, refs: project ? [`${folder}/SESSION-STATE.md`] : ["07-projects/figma-tips.md"], since: "2026-11-16", age_days: 0,
});
const finding = (check: string, summary: string, route: "ask" | "correction" = "ask") => ({
  issue: { check, severity: "low" as const, category: "project", nodes: [], count: 1, summary, fix: "", fix_kind: "edit" },
  rule: "layout:07-projects/*/SESSION-STATE.md", route, delivery: "live" as const,
});
const project = (name: string, findings: ReturnType<typeof finding>[] = [], asks: ReturnType<typeof ask>[] = []) => ({
  project: { folder: `07-projects/${name}`, title: name, baton: `07-projects/${name}/SESSION-STATE.md`, project: true, findings }, asks, filed: null,
});

const projectChecks: ChecksReport = {
  projects: [
    project("26-synapse", [finding("projects.next-action", "The Live handoff has no next action.")], [
      ask("07-projects/26-synapse", "chk-1a2b3c4d", "The baton's Live handoff has no next action. What should the next agent pick up after D3?", "Write the next action in the Live handoff."),
    ]),
    project("29-unicron"), project("32-warpcore"), project("28-lockdown"), project("31-browser"),
    {
      project: { folder: "07-projects", title: "07-projects", baton: null, project: false, findings: [finding("projects.stray", "07-projects/figma-tips.md sits outside every project.")] },
      asks: [ask("07-projects", "chk-9e8f7a6b", "07-projects/figma-tips.md sits outside every project.", "Move it into a project, or into 08-knowledge/.", false)],
      filed: null,
    },
  ],
  closed: [],
};

export const patch: Patch = (method, params, answer, sampleCase) => {
  const empty = sampleCase === "workspace:empty";
  const fresh = sampleCase === "workspace:fresh";
  // A read the foundation's case holds back (loading) stays held.
  if (answer instanceof Promise) return answer;
  switch (method) {
    case "workspace_structure":
      return empty ? { kinds: [], sources: [], folders: [] } : structure;
    case "workspace_items":
      return empty ? { rows: [], sources: [] } : items(params, fresh);
    case "workspace_item":
      return detail(params, fresh);
    case "directions_item":
      return directions(params);
    case "directions_check":
      return check(fresh);
    case "summaries_list":
      return { folders: empty ? [] : FOLDERS.map((f) => folderOf(f, fresh)), notes: [], fails: !fresh };
    case "summaries_folder":
      return folderOf(String(params.folder ?? "03-skills"), fresh);
    case "summaries_propose":
      return fresh ? null : { id: "011-summaries", title: "Regenerate the out-of-date summaries", why: "their sources changed", created: "2026-11-16T14:20:00Z", state: "proposed", files: ["03-skills/_summaries.json"], written: [] };
    case "project_checks":
      return empty ? answer : projectChecks;
    default:
      return answer;
  }
};
