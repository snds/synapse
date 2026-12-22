// The graph's layout, filters and edge styles (Stage 2 item 10). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { GraphNode } from "../generated/GraphNode";
import { ball, describeEdges, edgeShown, edgeStyle, findMatches, groupsOf, heightOf, layout, linkedPaths, nodeRadius, oklchToHex, regionOf, visible } from "./graph.ts";

function node(path: string, extra: Partial<GraphNode> = {}): GraphNode {
  return { path, label: path.split("/").pop()!, node_type: "note", tier: null, domain: null, area: null, hub: null, modified: 0, issues: 0, ...extra };
}

/** Three regions; one with two areas, hubs with spokes, and loose files. */
function sample(): GraphNode[] {
  const nodes: GraphNode[] = [];
  for (const area of ["color", "type"]) {
    const hub = `03-skills/${area}-hub/SKILL.md`;
    nodes.push(node(hub, { node_type: "skill", domain: "design", area, tier: "hub" }));
    for (let k = 0; k < 12; k++) nodes.push(node(`03-skills/${area}-${k}/SKILL.md`, { node_type: "skill", domain: "design", area, hub }));
  }
  for (let k = 0; k < 80; k++) nodes.push(node(`06-context/memory/m${k}.md`));
  for (let k = 0; k < 20; k++) nodes.push(node(`08-knowledge/k${k}.md`, { node_type: "knowledge" }));
  return nodes;
}

const dist = (a: { x: number; y: number }, b: { x: number; y: number }) => Math.hypot(a.x - b.x, a.y - b.y);

test("layout: every node placed, none on top of another, the same every time", () => {
  const nodes = sample();
  const at = layout(nodes);
  assert.equal(at.size, nodes.length);
  const pts = [...at.values()];
  let min = Infinity;
  for (let i = 0; i < pts.length; i++) for (let j = i + 1; j < pts.length; j++) min = Math.min(min, dist(pts[i], pts[j]));
  assert.ok(min > 0.5, `closest pair ${min}`);
  assert.deepEqual([...layout(nodes)], [...at], "deterministic");
});

test("layout: spokes ring their hub, and regions keep apart", () => {
  const nodes = sample();
  const at = layout(nodes);
  const hub = at.get("03-skills/color-hub/SKILL.md")!;
  const ring = nodes.filter((n) => n.hub === "03-skills/color-hub/SKILL.md").map((n) => dist(at.get(n.path)!, hub));
  assert.ok(Math.max(...ring) - Math.min(...ring) < 1e-9, "one ring");
  // The closest two nodes of different regions are further apart than nodes within one.
  const byRegion = new Map<string, { x: number; y: number }[]>();
  for (const n of nodes) byRegion.set(regionOf(n), [...(byRegion.get(regionOf(n)) ?? []), at.get(n.path)!]);
  const regions = [...byRegion.values()];
  let across = Infinity;
  for (let i = 0; i < regions.length; i++)
    for (let j = i + 1; j < regions.length; j++)
      for (const a of regions[i]) for (const b of regions[j]) across = Math.min(across, dist(a, b));
  assert.ok(across >= 2, `regions ${across} apart`);
});

test("layout: chains and cycles of hubs still place every node", () => {
  const hub = (path: string, h: string | null) => node(path, { domain: "d", hub: h });
  const nodes = [
    hub("a/root.md", null),
    hub("a/mid.md", "a/root.md"),
    hub("a/leaf.md", "a/mid.md"),
    hub("a/x.md", "a/y.md"),
    hub("a/y.md", "a/x.md"),
    hub("a/self.md", "a/self.md"),
    hub("a/elsewhere.md", "b/missing.md"),
  ];
  const at = layout(nodes);
  assert.equal(at.size, nodes.length, [...at.keys()].join(", "));
  const root = at.get("a/root.md")!;
  assert.ok(Math.abs(dist(at.get("a/mid.md")!, root) - dist(at.get("a/leaf.md")!, root)) < 1e-9, "a chain shares the root's ring");
});

test("regions, filters and edge styles", () => {
  assert.equal(regionOf(node("06-context/a.md")), "06-context");
  assert.equal(regionOf(node("AGENTS.md")), "(root)");
  assert.equal(regionOf(node("x/y.md", { domain: "design" })), "design");
  const n = node("08-knowledge/k.md", { node_type: "knowledge", modified: 1000, issues: 2 });
  const now = 1000 + 3 * 86400;
  assert.ok(visible(n, { types: [] }, now));
  assert.ok(!visible(n, { types: ["skill"] }, now));
  assert.ok(visible(n, { types: [], days: 7, issues: true, region: "08-knowledge", query: "K.MD" }, now));
  assert.ok(!visible(n, { types: [], days: 1 }, now));
  assert.equal(edgeStyle("hub").arrow, true);
  assert.equal(edgeStyle("link").arrow, false);
  assert.equal(edgeStyle("some_new-kind").words, "some new kind");
  const d = describeEdges("a", [{ source: "a", target: "b", kind: "hub" }, { source: "c", target: "a", kind: "link" }], (p) => p.toUpperCase());
  assert.deepEqual(d, { out: ["is a spoke of B"], in: ["C links to this"] });
});

test("OKLCH to hex", () => {
  assert.equal(oklchToHex(1, 0, 0), "#ffffff");
  assert.equal(oklchToHex(0, 0, 0), "#000000");
  assert.equal(oklchToHex(0.6279554, 0.2576833, 29.2338851), "#ff0000");
});

test("3D heights: a load chain climbs, recent work stands out, and flat is the 2D map", () => {
  const node = (tier: string | null, modified = 0) =>
    ({ path: "x", label: "x", node_type: tier ? "skill" : "note", tier, domain: null, area: null, hub: null, modified, issues: 0 });
  const now = 1_800_000_000;
  const h = (n: ReturnType<typeof node>) => heightOf(n, "structure", now);
  assert.ok(h(node("foundation")) > h(node("cross-cutting")));
  assert.ok(h(node("cross-cutting")) > h(node("hub")));
  assert.ok(h(node("hub")) > h(node("spoke")));
  assert.ok(h(node("spoke")) > h(node(null)));
  assert.equal(h(node(null)), 0);
  const r = (days: number) => heightOf(node(null, now - days * 86_400), "recency", now);
  assert.ok(r(0) > r(7) && r(7) > r(90) && r(90) > r(364));
  assert.equal(r(400), 0);
  assert.equal(heightOf(node(null, 0), "recency", now), 0, "no date stays on the ground");
});

test("legend: a hidden type hides its files, a hidden kind its edges", () => {
  const skill = node("03-skills/a/SKILL.md", { node_type: "skill" });
  const note = node("06-context/n.md");
  const f = { types: [], hidden: ["skill"], hiddenEdges: ["link"] };
  assert.equal(visible(skill, f, 0), false);
  assert.equal(visible(note, f, 0), true);
  assert.equal(edgeShown("link", f), false);
  assert.equal(edgeShown("hub", f), true);
  assert.equal(edgeShown("link", { types: [] }), true);
});

test("find: names that match come before paths that do, the exact name first", () => {
  const nodes = [
    node("08-knowledge/colour/notes.md"),
    node("03-skills/colour-theory/SKILL.md", { label: "colour-theory" }),
    node("06-context/my-colour.md"),
    node("06-context/colour.md"),
    node("06-context/other.md"),
  ];
  assert.deepEqual(findMatches(nodes, " Colour ").map((n) => n.path), [
    "06-context/colour.md",
    "03-skills/colour-theory/SKILL.md",
    "06-context/my-colour.md",
    "08-knowledge/colour/notes.md",
  ]);
  assert.deepEqual(findMatches(nodes, "  "), []);
  const numbered = ["note-10", "note-2", "note-1"].map((n) => node(`06-context/${n}.md`, { label: n }));
  assert.deepEqual(findMatches(numbered, "note").map((n) => n.label), ["note-1", "note-2", "note-10"]);
});

test("size: more links, a bigger node, up to a cap", () => {
  assert.ok(nodeRadius(0) < nodeRadius(10));
  assert.ok(nodeRadius(10) < nodeRadius(100));
  assert.equal(nodeRadius(10_000), 1.1);
});

test("each area is a group, its hubs first; a ball packs its members inside its radius (f-graph-spheres)", () => {
  const n = (path: string, extra: Partial<GraphNode> = {}): GraphNode =>
    ({ path, label: path, node_type: "skill", tier: null, domain: "design", area: "color", hub: null, ...extra }) as GraphNode;
  const groups = groupsOf([
    n("a.md", { hub: "h.md" }),
    n("b.md", { hub: "h.md" }),
    n("h.md"),
    n("x.md", { area: "type" }),
  ]);
  assert.deepEqual(groups.map((g) => [g.name, g.region, g.members.length, g.hubs]), [
    ["color", "design", 3, ["h.md"]],
    ["type", "design", 1, []],
  ]);
  const pts = ball(50, 4);
  assert.equal(pts.length, 50);
  assert.ok(pts.every((p) => Math.hypot(p.x, p.y, p.z) <= 4 + 1e-9), "inside the sphere");
  assert.ok(Math.hypot(pts[0].x, pts[0].y, pts[0].z) < Math.hypot(pts[49].x, pts[49].y, pts[49].z), "the first (hubs) sit nearer the core");
  assert.deepEqual(ball(1, 4), [{ x: 0, y: 0, z: 0 }]);
});

test("the no-links filter keeps only files no link touches, either end", () => {
  const n = (path: string) => ({ path, label: path, node_type: "note", tier: null, domain: null, area: null, hub: null, modified: 0, issues: 0 });
  const linked = linkedPaths([{ source: "a.md", target: "b.md", kind: "link" }]);
  assert.deepEqual(["a.md", "b.md", "c.md"].filter((p) => visible(n(p), { types: [], unlinked: true }, 0, linked)), ["c.md"]);
});
