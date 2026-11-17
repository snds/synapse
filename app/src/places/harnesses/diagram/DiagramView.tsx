// Harnesses › a harness's diagram, design view (Stage L L4.3; Figma "Synapse — Stage L designs",
// page 05 Harnesses, SY-41 `8:13452`). `/harnesses?tab=diagram&harness=<id>`, opened from the
// catalog's harness sheet. It draws L4.2's `harness_graph`: what the harness reads, its steps, its
// gates, and the tools the gates call, left to right, built from the files and never laid out by
// hand (D248, X11).
//
// Above the canvas: Design / Last run (the run view is L4.4's) and the legend, which names each
// edge kind in words. On the canvas: drag or scroll to pan, pinch or Ctrl-scroll to zoom, and the
// zoom buttons. Large harnesses start with groups closed; a closed group opens when chosen, and the
// Groups menu opens or closes any of them. The minimap shows when the diagram runs past the canvas.
// By keyboard, Tab reaches one node and the arrow keys move between nodes. Each node's name says
// what it is, its description says where its edges come from and go to, and every edge is listed
// in words for a screen reader. Choosing a node selects it, its edges draw stronger and a dot runs
// along them; with reduced motion there is no dot. The node side panel (SY-41's right column) is
// L4.7's: `HarnessCanvas` hands it the chosen node through `onSelect`.
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Button, DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuGroup, DropdownMenuLabel, DropdownMenuTrigger, EmptyState,
  IconButton, ToggleGroup, ToggleGroupItem, useReducedMotion,
} from "@unicron/ui";
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  LEGEND, ZOOM, collapsible, connectionWords, diagram, edgeName, fit, neighbour, nodeName, overflows, reveal, startCollapsed, zoomAbout,
  type Direction, type HarnessGraph, type NodeState, type View,
} from "@/lib/harness-diagram";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";
import { harnessCatalogQuery, harnessGraphQuery } from "@/shared/queries";
import { EdgePulse, EdgeSample, GraphEdge, GraphNode, Minimap } from "./parts";

const KEYS: Record<string, Direction> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };

/** The legend: each edge kind drawn and named. */
function Legend() {
  return (
    <ul aria-label="Edge kinds" className="flex flex-wrap items-center gap-x-4 gap-y-2">
      {LEGEND.map((l) => (
        <li key={l.kind} className="flex items-center gap-4">
          <EdgeSample kind={l.kind} />
          <span className="type-caption text-text-secondary">{l.words}</span>
        </li>
      ))}
    </ul>
  );
}

/**
 * The canvas: the diagram with pan, zoom, keyboard moves and the minimap. `states` gives a node a
 * Graph Node state (L4.4's run states); with none, a node is Idle, or Selected when chosen.
 */
export function HarnessCanvas({ graph, states, onSelect }: { graph: HarnessGraph; states?: Record<string, NodeState>; onSelect?: (id: string | undefined) => void }) {
  const base = useId();
  const still = useReducedMotion();
  const [collapsed, setCollapsed] = useState(() => startCollapsed(graph));
  const dg = useMemo(() => diagram(graph, collapsed), [graph, collapsed]);
  const groups = useMemo(() => collapsible(graph), [graph]);
  const [focus, setFocus] = useState<string | undefined>();
  const [selected, setSelected] = useState<string | undefined>();
  const viewport = useRef<HTMLDivElement>(null);
  const nodes = useRef(new Map<string, HTMLButtonElement>());
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [view, setView] = useState<View>({ x: 0, y: 0, k: 1 });
  const fitted = useRef<string | null>(null);

  // A new harness starts with its own groups closed, nothing chosen.
  useEffect(() => {
    setCollapsed(startCollapsed(graph));
    setSelected(undefined);
    setFocus(undefined);
  }, [graph]);

  // The viewport's size, live.
  useLayoutEffect(() => {
    const el = viewport.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    setSize({ w: el.clientWidth, h: el.clientHeight });
    return () => ro.disconnect();
  }, []);

  // Fit once per harness, when the viewport has a size.
  useEffect(() => {
    if (!size.w || fitted.current === graph.hash) return;
    fitted.current = graph.hash;
    setView(fit(dg.width, dg.height, size.w, size.h));
  }, [size, dg, graph.hash]);

  const fitAll = useCallback(() => setView(fit(dg.width, dg.height, size.w, size.h)), [dg, size]);
  const zoom = useCallback((factor: number) => setView((v) => zoomAbout(v, factor, size.w / 2, size.h / 2)), [size]);

  // Scroll pans; Ctrl- or Cmd-scroll (and a trackpad pinch, which arrives as one) zooms at the pointer.
  useEffect(() => {
    const el = viewport.current;
    if (!el) return;
    const onWheel = (ev: WheelEvent) => {
      ev.preventDefault();
      if (ev.ctrlKey || ev.metaKey) {
        const r = el.getBoundingClientRect();
        setView((v) => zoomAbout(v, Math.exp(-ev.deltaY / 200), ev.clientX - r.left, ev.clientY - r.top));
      } else {
        setView((v) => ({ ...v, x: v.x - ev.deltaX, y: v.y - ev.deltaY }));
      }
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  // Dragging the background pans.
  const drag = useRef<{ x: number; y: number } | null>(null);
  const onPointerDown = (ev: React.PointerEvent<HTMLDivElement>) => {
    if (ev.button !== 0 || (ev.target as HTMLElement).closest("button,[data-minimap],[data-tools]")) return;
    drag.current = { x: ev.clientX, y: ev.clientY };
    ev.currentTarget.setPointerCapture(ev.pointerId);
  };
  const onPointerMove = (ev: React.PointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    drag.current = { x: ev.clientX, y: ev.clientY };
    setView((v) => ({ ...v, x: v.x + ev.clientX - d.x, y: v.y + ev.clientY - d.y }));
  };
  const onPointerUp = () => {
    drag.current = null;
  };

  const tabStop = focus && dg.nodes.some((d) => d.id === focus) ? focus : dg.nodes[0]?.id;

  /** Move the keyboard to a node, and pan just enough to show it. */
  const moveTo = (id: string | undefined) => {
    const d = dg.nodes.find((n) => n.id === id);
    if (!d) return;
    setFocus(d.id);
    setView((v) => reveal(v, d, size.w, size.h));
    nodes.current.get(d.id)?.focus({ preventScroll: true });
  };

  // After a group opens or closes, the keyboard stays where it was asked to go.
  const pending = useRef<string | undefined>(undefined);
  useEffect(() => {
    if (pending.current) {
      const id = pending.current;
      pending.current = undefined;
      moveTo(id);
    }
  });

  const choose = (id: string) => {
    const d = dg.nodes.find((n) => n.id === id);
    if (!d) return;
    if (d.kind === "group" && d.group) {
      pending.current = d.group.members[0];
      setCollapsed((c) => {
        const next = new Set(c);
        next.delete(d.group!.id);
        return next;
      });
      return;
    }
    const next = selected === id ? undefined : id;
    setSelected(next);
    onSelect?.(next);
  };

  const onKeyDown = (ev: React.KeyboardEvent<HTMLDivElement>) => {
    if (ev.altKey || ev.ctrlKey || ev.metaKey) return;
    const dir = KEYS[ev.key];
    if (dir) {
      ev.preventDefault();
      moveTo(neighbour(dg.nodes, tabStop ?? "", dir));
    } else if (ev.key === "Home" || ev.key === "End") {
      ev.preventDefault();
      moveTo(ev.key === "Home" ? dg.nodes[0]?.id : dg.nodes.at(-1)?.id);
    } else if (ev.key === "+" || ev.key === "=") {
      ev.preventDefault();
      zoom(ZOOM.step);
    } else if (ev.key === "-") {
      ev.preventDefault();
      zoom(1 / ZOOM.step);
    } else if (ev.key === "0") {
      ev.preventDefault();
      fitAll();
    } else if (ev.key === "Escape" && selected) {
      ev.preventDefault();
      setSelected(undefined);
      onSelect?.(undefined);
    }
  };

  const stateOf = (id: string): NodeState => (selected === id ? "selected" : (states?.[id] ?? "idle"));
  const pulsing = (e: { from: string; to: string }) => !!selected && (e.from === selected || e.to === selected);
  const showMap = size.w > 0 && overflows(view, dg.width, dg.height, size.w, size.h);
  const hint = `${base}-hint`;

  return (
    <div className="relative flex min-h-[480px] flex-1 overflow-hidden rounded-sm border border-line-rule bg-surface-raised">
      <p id={hint} className="sr-only">
        Arrow keys move between nodes. Enter selects a node or opens a group. Plus and minus zoom; zero shows it all.
      </p>
      <div
        ref={viewport}
        role="group"
        aria-roledescription="diagram"
        aria-label={`${graph.title}: ${dg.nodes.length} nodes, ${dg.edges.length} edges`}
        aria-describedby={hint}
        onKeyDown={onKeyDown}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        className="relative flex-1 cursor-grab touch-none select-none overflow-hidden active:cursor-grabbing"
      >
        <div className="absolute left-0 top-0 origin-top-left" style={{ width: dg.width, height: dg.height, transform: `translate(${view.x}px, ${view.y}px) scale(${view.k})` }}>
          <svg aria-hidden width={dg.width} height={dg.height} className="absolute left-0 top-0 overflow-visible">
            {dg.edges.map((e) => (
              <GraphEdge key={e.id} e={e} state={pulsing(e) ? "pulse" : "idle"} />
            ))}
          </svg>
          {!still && dg.edges.filter(pulsing).map((e) => <EdgePulse key={e.id} e={e} />)}
          {dg.nodes.map((d, i) => (
            <GraphNode
              key={d.id}
              ref={(el) => {
                if (el) nodes.current.set(d.id, el);
                else nodes.current.delete(d.id);
              }}
              d={d}
              state={stateOf(d.id)}
              tabbable={d.id === tabStop}
              name={nodeName(d)}
              describedBy={`${base}-n${i}`}
              onChoose={() => choose(d.id)}
              onFocus={() => setFocus(d.id)}
            />
          ))}
        </div>
        <div className="sr-only">
          {dg.nodes.map((d, i) => (
            <span key={d.id} id={`${base}-n${i}`}>
              {connectionWords(dg, d.id)}
            </span>
          ))}
          <ul aria-label="Edges">
            {dg.edges.map((e) => (
              <li key={e.id}>{edgeName(dg, e)}</li>
            ))}
          </ul>
        </div>
        {showMap && (
          <Minimap
            dg={dg}
            view={view}
            viewW={size.w}
            viewH={size.h}
            onCentre={(x, y) => setView((v) => ({ ...v, x: size.w / 2 - x * v.k, y: size.h / 2 - y * v.k }))}
          />
        )}
      </div>
      <div data-tools className="absolute right-2 top-2 flex items-center gap-1 rounded-sm border border-line-rule bg-surface-ground p-0.5">
        {groups.length > 0 && (
          <DropdownMenu>
            <DropdownMenuTrigger render={<IconButton label="Groups" icon="folder" size="icon-sm" />} />
            <DropdownMenuContent align="end" width="auto">
              <DropdownMenuGroup>
                <DropdownMenuLabel>Open groups</DropdownMenuLabel>
                {groups.map((gr) => (
                  <DropdownMenuCheckboxItem
                    key={gr.id}
                    checked={!collapsed.has(gr.id)}
                    onCheckedChange={(open: boolean) =>
                      setCollapsed((c) => {
                        const next = new Set(c);
                        if (open) next.delete(gr.id);
                        else next.add(gr.id);
                        return next;
                      })
                    }
                  >
                    {gr.title} ({gr.members.length})
                  </DropdownMenuCheckboxItem>
                ))}
              </DropdownMenuGroup>
            </DropdownMenuContent>
          </DropdownMenu>
        )}
        <IconButton label="Zoom out" icon="subtract" size="icon-sm" shortcut="−" disabled={view.k <= ZOOM.min} onClick={() => zoom(1 / ZOOM.step)} />
        <IconButton label="Zoom in" icon="add" size="icon-sm" shortcut="+" disabled={view.k >= ZOOM.max} onClick={() => zoom(ZOOM.step)} />
        <IconButton label="Show it all" icon="fit-to-screen" size="icon-sm" shortcut="0" onClick={fitAll} />
      </div>
    </div>
  );
}

export function DiagramView({ harness }: { harness?: string }) {
  const q = useQuery({ ...harnessGraphQuery(harness ?? ""), enabled: !!harness });
  const catalog = useQuery(harnessCatalogQuery);
  const g = q.data;
  // The copy the gate reads is the one drawn: the workspace's file when there is one.
  const used = catalog.data?.entries.find((e) => e.id === harness && e.used);
  const builtFrom = used?.origin.path ?? (used ? `the ${used.origin.source === "library" ? "library" : used.origin.source}` : undefined);
  const back = <Button variant="ghost" size="sm" nativeButton={false} render={<Link to="/harnesses" search={{ harness }} />}>All harnesses</Button>;
  return (
    <AppFrameColumn>
      <div className="flex h-full min-h-0 flex-col gap-4 pb-6">
        <PlaceHead
          overline="Harnesses // Diagram"
          title={g?.title ?? harness ?? "Diagram"}
          actions={back}
          below={
            <div className="flex flex-wrap items-center gap-x-8 gap-y-3">
              <ToggleGroup spacing={0} variant="outline" aria-label="Which view" value={["design"]}>
                <ToggleGroupItem value="design">Design</ToggleGroupItem>
                <ToggleGroupItem value="last-run" disabled>
                  Last run
                </ToggleGroupItem>
              </ToggleGroup>
              <Legend />
            </div>
          }
        />
        {!harness ? (
          <AppFrameInset>
            <EmptyState overline="Diagram // 000" title="No harness chosen." body="Open a harness from the catalog to see its diagram." />
          </AppFrameInset>
        ) : (
          <ListRead name="Diagram" loadingLabel="Drawing the diagram" read={q} empty={!!g && g.nodes.length === 0} emptyWords={{ title: "This harness has nothing to draw." }} failedTitle="Couldn't draw this harness">
            {g && (
              <AppFrameInset>
                <div className="flex h-full min-h-0 flex-col gap-2">
                  {builtFrom && <p className="type-meta uppercase text-text-label">Built from {builtFrom}</p>}
                  <HarnessCanvas graph={g} />
                </div>
              </AppFrameInset>
            )}
          </ListRead>
        )}
      </div>
    </AppFrameColumn>
  );
}
