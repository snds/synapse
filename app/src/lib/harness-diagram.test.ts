// The harness diagram (Stage L L4.3, SY-41): L4.2's places kept when nothing is collapsed,
// collapsed groups as one node, routes that never run through a node, the words a screen reader
// says, arrow-key moves, and the view's sums.
import assert from "node:assert/strict";
import { test } from "node:test";
import { sampleHarnessGraphs, sampleLargeHarnessGraph } from "../mock/harness-graphs.ts";
import {
  NODE_H, NODE_W, ZOOM, collapsible, connectionWords, diagram, edgeName, fit, minimapScale, neighbour, nodeLabel, nodeName, overflows, pathOf, reveal, startCollapsed,
  zoomAbout, type Diagram, type DiagramNode, type HarnessGraph,
} from "./harness-diagram.ts";

const ALL: [string, HarnessGraph][] = [...Object.entries(sampleHarnessGraphs), ["large", sampleLargeHarnessGraph]];

/** Does a horizontal or vertical segment pass through a node's box (its edge doesn't count)? */
function crosses(d: DiagramNode, [x1, y1]: [number, number], [x2, y2]: [number, number]): boolean {
  const [l, r, t, b] = [d.x, d.x + NODE_W, d.y, d.y + NODE_H];
  if (y1 === y2) return y1 > t && y1 < b && Math.max(x1, x2) > l && Math.min(x1, x2) < r;
  return x1 > l && x1 < r && Math.max(y1, y2) > t && Math.min(y1, y2) < b;
}

/** What X11 asks of a drawn diagram, here after collapsing: placed, apart, routed clear of every box. */
function assertDraws(g: Diagram, at: string) {
  for (const [i, a] of g.nodes.entries()) {
    assert.ok(a.x >= 0 && a.y >= 0 && a.x + NODE_W <= g.width && a.y + NODE_H <= g.height, `${at}: ${a.id} inside`);
    for (const b of g.nodes.slice(i + 1)) {
      const apart = a.x + NODE_W <= b.x || b.x + NODE_W <= a.x || a.y + NODE_H <= b.y || b.y + NODE_H <= a.y;
      assert.ok(apart, `${at}: ${a.id} and ${b.id} overlap`);
    }
  }
  for (const e of g.edges) {
    for (let i = 1; i < e.points.length; i++) {
      const [p, q] = [e.points[i - 1], e.points[i]];
      assert.ok(p[0] === q[0] || p[1] === q[1], `${at}: ${e.id} is orthogonal`);
      for (const d of g.nodes) assert.ok(!crosses(d, p, q), `${at}: ${e.id} runs through ${d.id}`);
      assert.ok(Math.max(p[0], q[0]) <= g.width && Math.max(p[1], q[1]) <= g.height, `${at}: ${e.id} stays on the canvas`);
    }
  }
}

test("with nothing collapsed, every node sits where L4.2 placed it", () => {
  for (const [id, g] of ALL) {
    const d = diagram(g, new Set());
    assert.equal(d.nodes.length, g.nodes.length, id);
    assert.equal(d.height, g.height, id);
    for (const n of g.nodes) {
      const at = d.nodes.find((x) => x.id === n.id)!;
      assert.deepEqual([at.x, at.y, at.column, at.row], [n.place.x, n.place.y, n.place.column, n.place.row], `${id}: ${n.id}`);
    }
    assert.equal(d.edges.length, g.edges.length, id);
  }
});

test("every harness draws clear, open and as it starts", () => {
  for (const [id, g] of ALL) {
    assertDraws(diagram(g, new Set()), `${id} open`);
    assertDraws(diagram(g, startCollapsed(g)), `${id} as it starts`);
    assertDraws(diagram(g, new Set(collapsible(g).map((gr) => gr.id))), `${id} all closed`);
  }
});

test("a gate's tool below other gates is reached round the side, not through them", () => {
  const g = sampleHarnessGraphs["design-system.component-spec"];
  const d = diagram(g, new Set());
  const e = d.edges.find((x) => x.id === "gate:c2>tool:ds.spec-anatomy")!;
  assert.equal(e.shape, "around");
  assert.ok(d.width > g.width, "the lanes widen the canvas");
  // The lanes are one apiece, so no two run down the same line.
  const lanes = d.edges.filter((x) => x.shape === "around").map((x) => x.points[1][0]);
  assert.equal(new Set(lanes).size, lanes.length);
  // The work into the self-check is straight down, as drawn.
  assert.equal(d.edges.find((x) => x.id === "step:work>step:self-check")!.shape, "down");
});

test("a collapsed group is one node where its first member was, and the column closes up", () => {
  const g = sampleLargeHarnessGraph;
  const closed = startCollapsed(g);
  assert.ok(closed.has("group:gate:measured"));
  const d = diagram(g, closed);
  const group = d.nodes.find((x) => x.id === "group:gate:measured")!;
  assert.equal(group.kind, "group");
  assert.equal(group.of, "gate");
  assert.equal(group.count, 13);
  assert.equal(group.label, "13 gates");
  assert.equal(d.nodes.filter((x) => x.group?.id === "group:gate:measured" && x.kind !== "group").length, 0);
  // Its members' edges are the group's, once each.
  const into = d.edges.filter((e) => e.to === group.id);
  assert.deepEqual(into.map((e) => [e.kind, e.from]), [["check", "step:self-check"]]);
  assert.ok(d.edges.filter((e) => e.from === group.id).every((e) => e.kind === "tool"));
  assert.ok(d.height < g.height, "closing gates makes the canvas shorter");
  // A one-member group never collapses.
  assert.equal(collapsible(g).some((gr) => gr.members.length < 2), false);
});

test("the words: head lines, names and edges", () => {
  const g = sampleHarnessGraphs["design-system.component-spec"];
  const d = diagram(g, startCollapsed(g));
  const tool = g.nodes.find((n) => n.id === "tool:ds.spec-anatomy")!;
  assert.equal(nodeLabel(tool), "Tool // missing");
  assert.equal(nodeLabel(g.nodes.find((n) => n.id === "step:work")!), "Step");
  const work = d.nodes.find((x) => x.id === "step:work")!;
  assert.equal(nodeName(work), "Step: Make the component spec");
  assert.equal(nodeName(d.nodes.find((x) => x.id === "group:read:missing")!), "Group of 9 reads: Missing here, closed");
  assert.equal(connectionWords(d, "step:work"), "context from design-system-ops skill; context to Self-check.");
  assert.match(connectionWords(d, "step:self-check"), /^context from \d+ nodes; check to \d+ nodes\.$/);
  const e = d.edges.find((x) => x.id === "step:work>step:self-check")!;
  assert.equal(edgeName(d, e), "Context: Make the component spec to Self-check");
  assert.equal(pathOf([[0, 1], [2, 1], [2, 5]]), "M0 1 L2 1 L2 5");
});

test("arrow keys move to the nearest node that way", () => {
  const g = sampleHarnessGraphs["design-system.component-spec"];
  const d = diagram(g, new Set());
  assert.equal(neighbour(d.nodes, "step:work", "down"), "step:self-check");
  assert.equal(neighbour(d.nodes, "step:self-check", "up"), "step:work");
  assert.equal(neighbour(d.nodes, "gate:c1", "down"), "gate:c2");
  assert.equal(d.nodes.find((x) => x.id === neighbour(d.nodes, "step:work", "right"))?.column, 2);
  assert.equal(d.nodes.find((x) => x.id === neighbour(d.nodes, "step:work", "left"))?.column, 0);
  assert.equal(neighbour(d.nodes, d.nodes[0].id, "left"), undefined);
  assert.equal(neighbour(d.nodes, "nowhere", "down"), d.nodes[0].id);
});

test("the view: fit, zoom about a point, reveal a node, the minimap", () => {
  const v = fit(800, 1600, 800, 600);
  assert.ok(v.k < 1 && v.k >= ZOOM.min);
  assert.equal(fit(200, 100, 800, 600).k, 1, "never larger than life");
  const z = zoomAbout({ x: 10, y: 20, k: 1 }, 2, 110, 120);
  assert.deepEqual(z, { x: -90, y: -80, k: 2 });
  assert.equal(zoomAbout({ x: 0, y: 0, k: ZOOM.max }, 2, 0, 0).k, ZOOM.max);
  const node = { x: 1000, y: 0 } as DiagramNode;
  const r = reveal({ x: 0, y: 0, k: 1 }, node, 800, 600);
  assert.equal(r.x, 800 - 24 - 1000 - NODE_W);
  assert.equal(overflows({ x: 0, y: 0, k: 1 }, 700, 500, 800, 600), false);
  assert.equal(overflows({ x: 0, y: 0, k: 1 }, 900, 500, 800, 600), true);
  const m = minimapScale(1000, 500, 200, 120);
  assert.ok(1000 * m.s <= 184 && 500 * m.s <= 104);
});
