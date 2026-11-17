// The harness diagram (Stage L L4.3, SY-41): the service's `harness_graph` (L4.2) turned into what
// the canvas draws. Collapsed groups become one node and the columns close up; every edge gets an
// orthogonal route that never runs through a node; and the words a screen reader says for each
// node and edge. Pure, so the tests read it without a window.
//
// The layout is L4.2's, kept exactly when nothing is collapsed: columns 264 apart, rows 100 apart,
// the two steps 150 apart, 40 more above the tools, each column centred on the tallest. L4.2 puts
// a gate's tools under the gates in one column, so a gate's edge down to its tool can cross the
// gates between them. Those edges leave the gate's out port on the right, run down a lane to the
// right of the column, and come into the tool from above. No layout library is needed for that.
import type { HarnessEdgeKind } from "../generated/HarnessEdgeKind.ts";
import type { HarnessGraph } from "../generated/HarnessGraph.ts";
import type { HarnessGroup } from "../generated/HarnessGroup.ts";
import type { HarnessNode } from "../generated/HarnessNode.ts";
import type { HarnessNodeKind } from "../generated/HarnessNodeKind.ts";

export type { HarnessGraph, HarnessNode, HarnessGroup, HarnessEdgeKind, HarnessNodeKind };

/** L4.2's layout, in the design's pixels (`sy_harness::graph`). */
export const NODE_W = 208;
export const NODE_H = 62;
export const COLUMN_PITCH = 264;
export const ROW_PITCH = 100;
export const STEP_PITCH = 150;
export const TOOL_GAP = 40;
/** The port squares at each side of a node (Graph Node's `Port in` and `Port out`). */
export const PORT = 8;
/** How far into the gap between columns the shared vertical runs (the design's 12). */
const CHANNEL = 12;
/** Room between parallel lanes. */
const LANE = 8;
/** The first lane right of a column, for a down edge that has to go round. */
const SIDE_LANE = 16;

/** The Graph Node component's states. L4.3 draws Idle and Selected; L4.4 brings the run states. */
export type NodeState = "idle" | "ran" | "skipped" | "blocked" | "selected";

/** One box on the canvas: a node, or a collapsed group standing in for its members. */
export type DiagramNode = {
  id: string;
  /** `group` is Graph Node's `Kind=Group`: a collapsed group. */
  kind: HarnessNodeKind | "group";
  /** The kind its members are, for a group; its own kind otherwise. */
  of: HarnessNodeKind;
  title: string;
  /** The head line: the kind, and what's unusual about it (`Reads // missing`). */
  label: string;
  /** The node, when it is one. */
  node: HarnessNode | null;
  /** The group, when it is one, or the group a node belongs to. */
  group: HarnessGroup | null;
  /** How many nodes it stands for: one, or a group's members. */
  count: number;
  column: number;
  row: number;
  x: number;
  y: number;
};

export type Point = [number, number];

/** An edge as drawn: its kind, its two ends and the corners of its route, in order. */
export type DiagramEdge = {
  id: string;
  kind: HarnessEdgeKind;
  from: string;
  to: string;
  /** `right` runs between columns; `down` stays in a column; `around` goes round the nodes between. */
  shape: "right" | "down" | "around";
  points: Point[];
};

export type Diagram = {
  nodes: DiagramNode[];
  edges: DiagramEdge[];
  /** The canvas the nodes and routes fill, lanes included. */
  width: number;
  height: number;
};

const KIND_WORD: Record<HarnessNodeKind, { one: string; many: string }> = {
  read: { one: "Reads", many: "reads" },
  step: { one: "Step", many: "steps" },
  gate: { one: "Gate", many: "gates" },
  tool: { one: "Tool", many: "tools" },
};

const SUPPLY_WORD: Record<string, string | undefined> = { missing: "missing", "per-task": "per task", "per-project": "per project" };

/** What an edge carries, in the legend's words. */
export const EDGE_WORD: Record<HarnessEdgeKind, string> = { context: "Context", check: "Check", tool: "Tool call" };

/** The legend: each edge kind named in words, so the meaning never rides on colour or dash alone. */
export const LEGEND: { kind: HarnessEdgeKind; words: string }[] = [
  { kind: "context", words: "Context: what it reads" },
  { kind: "check", words: "Check: must pass" },
  { kind: "tool", words: "Tool call" },
];

/** A node's head line: its kind, then a gate's "must not" or a supply that isn't ready. */
export function nodeLabel(n: HarnessNode): string {
  const parts = [KIND_WORD[n.kind].one];
  if (n.kind === "gate" && n.level === "must-not") parts.push("must not");
  const supply = SUPPLY_WORD[n.supply];
  if (supply) parts.push(supply);
  return parts.join(" // ");
}

/** A collapsed group's head line: how many it holds. */
export function groupLabel(g: HarnessGroup): string {
  const n = g.members.length;
  return `${n} ${n === 1 ? KIND_WORD[g.kind].one.toLowerCase() : KIND_WORD[g.kind].many}`;
}

/** The groups that start collapsed (L4.2 decides: more than eight of a kind). */
export function startCollapsed(g: HarnessGraph): Set<string> {
  return new Set(g.groups.filter((gr) => gr.collapsed && gr.members.length > 1).map((gr) => gr.id));
}

/** The groups that can collapse: those with more than one member. */
export function collapsible(g: HarnessGraph): HarnessGroup[] {
  return g.groups.filter((gr) => gr.members.length > 1);
}

/** The space between two boxes stacked in one column, as L4.2 spaces them. */
function pitch(above: HarnessNodeKind, below: HarnessNodeKind): number {
  if (above === "step" && below === "step") return STEP_PITCH;
  if (above === "gate" && below === "tool") return ROW_PITCH + TOOL_GAP;
  return ROW_PITCH;
}

/**
 * The diagram with `collapsed` groups closed. With none closed, every node sits exactly where L4.2
 * placed it; closing a group puts one node where its first member was and closes up the column.
 */
export function diagram(g: HarnessGraph, collapsed: ReadonlySet<string>): Diagram {
  const groups = new Map(g.groups.map((gr) => [gr.id, gr]));
  const closed = (n: HarnessNode) => {
    const gr = n.group ? groups.get(n.group) : undefined;
    return gr && gr.members.length > 1 && collapsed.has(gr.id) ? gr : undefined;
  };
  // Each node's box, or its group's; in column and row order.
  const ordered = [...g.nodes].sort((a, b) => a.place.column - b.place.column || a.place.row - b.place.row);
  const standsFor = new Map<string, string>();
  const columns = new Map<number, DiagramNode[]>();
  for (const n of ordered) {
    const gr = closed(n);
    const id = gr ? gr.id : n.id;
    standsFor.set(n.id, id);
    const col = columns.get(n.place.column) ?? [];
    columns.set(n.place.column, col);
    if (gr && col.some((d) => d.id === id)) continue;
    col.push(
      gr
        ? { id, kind: "group", of: gr.kind, title: gr.title, label: groupLabel(gr), node: null, group: gr, count: gr.members.length, column: n.place.column, row: 0, x: 0, y: 0 }
        : { id, kind: n.kind, of: n.kind, title: n.title, label: nodeLabel(n), node: n, group: n.group ? groups.get(n.group) ?? null : null, count: 1, column: n.place.column, row: 0, x: 0, y: 0 },
    );
  }
  // Stack each column, then centre it on the tallest (L4.2's `lay_out`).
  const tall = new Map<number, number>();
  for (const [c, col] of columns) {
    let y = 0;
    col.forEach((d, i) => {
      if (i > 0) y += pitch(col[i - 1].of, d.of);
      d.row = i;
      d.x = c * COLUMN_PITCH;
      d.y = y;
    });
    tall.set(c, col.length ? y + NODE_H : 0);
  }
  const height = Math.max(NODE_H, ...tall.values());
  for (const [c, col] of columns) {
    const shift = Math.floor((height - (tall.get(c) ?? 0)) / 2);
    for (const d of col) d.y += shift;
  }
  const nodes = [...columns.values()].flat();
  const byId = new Map(nodes.map((d) => [d.id, d]));
  const baseWidth = Math.max(0, ...columns.keys()) * COLUMN_PITCH + NODE_W;

  // Edges between boxes: a group's members' edges become the group's, once each.
  const seen = new Set<string>();
  const links: { id: string; kind: HarnessEdgeKind; from: DiagramNode; to: DiagramNode }[] = [];
  for (const e of g.edges) {
    const from = byId.get(standsFor.get(e.from) ?? "");
    const to = byId.get(standsFor.get(e.to) ?? "");
    if (!from || !to || from === to) continue;
    const id = from.id === e.from && to.id === e.to ? e.id : `${from.id}>${to.id}`;
    const key = `${e.kind}|${from.id}|${to.id}`;
    if (seen.has(key)) continue;
    seen.add(key);
    links.push({ id, kind: e.kind, from, to });
  }

  // Between columns: one vertical per target when several sources fan in, one per source when it fans out.
  const gaps = new Map<number, typeof links>();
  for (const l of links) {
    if (l.from.column === l.to.column) continue;
    const list = gaps.get(l.from.column) ?? [];
    list.push(l);
    gaps.set(l.from.column, list);
  }
  const channel = new Map<string, number>();
  for (const [c, list] of gaps) {
    const sources = [...new Set(list.map((l) => l.from.id))];
    const targets = [...new Set(list.map((l) => l.to.id))];
    const byTarget = targets.length <= sources.length;
    const keys = byTarget ? targets : sources;
    const lanes = Math.max(1, Math.floor((COLUMN_PITCH - NODE_W - CHANNEL * 2) / LANE) + 1);
    keys
      .map((k) => byId.get(k)!)
      .sort((a, b) => a.y - b.y)
      .forEach((d, i) => channel.set(`${c}|${d.id}`, c * COLUMN_PITCH + NODE_W + CHANNEL + LANE * (i % lanes)));
    for (const l of list) channel.set(l.id, channel.get(`${c}|${byTarget ? l.to.id : l.from.id}`)!);
  }

  // In a column: straight down when nothing is between; otherwise round the right side, one lane each.
  const between = (a: DiagramNode, b: DiagramNode) => nodes.some((d) => d.column === a.column && d !== a && d !== b && d.y > a.y && d.y < b.y);
  const around = links.filter((l) => l.from.column === l.to.column && between(l.from, l.to)).sort((a, b) => a.to.y - b.to.y || a.from.y - b.from.y);
  const laneOf = new Map(around.map((l, i) => [l.id, i]));
  const sideWidth = new Map<number, number>();
  for (const l of around) sideWidth.set(l.from.column, Math.max(sideWidth.get(l.from.column) ?? 0, SIDE_LANE + LANE * (laneOf.get(l.id) ?? 0) + LANE));

  const edges: DiagramEdge[] = links.map((l) => {
    const { from: a, to: b } = l;
    if (a.column !== b.column) {
      const x = channel.get(l.id)!;
      const ya = a.y + NODE_H / 2;
      const yb = b.y + NODE_H / 2;
      const points: Point[] = ya === yb ? [[a.x + NODE_W, ya], [b.x, yb]] : [[a.x + NODE_W, ya], [x, ya], [x, yb], [b.x, yb]];
      return { id: l.id, kind: l.kind, from: a.id, to: b.id, shape: "right", points };
    }
    const cx = b.x + NODE_W / 2;
    if (!laneOf.has(l.id)) {
      return { id: l.id, kind: l.kind, from: a.id, to: b.id, shape: "down", points: [[a.x + NODE_W / 2, a.y + NODE_H], [cx, b.y]] };
    }
    const x = a.x + NODE_W + SIDE_LANE + LANE * laneOf.get(l.id)!;
    const ya = a.y + NODE_H / 2;
    const above = b.y - (ROW_PITCH - NODE_H) / 2;
    return { id: l.id, kind: l.kind, from: a.id, to: b.id, shape: "around", points: [[a.x + NODE_W, ya], [x, ya], [x, above], [cx, above], [cx, b.y]] };
  });

  const right = Math.max(baseWidth, ...[...sideWidth].map(([c, w]) => c * COLUMN_PITCH + NODE_W + w));
  return { nodes, edges, width: right, height };
}

/** An edge's route as an SVG path. */
export function pathOf(points: Point[]): string {
  return points.map(([x, y], i) => `${i ? "L" : "M"}${x} ${y}`).join(" ");
}

/** What a screen reader says for a node: its kind, its name, and what's unusual about it. */
export function nodeName(d: DiagramNode): string {
  if (d.kind === "group") return `Group of ${groupLabel(d.group!)}: ${d.title}, closed`;
  return `${d.label.replace(/ \/\/ /g, ", ")}: ${d.title}`;
}

/** Names, or how many when there are more than three. */
function few(names: string[]): string {
  return names.length > 3 ? `${names.length} nodes` : names.join(", ");
}

/** A node's edges in words, for its description: where its edges come from and go to, by kind. */
export function connectionWords(dg: Diagram, id: string): string {
  const title = new Map(dg.nodes.map((d) => [d.id, d.title]));
  const parts: string[] = [];
  for (const { kind } of LEGEND) {
    const ins = dg.edges.filter((e) => e.to === id && e.kind === kind).map((e) => title.get(e.from)!);
    const outs = dg.edges.filter((e) => e.from === id && e.kind === kind).map((e) => title.get(e.to)!);
    const word = EDGE_WORD[kind].toLowerCase();
    if (ins.length) parts.push(`${word} from ${few(ins)}`);
    if (outs.length) parts.push(`${word} to ${few(outs)}`);
  }
  return parts.length ? `${parts.join("; ")}.` : "No edges.";
}

/** What a screen reader says for an edge: its kind and its two ends. */
export function edgeName(dg: Diagram, e: DiagramEdge): string {
  const title = (id: string) => dg.nodes.find((d) => d.id === id)?.title ?? id;
  return `${EDGE_WORD[e.kind]}: ${title(e.from)} to ${title(e.to)}`;
}

export type Direction = "left" | "right" | "up" | "down";

/**
 * The node an arrow key moves to: the nearest one whose centre lies that way, preferring the same
 * row or column. None when nothing lies that way.
 */
export function neighbour(nodes: DiagramNode[], id: string, dir: Direction): string | undefined {
  const at = nodes.find((d) => d.id === id);
  if (!at) return nodes[0]?.id;
  const cx = (d: DiagramNode) => d.x + NODE_W / 2;
  const cy = (d: DiagramNode) => d.y + NODE_H / 2;
  let best: { id: string; score: number } | undefined;
  for (const d of nodes) {
    if (d === at) continue;
    const dx = cx(d) - cx(at);
    const dy = cy(d) - cy(at);
    const [along, across] = dir === "left" ? [-dx, dy] : dir === "right" ? [dx, dy] : dir === "up" ? [-dy, dx] : [dy, dx];
    if (along <= 0) continue;
    const score = along + Math.abs(across) * 3;
    if (!best || score < best.score) best = { id: d.id, score };
  }
  return best?.id;
}

/** Zoom limits, and the step a key or button zooms by. */
export const ZOOM = { min: 0.25, max: 2, step: 1.25 };

export type View = { x: number; y: number; k: number };

/** The view that shows the whole canvas in a viewport, never larger than life, centred. */
export function fit(width: number, height: number, viewW: number, viewH: number, pad = 24): View {
  const k = clampZoom(Math.min(1, (viewW - pad * 2) / width, (viewH - pad * 2) / height));
  return { k, x: (viewW - width * k) / 2, y: Math.max(pad, (viewH - height * k) / 2) };
}

export function clampZoom(k: number): number {
  return Math.min(ZOOM.max, Math.max(ZOOM.min, Number.isFinite(k) ? k : 1));
}

/** Zoom by `factor` about a point in the viewport, keeping that point still. */
export function zoomAbout(v: View, factor: number, px: number, py: number): View {
  const k = clampZoom(v.k * factor);
  const r = k / v.k;
  return { k, x: px - (px - v.x) * r, y: py - (py - v.y) * r };
}

/** The smallest pan that brings a node fully into view, with a margin. */
export function reveal(v: View, d: DiagramNode, viewW: number, viewH: number, margin = 24): View {
  const left = v.x + d.x * v.k;
  const top = v.y + d.y * v.k;
  const w = NODE_W * v.k;
  const h = NODE_H * v.k;
  let { x, y } = v;
  if (left < margin) x += margin - left;
  else if (left + w > viewW - margin) x -= left + w - (viewW - margin);
  if (top < margin) y += margin - top;
  else if (top + h > viewH - margin) y -= top + h - (viewH - margin);
  return { ...v, x, y };
}

/** Whether the canvas, at this view, runs past the viewport: then the minimap shows. */
export function overflows(v: View, width: number, height: number, viewW: number, viewH: number): boolean {
  return v.x < 0 || v.y < 0 || v.x + width * v.k > viewW || v.y + height * v.k > viewH;
}

/** The minimap's scale and offset for a canvas, inside its own box with a small inset. */
export function minimapScale(width: number, height: number, boxW: number, boxH: number, inset = 8): { s: number; ox: number; oy: number } {
  const s = Math.min((boxW - inset * 2) / width, (boxH - inset * 2) / height);
  return { s, ox: (boxW - width * s) / 2, oy: (boxH - height * s) / 2 };
}
