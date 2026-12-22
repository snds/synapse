import type { GraphEdge } from "../generated/GraphEdge";
import type { GraphNode } from "../generated/GraphNode";

// The 2D graph's rules (Stage 2 item 10), apart from the WebGL view so `npm test` can check them:
// the layout (domains are regions, areas are clusters, spokes around their hub), the filters, and
// how each kind of edge looks. A kind never rests on color alone: typed relations are arrows and
// text links are plain lines; the selected node's relations carry their kind as a label; and the
// inspector and the list version say every edge in words.

export type Point = { x: number; y: number };

/**
 * How the 3D view lifts the 2D floor plan (Sean's review, F8). `structure` puts each file at its
 * tier's height, so a load chain climbs: foundations highest, cross-cutting lenses below them,
 * hubs, then spokes, and every other file on the ground. `recency` lifts newer files higher, so
 * recent work stands out. Flattening sets every height to 0, which is exactly the 2D map.
 */
export type Height = "structure" | "recency";

const TIER_LEVEL: Record<string, number> = { foundation: 4, "cross-cutting": 3, hub: 2, spoke: 1 };

/** A node's height in layout units (the layout's spacing is 1). */
export function heightOf(n: GraphNode, by: Height, nowSeconds: number, unit = 3): number {
  if (by === "recency") {
    if (!n.modified) return 0;
    const days = Math.max(0, (nowSeconds - n.modified) / 86_400);
    // A year of history spread over four levels: today at the top, a year or more on the ground.
    return unit * 4 * Math.max(0, 1 - Math.log1p(days) / Math.log1p(365));
  }
  return unit * (n.tier ? (TIER_LEVEL[n.tier] ?? 0) : 0);
}

/** A node's region: its domain, or else its top folder. */
export function regionOf(n: GraphNode): string {
  if (n.domain) return n.domain;
  const i = n.path.indexOf("/");
  return i < 0 ? "(root)" : n.path.slice(0, i);
}

const GOLDEN = Math.PI * (3 - Math.sqrt(5));

/** Points spread evenly over a disc (a sunflower): the k-th at radius spacing·√(k+½). */
function sunflower(n: number, spacing: number): Point[] {
  return Array.from({ length: n }, (_, k) => {
    const r = spacing * Math.sqrt(k + 0.5);
    return { x: r * Math.cos(k * GOLDEN), y: r * Math.sin(k * GOLDEN) };
  });
}

/**
 * Packs discs without overlap, largest first: each walks out along a spiral from the middle until
 * it clears the ones already placed. Returns each disc's center, and the radius of the whole.
 */
function pack(radii: number[], margin: number): { centers: Point[]; radius: number } {
  const order = radii.map((r, i) => [r, i] as const).sort((a, b) => b[0] - a[0] || a[1] - b[1]);
  const centers: Point[] = new Array(radii.length);
  const placed: { p: Point; r: number }[] = [];
  for (const [r, i] of order) {
    let p: Point = { x: 0, y: 0 };
    if (placed.length > 0) {
      for (let t = 0; ; t += 0.05) {
        const d = (placed[0].r + r + margin) * (t / (2 * Math.PI)) * 0.35;
        p = { x: d * Math.cos(t), y: d * Math.sin(t) };
        if (placed.every((q) => Math.hypot(q.p.x - p.x, q.p.y - p.y) >= q.r + r + margin)) break;
      }
    }
    placed.push({ p, r });
    centers[i] = p;
  }
  const radius = placed.reduce((m, q) => Math.max(m, Math.hypot(q.p.x, q.p.y) + q.r), 0);
  return { centers, radius };
}

/** A laid-out group: positions relative to its center, and its radius. */
type Laid = { at: Map<string, Point>; radius: number };

function place(groups: Laid[], margin: number): Laid {
  const { centers, radius } = pack(groups.map((g) => g.radius), margin);
  const at = new Map<string, Point>();
  groups.forEach((g, i) => {
    for (const [k, p] of g.at) at.set(k, { x: p.x + centers[i].x, y: p.y + centers[i].y });
  });
  return { at, radius };
}

/**
 * Where each node goes. Each region (a domain, or a top folder) is a disc; inside it each area is a
 * cluster; inside a cluster each hub sits with its spokes in a ring around it, and the rest share
 * a sunflower. The same input always gives the same picture.
 */
export function layout(nodes: GraphNode[], spacing = 1): Map<string, Point> {
  const byPath = new Map(nodes.map((n) => [n.path, n]));
  const regions = new Map<string, Map<string, GraphNode[]>>();
  for (const n of [...nodes].sort((a, b) => a.path.localeCompare(b.path))) {
    const r = regionOf(n);
    const area = n.area ?? "";
    if (!regions.has(r)) regions.set(r, new Map());
    const areas = regions.get(r)!;
    if (!areas.has(area)) areas.set(area, []);
    areas.get(area)!.push(n);
  }
  const laidRegions: Laid[] = [];
  for (const [, areas] of [...regions].sort((a, b) => a[0].localeCompare(b[0]))) {
    const laidAreas: Laid[] = [];
    for (const [, members] of [...areas].sort((a, b) => a[0].localeCompare(b[0]))) {
      const inCluster = new Set(members.map((m) => m.path));
      // Spokes go with a hub in the same cluster; everything else is on its own.
      const spokes = new Map<string, GraphNode[]>();
      for (const m of members) {
        if (m.hub && m.hub !== m.path && inCluster.has(m.hub) && byPath.has(m.hub)) {
          if (!spokes.has(m.hub)) spokes.set(m.hub, []);
          spokes.get(m.hub)!.push(m);
        }
      }
      const isSpoke = new Set([...spokes.values()].flat().map((m) => m.path));
      const units: Laid[] = [];
      const alone: GraphNode[] = [];
      const placed = new Set<string>();
      // A hub's ring holds its spokes and their spokes in turn (a chain of hubs is one ring).
      const ringOf = (hub: string): GraphNode[] => {
        const out: GraphNode[] = [];
        const walk = (h: string) => {
          for (const s of spokes.get(h) ?? []) {
            if (placed.has(s.path)) continue;
            placed.add(s.path);
            out.push(s);
            walk(s.path);
          }
        };
        walk(hub);
        return out;
      };
      // Roots first; then anything left, which only a cycle of hubs leaves, on its own.
      const order = [...members.filter((m) => !isSpoke.has(m.path)), ...members.filter((m) => isSpoke.has(m.path))];
      for (const m of order) {
        if (placed.has(m.path)) continue;
        placed.add(m.path);
        const ring = isSpoke.has(m.path) ? [] : ringOf(m.path);
        if (ring.length === 0) {
          alone.push(m);
          continue;
        }
        const r = Math.max(spacing * 1.5, (spacing * 1.2 * ring.length) / (2 * Math.PI));
        const at = new Map<string, Point>([[m.path, { x: 0, y: 0 }]]);
        ring.forEach((s, k) => {
          const a = (2 * Math.PI * k) / ring.length;
          at.set(s.path, { x: r * Math.cos(a), y: r * Math.sin(a) });
        });
        units.push({ at, radius: r + spacing / 2 });
      }
      if (alone.length > 0) {
        const pts = sunflower(alone.length, spacing * 0.9);
        const at = new Map(alone.map((m, k) => [m.path, pts[k]]));
        units.push({ at, radius: spacing * 0.9 * Math.sqrt(alone.length + 0.5) + spacing / 2 });
      }
      laidAreas.push(place(units, spacing));
    }
    laidRegions.push(place(laidAreas, spacing * 2));
  }
  return place(laidRegions, spacing * 3).at;
}

export type Filters = {
  /** Node types to show; empty shows every type. */
  types: string[];
  /** A region (domain or top folder) to show alone, if any. */
  region?: string;
  /** Only files changed within this many days. */
  days?: number;
  /** Only files the checks found issues in. */
  issues?: boolean;
  /** Only files with no links, in or out (the graph's orphans). */
  unlinked?: boolean;
  /** Text a node's label or path must contain. */
  query?: string;
  /** Node types the legend hides (the graph only). */
  hidden?: string[];
  /** Edge kinds the legend hides (the graph only). */
  hiddenEdges?: string[];
};

/** Every file a link touches, either end. */
export const linkedPaths = (edges: readonly GraphEdge[]): Set<string> => new Set(edges.flatMap((e) => [e.source, e.target]));

export function visible(n: GraphNode, f: Filters, nowSeconds: number, linked?: ReadonlySet<string>): boolean {
  if (f.types.length > 0 && !f.types.includes(n.node_type ?? "unknown")) return false;
  if (f.hidden?.includes(n.node_type ?? "unknown")) return false;
  if (f.region && regionOf(n) !== f.region) return false;
  if (f.days !== undefined && nowSeconds - n.modified > f.days * 86400) return false;
  if (f.issues && n.issues === 0) return false;
  if (f.unlinked && linked?.has(n.path)) return false;
  const q = f.query?.trim().toLowerCase();
  if (q && !n.label.toLowerCase().includes(q) && !n.path.toLowerCase().includes(q)) return false;
  return true;
}

/** Whether the legend leaves this kind of edge shown. */
export function edgeShown(kind: string, f: Filters): boolean {
  return !f.hiddenEdges?.includes(kind);
}

/**
 * Find (Sean's review, 2026-10-28): the files whose name or path contains the text, best first: a
 * name that is the text (with or without its extension), then names that start with it, then names that contain it, then paths.
 */
export function findMatches(nodes: GraphNode[], query: string): GraphNode[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const rank = (n: GraphNode) => {
    const name = n.label.toLowerCase();
    if (name === q || name.replace(/\.[a-z0-9]+$/, "") === q) return 0;
    if (name.startsWith(q)) return 1;
    if (name.includes(q)) return 2;
    return n.path.toLowerCase().includes(q) ? 3 : -1;
  };
  return nodes
    .map((n) => ({ n, r: rank(n) }))
    .filter((x) => x.r >= 0)
    .sort((a, b) => a.r - b.r || natural.compare(a.n.label, b.n.label) || natural.compare(a.n.path, b.n.path))
    .map((x) => x.n);
}

/** Names in the order a person expects: decision-2 before decision-10. */
const natural = new Intl.Collator(undefined, { numeric: true });

/** A node's size in layout units: bigger with more links, so hubs stand out. The legend shows the scale. */
export function nodeRadius(links: number): number {
  return Math.min(1.1, 0.28 + Math.sqrt(links) * 0.07);
}

/** How a kind of edge looks: a hue, whether it's an arrow, and its words. */
export type EdgeStyle = { hue: string; arrow: boolean; words: string };

/** Edge kinds grouped by meaning. Each group has a hue; relations are arrows, links are lines. */
export const EDGE_STYLES: Record<string, EdgeStyle> = {
  link: { hue: "neutral", arrow: false, words: "links to" },
  embed: { hue: "neutral", arrow: false, words: "embeds" },
  related: { hue: "blue", arrow: false, words: "is related to" },
  "relates-to": { hue: "blue", arrow: false, words: "relates to" },
  hub: { hue: "purple", arrow: true, words: "is a spoke of" },
  belongs_to: { hue: "purple", arrow: true, words: "belongs to" },
  prerequisite: { hue: "orange", arrow: true, words: "needs first" },
  "builds-on": { hue: "orange", arrow: true, words: "builds on" },
  governed_by: { hue: "green", arrow: true, words: "is governed by" },
  defers_to: { hue: "green", arrow: true, words: "defers to" },
};

export function edgeStyle(kind: string): EdgeStyle {
  return EDGE_STYLES[kind] ?? { hue: "pink", arrow: true, words: kind.replaceAll(/[-_]/g, " ") };
}

/** The edges of one node, in words, for the list version and the inspector. */
export function describeEdges(path: string, edges: GraphEdge[], label: (p: string) => string): { out: string[]; in: string[] } {
  const out: string[] = [];
  const inbound: string[] = [];
  for (const e of edges) {
    if (e.source === path) out.push(`${edgeStyle(e.kind).words} ${label(e.target)}`);
    else if (e.target === path) inbound.push(`${label(e.source)} ${edgeStyle(e.kind).words} this`);
  }
  return { out, in: inbound };
}

/** OKLCH to an sRGB hex color: WebGL takes plain colors, and the design tokens are OKLCH. */
export function oklchToHex(l: number, c: number, hDeg: number): string {
  const h = (hDeg * Math.PI) / 180;
  const a = c * Math.cos(h);
  const b = c * Math.sin(h);
  const l_ = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m_ = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s_ = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const lin = [
    4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
    -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
    -0.0041960863 * l_ - 0.7034186147 * m_ + 1.707614701 * s_,
  ];
  const gamma = (x: number) => (x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055);
  return `#${lin.map((x) => Math.round(Math.min(1, Math.max(0, gamma(x))) * 255).toString(16).padStart(2, "0")).join("")}`;
}

/** A group of files the layout keeps together: one area of a region (a cluster on the map). */
export type NodeGroup = {
  id: string;
  /** What hovering its sphere says: the area, else the region. */
  name: string;
  region: string;
  members: string[];
  /** The members other members are spokes of, most spokes first. */
  hubs: string[];
};

/** The groups the layout draws as clusters, in a stable order. */
export function groupsOf(nodes: GraphNode[]): NodeGroup[] {
  const byId = new Map<string, NodeGroup>();
  const spokes = new Map<string, number>();
  for (const n of nodes) if (n.hub && n.hub !== n.path) spokes.set(n.hub, (spokes.get(n.hub) ?? 0) + 1);
  for (const n of [...nodes].sort((a, b) => a.path.localeCompare(b.path))) {
    const region = regionOf(n);
    const id = `${region}\u0000${n.area ?? ""}`;
    if (!byId.has(id)) byId.set(id, { id, name: n.area || region, region, members: [], hubs: [] });
    byId.get(id)!.members.push(n.path);
  }
  for (const g of byId.values()) {
    g.hubs = g.members.filter((p) => spokes.has(p)).sort((a, b) => spokes.get(b)! - spokes.get(a)! || a.localeCompare(b));
  }
  return [...byId.values()].sort((a, b) => a.id.localeCompare(b.id));
}

/**
 * A group as a ball (Sean's notes, 2026-11-07, f-graph-spheres): its members packed evenly through
 * a sphere of `radius` around its middle, hubs at the core and the rest outward in the order given.
 * Offsets from the group's center, x across, y up, z deep. The same input gives the same ball.
 */
export function ball(count: number, radius: number): { x: number; y: number; z: number }[] {
  return Array.from({ length: count }, (_, k) => {
    // Equal volume per member: the k-th sits at the radius enclosing k + ½ of them.
    const r = count === 1 ? 0 : radius * Math.cbrt((k + 0.5) / count);
    // Directions on a Fibonacci sphere, so neighbors in the order don't bunch on one side.
    const yy = count === 1 ? 0 : 1 - (2 * (k + 0.5)) / count;
    const ring = Math.sqrt(Math.max(0, 1 - yy * yy));
    const t = k * GOLDEN;
    return { x: r * ring * Math.cos(t), y: r * yy, z: r * ring * Math.sin(t) };
  });
}
