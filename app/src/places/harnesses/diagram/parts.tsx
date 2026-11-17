// The diagram's three parts, as Figma draws them in Unicron (DESIGN-L §4: G7 Graph Node, G8 Graph
// Edge, G9 Minimap). Unicron's code library (@unicron/ui 1.1) doesn't ship them yet, so they live
// here, one file, built only from Unicron's tokens and its Icon, to the components' own specs:
//
//   Graph Node   a 208 × 62 box: a port square each side, a body with the kind's icon and head
//                line, and the title. `Kind=Read|Step|Gate|Tool|Group`; `State=Idle|Ran|Skipped|
//                Blocked|Selected`. L4.3 drew Idle and Selected; L4.4 draws the run states, each
//                with its own icon and head word as well as its colour (SY-42, SY-43).
//   Graph Edge   a 2px line ending in an arrow; the kind is in the dash (context solid, check
//                dotted, tool dashed), never colour alone. `State=Idle|Ran|Pulse`: Pulse is the
//                dot that runs along the route, gone with reduced motion.
//   Minimap      the whole diagram, small, with the part on screen outlined.
//
// When Unicron ships them, this file is what gets replaced.
import { Icon, type IconName } from "@unicron/ui";
import { forwardRef } from "react";
import { NODE_H, NODE_W, minimapScale, pathOf, type Diagram, type DiagramEdge, type DiagramNode, type HarnessEdgeKind, type NodeState, type Point, type View } from "@/lib/harness-diagram";

const ICON: Record<DiagramNode["kind"], IconName> = { read: "document", step: "flow", gate: "rule", tool: "terminal", group: "folder" };

/** A run state's icon and head word: the state never rides on colour alone (Graph Node's spec). */
export const RUN: Partial<Record<NodeState, { icon?: IconName; word: string }>> = {
  ran: { icon: "checkmark--outline", word: "Ran" },
  skipped: { word: "Skipped" },
  blocked: { icon: "warning--alt", word: "Blocked" },
};

/** Each state's port, body and text classes, as Graph Node draws them. */
const LOOK: Record<NodeState, { port: string; body: string; label: string; title: string }> = {
  idle: { port: "border-line-rule", body: "border border-line-rule bg-surface-raised px-3 py-2.5", label: "text-text-label", title: "text-text-body" },
  selected: { port: "border-primary-fill", body: "border-2 border-primary-fill bg-surface-raised px-[11px] py-[9px]", label: "text-primary-text", title: "text-text-body" },
  ran: { port: "border-running", body: "border-2 border-running bg-surface-raised px-[11px] py-[9px]", label: "text-text-label", title: "text-text-body" },
  skipped: { port: "border-line-rule", body: "border border-dashed border-line-rule bg-surface-ground px-3 py-2.5", label: "text-text-faint", title: "text-text-faint" },
  blocked: { port: "border-critical-fill", body: "border-2 border-critical-fill bg-critical-soft px-[11px] py-[9px]", label: "text-critical-text", title: "text-text-body" },
};

/** Graph Edge's dashes: context solid, check dotted, tool call dashed (the component's own pattern). */
export const DASH: Record<HarnessEdgeKind, string | undefined> = { context: undefined, check: "2 4", tool: "4 4" };

/** Graph Node. A button: choosing a node selects it, and choosing a group opens it. */
export const GraphNode = forwardRef<HTMLButtonElement, {
  d: DiagramNode;
  state: NodeState;
  /** The roving tab stop: only one node is in the tab order. */
  tabbable: boolean;
  name: string;
  describedBy: string;
  onChoose: () => void;
  onFocus: () => void;
}>(function GraphNode({ d, state, tabbable, name, describedBy, onChoose, onFocus }, ref) {
  const selected = state === "selected";
  const look = LOOK[state];
  const run = RUN[state];
  const port = `size-2 shrink-0 border-[1.5px] bg-surface-ground ${look.port}`;
  return (
    <button
      ref={ref}
      type="button"
      data-node={d.id}
      data-kind={d.kind}
      data-state={state}
      data-run={run ? state : undefined}
      tabIndex={tabbable ? 0 : -1}
      aria-label={name}
      aria-describedby={describedBy}
      aria-pressed={d.kind === "group" ? undefined : selected}
      aria-expanded={d.kind === "group" ? false : undefined}
      title={d.title}
      onClick={onChoose}
      onFocus={onFocus}
      className="group/node absolute flex items-center text-left outline-none"
      style={{ left: d.x, top: d.y, width: NODE_W, height: NODE_H }}
    >
      <span aria-hidden className={port} />
      <span
        className={`flex min-w-0 flex-1 flex-col gap-1 self-stretch overflow-hidden rounded-sm group-focus-visible/node:ring-2 group-focus-visible/node:ring-ring ${look.body} ${
          d.kind === "group" ? "shadow-[3px_3px_0_0_var(--color-line-rule)]" : ""
        }`}
      >
        <span className={`flex items-center gap-1.5 overflow-hidden ${look.label}`}>
          <Icon name={run?.icon ?? ICON[d.kind]} size={16} />
          <span className="type-overline min-w-0 flex-1 truncate">{run ? `${d.label} // ${run.word}` : d.label}</span>
        </span>
        {/* A space between the head line and the title, so the two read as words (axe's label-content-name-mismatch). */}{" "}
        <span className={`type-ui truncate ${look.title}`}>{d.title}</span>
      </span>
      <span aria-hidden className={port} />
    </button>
  );
});

/** The arrow at an edge's end, pointing along its last segment (Graph Edge's 7.5 × 8.66 head). */
function arrow(points: Point[]): string {
  const [x, y] = points[points.length - 1];
  const [px, py] = points[points.length - 2];
  const ux = Math.sign(x - px);
  const uy = Math.sign(y - py);
  const [bx, by] = [x - ux * 7.5, y - uy * 7.5];
  const [nx, ny] = [-uy * 4.33, ux * 4.33];
  return `M${x} ${y} L${bx + nx} ${by + ny} L${bx - nx} ${by - ny} Z`;
}

/** The route a little short of its end, so the line stops under the arrow. */
function shortened(points: Point[]): Point[] {
  const out = points.map((p) => [...p] as Point);
  const [x, y] = out[out.length - 1];
  const [px, py] = out[out.length - 2];
  out[out.length - 1] = [x - Math.sign(x - px) * 2, y - Math.sign(y - py) * 2];
  return out;
}

/** Graph Edge, as an SVG group inside the diagram's one SVG. The words for it are in the edge list. */
export function GraphEdge({ e, state }: { e: DiagramEdge; state: "idle" | "ran" | "pulse" }) {
  const tone = state === "ran" ? "stroke-running fill-running" : state === "pulse" ? "stroke-text-label fill-text-label" : "stroke-line-rule fill-line-rule";
  return (
    <g data-edge={e.id} data-kind={e.kind} data-state={state} className={tone}>
      <path d={pathOf(shortened(e.points))} fill="none" strokeWidth={2} strokeDasharray={DASH[e.kind]} strokeLinejoin="round" />
      <path d={arrow(e.points)} stroke="none" />
    </g>
  );
}

/** Graph Edge's pulse: a dot on the edge's route, outside the SVG so CSS can move it (app-extension.css). */
export function EdgePulse({ e, tone }: { e: DiagramEdge; tone?: "run" }) {
  return <span aria-hidden className="sy-edge-pulse" data-tone={tone} style={{ offsetPath: `path("${pathOf(e.points)}")` }} />;
}

/** A short edge of each kind, for the legend (Graph Edge at 36 × 24). */
export function EdgeSample({ kind }: { kind: HarnessEdgeKind }) {
  return (
    <svg aria-hidden width={36} height={24} viewBox="0 0 36 24" className="shrink-0 stroke-line-rule fill-line-rule">
      <path d="M0 11H24" fill="none" strokeWidth={2} strokeDasharray={DASH[kind]} />
      <path d="M26 12L18.5 16.33V7.67Z" stroke="none" />
    </svg>
  );
}

/** Minimap: every box, small, and the part on screen outlined. Choosing a spot moves the view there. */
export function Minimap({ dg, view, viewW, viewH, onCentre }: { dg: Diagram; view: View; viewW: number; viewH: number; onCentre: (x: number, y: number) => void }) {
  const W = 200;
  const H = 120;
  const { s, ox, oy } = minimapScale(dg.width, dg.height, W, H);
  // The viewport in canvas pixels, then in the minimap's.
  const vx = -view.x / view.k;
  const vy = -view.y / view.k;
  const vw = viewW / view.k;
  const vh = viewH / view.k;
  const centre = (ev: React.PointerEvent<HTMLDivElement>) => {
    if (ev.buttons !== 1 && ev.type !== "pointerdown") return;
    const r = ev.currentTarget.getBoundingClientRect();
    onCentre((ev.clientX - r.left - ox) / s, (ev.clientY - r.top - oy) / s);
  };
  return (
    <div
      aria-hidden
      data-minimap
      onPointerDown={(ev) => {
        ev.stopPropagation();
        ev.currentTarget.setPointerCapture(ev.pointerId);
        centre(ev);
      }}
      onPointerMove={centre}
      className="absolute bottom-4 left-4 h-[120px] w-[200px] cursor-pointer overflow-hidden rounded-sm border border-line-rule bg-surface-ground"
    >
      {dg.nodes.map((d) => (
        <span key={d.id} className="absolute bg-line-rule" style={{ left: ox + d.x * s, top: oy + d.y * s, width: Math.max(2, NODE_W * s), height: Math.max(2, NODE_H * s) }} />
      ))}
      <span
        className="absolute border-[1.5px] border-primary-fill"
        style={{ left: ox + vx * s, top: oy + vy * s, width: vw * s, height: vh * s }}
      />
    </div>
  );
}

