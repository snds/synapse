// Harnesses › a harness's diagram, design view (Stage L L4.3; Figma "Synapse — Stage L designs",
// page 05 Harnesses, SY-41 `8:13452`). `/harnesses?tab=diagram&harness=<id>`, opened from the
// catalog's harness sheet. It draws L4.2's `harness_graph`: what the harness reads, its steps, its
// gates, and the tools the gates call, left to right, built from the files and never laid out by
// hand (D248, X11).
//
// Above the canvas: Design / Last run and, in Design, the legend, which names each edge kind in
// words. Last run (SY-42, L4.4, `view=last-run`) keeps the same canvas, so nothing moves when the
// view switches; only the states change. They come from the hooks' gate events, laid onto the
// nodes by the service (`harness_last_run`), never inferred: a node that ran is ticked, a skipped
// branch is dashed and faint, a gate that stopped the run is blocked, each in words as well as
// colour. Replay steps through the events with the progress bar, the step and its time in words;
// the event table beside the canvas is the proof, and choosing a row moves the replay there. A dot
// pulses along the edges into where the replay is, except with reduced motion. The last run is
// the harness's newest; the run picker, and `run`, choose another. On the canvas: drag or scroll to pan, pinch or Ctrl-scroll to zoom, and the
// zoom buttons. Large harnesses start with groups closed; a closed group opens when chosen, and the
// Groups menu opens or closes any of them. The minimap shows when the diagram runs past the canvas.
// By keyboard, Tab reaches one node and the arrow keys move between nodes. Each node's name says
// what it is, its description says where its edges come from and go to, and every edge is listed
// in words for a screen reader. Choosing a node selects it, its edges draw stronger and a dot runs
// along them; with reduced motion there is no dot. The chosen node is in the address (`node`).
//
// The right column (NodePanel.tsx): the chosen node's side panel (SY-41, L4.7): what it is, its
// edges, Open the file and Ask about this. On the last run, a node the run stopped at shows the
// blocked gate instead (SY-43, L4.5): why, the evidence, Fix or Override. With nothing chosen, the
// last run shows its events, and a blocked run offers to show where it stopped. Synapse's own write
// pause has no node of its own: it isn't in the harness's files, so it shows at the work step it
// stopped, as L4.4 drew it, and its panel says so.
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Button, DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuGroup, DropdownMenuLabel, DropdownMenuTrigger, EmptyState,
  Icon, IconButton, NativeSelect, NativeSelectOption, Progress, SectionHeader, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, ToggleGroup, ToggleGroupItem,
  useAppFrame, useReducedMotion,
} from "@unicron/ui";
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  LEGEND, ZOOM, collapsible, connectionWords, diagram, edgeName, fit, neighbour, nodeName, overflows, reveal, startCollapsed, zoomAbout,
  type Direction, type HarnessGraph, type NodeState, type View,
} from "@/lib/harness-diagram";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";
import {
  boxStates, boxesOf, clock, edgeRan, frame, pulseEdges, resultWord, runNumber, runResultWord, stepWords, summary,
  type LastRun, type LastRunNodeState, type LastRunView,
} from "@/lib/harness-run";
import { harnessCatalogQuery, harnessGraphQuery, harnessLastRunQuery, harnessesQuery } from "@/shared/queries";
import { holdOf, workFile } from "@/lib/harness-panel";
import { GatePanel, NodePanel } from "./NodePanel";
import { EdgePulse, EdgeSample, GraphEdge, GraphNode, Minimap, RUN } from "./parts";

/** How long a replay step shows before the next. */
const REPLAY_MS = 900;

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
 * Graph Node state; with none, a node is Idle, or Selected when chosen. `run` is the last-run
 * view's (L4.4): each node's run state, by node id (a closed group takes its members'), and the
 * nodes the replay just reached, which the pulse runs into.
 */
export function HarnessCanvas({ graph, states, run, onSelect, chosen }: {
  graph: HarnessGraph;
  states?: Record<string, NodeState>;
  run?: { states: Record<string, LastRunNodeState>; current: string[] };
  onSelect?: (id: string | undefined) => void;
  /** The chosen node, when the caller keeps it (the diagram keeps it in the address); null is none. */
  chosen?: string | null;
}) {
  const base = useId();
  const still = useReducedMotion();
  const [collapsed, setCollapsed] = useState(() => startCollapsed(graph));
  const dg = useMemo(() => diagram(graph, collapsed), [graph, collapsed]);
  const groups = useMemo(() => collapsible(graph), [graph]);
  const [focus, setFocus] = useState<string | undefined>();
  const [own, setOwn] = useState<string | undefined>();
  const selected = chosen === undefined ? own : (chosen ?? undefined);
  const setSelected = setOwn;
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

  const boxes = useMemo(() => (run ? boxStates(dg, run.states) : undefined), [dg, run]);
  const reached = useMemo(() => (run ? boxesOf(dg, run.current) : new Set<string>()), [dg, run]);
  const runPulse = useMemo(() => (boxes ? pulseEdges(dg, boxes, reached) : []), [dg, boxes, reached]);
  const stateOf = (id: string): NodeState => (selected === id ? "selected" : (boxes?.[id] ?? states?.[id] ?? "idle"));
  const pulsing = (e: { from: string; to: string }) => !!selected && (e.from === selected || e.to === selected);
  const edgeState = (e: (typeof dg.edges)[number]) => (pulsing(e) ? "pulse" : boxes && edgeRan(e, boxes) ? "ran" : "idle");
  const named = (d: (typeof dg.nodes)[number]) => {
    const word = RUN[boxes?.[d.id] ?? "idle"]?.word;
    if (!word) return nodeName(d);
    // The run's word goes where the node shows it, after the head line, so the name holds the
    // words on show in their order (WCAG 2.5.3, label in name).
    return d.kind === "group" ? `${nodeName(d)}, ${word.toLowerCase()}` : nodeName({ ...d, label: `${d.label} · ${word.toLowerCase()}` });
  };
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
              <GraphEdge key={e.id} e={e} state={edgeState(e)} />
            ))}
          </svg>
          {!still && dg.edges.filter(pulsing).map((e) => <EdgePulse key={e.id} e={e} />)}
          {!still && runPulse.map((e) => <EdgePulse key={`run-${e.id}`} e={e} tone="run" />)}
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
              name={named(d)}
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

/** The replay: a position in the run's events, playing or still. At the end when untouched. */
function useReplay(run: LastRun | null | undefined) {
  const n = run?.steps.length ?? 0;
  const [step, setStep] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  // A new run starts at its end, still.
  useEffect(() => {
    setStep(null);
    setPlaying(false);
  }, [run?.run]);
  useEffect(() => {
    if (!playing) return;
    const t = setInterval(() => {
      setStep((k) => {
        const next = (k ?? 0) + 1;
        if (next >= n) setPlaying(false);
        return Math.min(next, n);
      });
    }, REPLAY_MS);
    return () => clearInterval(t);
  }, [playing, n]);
  const at = step ?? n;
  return {
    at,
    playing,
    play: () => {
      if (at >= n) setStep(0);
      setPlaying(true);
    },
    pause: () => setPlaying(false),
    goTo: (k: number) => {
      setPlaying(false);
      setStep(Math.max(0, Math.min(k, n)));
    },
  };
}

/** The run panel (SY-42's right column): how the run ended, and its hook events in order. */
function RunPanel({ view, run, graph, at, goTo, onStop }: { view: LastRunView; run: LastRun; graph: HarnessGraph; at: number; goTo: (k: number) => void; onStop?: () => void }) {
  const titleOf = (id: string) => graph.nodes.find((n) => n.id === id)?.title;
  return (
    <section aria-label="This run" className="flex w-full shrink-0 flex-col gap-3 rounded-sm border border-line-rule bg-surface-raised px-5 py-4 lg:w-[320px]">
      <p className="type-overline text-text-label">
        Run {runNumber(view, run.run)} · {runResultWord(run.result)}
      </p>
      <p className="type-subtitle text-text-body">{summary(run, titleOf)}</p>
      {onStop && (
        <Button variant="outline" block onClick={onStop}>
          <Icon name="warning--alt" /> Show where it stopped
        </Button>
      )}
      <SectionHeader title="Events" count={run.steps.length} level={3} />
      <Table selectable label="The run's hook events">
        <TableHeader>
          <TableRow>
            <TableHead>What happened</TableHead>
            <TableHead>Result</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {run.steps.map((s, i) => (
            <TableRow key={s.seq} selected={i === at - 1} onClick={() => goTo(i + 1)} title={`${s.hook} ${s.tool}, ${clock(s.at)}`}>
              <TableCell>{s.words}</TableCell>
              <TableCell>{resultWord(s)}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </section>
  );
}

/** With nothing chosen on the design view: the panel's place, saying how to fill it. */
function NoNode() {
  return (
    <section aria-label="Node details" className="flex w-full shrink-0 flex-col gap-3 rounded-sm border border-line-rule bg-surface-raised px-5 py-4 lg:w-[320px]">
      <EmptyState size="sm" overline="Node · none chosen" title="Choose a node." body="Its details, its edges and Ask about this show here." />
    </section>
  );
}

export function DiagramView({ harness, view, run, node }: { harness?: string; view?: "last-run"; run?: string; node?: string }) {
  const lastRun = view === "last-run";
  const navigate = useNavigate({ from: "/harnesses" });
  const q = useQuery({ ...harnessGraphQuery(harness ?? ""), enabled: !!harness });
  const lr = useQuery({ ...harnessLastRunQuery(harness ?? "", run), enabled: !!harness && lastRun });
  const catalog = useQuery(harnessCatalogQuery);
  // The run's own record (each criterion's result and note), for a blocked gate's detail (SY-43).
  const records = useQuery({ ...harnessesQuery, enabled: !!harness && lastRun });
  const g = q.data;
  const narrow = useAppFrame().phone;
  const shown = lastRun ? lr.data?.run : undefined;
  const replay = useReplay(shown);
  const fr = useMemo(() => (shown ? frame(shown, replay.at) : undefined), [shown, replay.at]);
  const canvasRun = useMemo(() => (fr ? { states: fr.states, current: fr.current } : undefined), [fr]);
  // The copy the gate reads is the one drawn: the workspace's file when there is one.
  const used = catalog.data?.entries.find((e) => e.id === harness && e.used);
  const builtFrom = used?.origin.path ?? (used ? `the ${used.origin.source === "library" ? "library" : used.origin.source}` : undefined);
  const setView = (v: string | undefined) => void navigate({ search: (prev) => ({ ...prev, view: v === "last-run" ? "last-run" : undefined, run: undefined }), replace: true });
  const choose = (id: string | undefined) => void navigate({ search: (prev) => ({ ...prev, node: id }), replace: true });
  const chosen = g?.nodes.find((x) => x.id === node);
  const record = shown ? records.data?.runs.find((r) => r.run === shown.run) : undefined;
  const hold = chosen && shown ? holdOf(shown, chosen, record) : null;
  const harnessFile = used?.origin.path ?? null;
  const pick = (r: string) => void navigate({ search: (prev) => ({ ...prev, run: lr.data?.runs[0]?.run === r ? undefined : r }), replace: true });
  const back = <Button variant="ghost" size="sm" nativeButton={false} render={<Link to="/harnesses" search={{ harness }} />}>All harnesses</Button>;
  const picker = lastRun && lr.data && lr.data.runs.length > 1 && shown && (
    <NativeSelect aria-label="Which run" value={shown.run} onChange={(e) => pick(e.target.value)}>
      {lr.data.runs.map((r) => (
        <NativeSelectOption key={r.run} value={r.run}>
          Run {runNumber(lr.data!, r.run)} · {runResultWord(r.result)} · {clock(r.to)}
        </NativeSelectOption>
      ))}
    </NativeSelect>
  );
  const n = shown?.steps.length ?? 0;
  return (
    <AppFrameColumn>
      <div className="flex h-full min-h-0 flex-col gap-4 pb-6">
        <PlaceHead
          title={g?.title ?? harness ?? "Diagram"}
          // On a phone the head's row is the title's alone: the run picker moves under it, and the
          // top bar's back chevron stands for "All harnesses".
          actions={
            narrow ? undefined : (
              <div className="flex items-center gap-2">
                {picker}
                {back}
              </div>
            )
          }
          below={
            <div className="flex flex-wrap items-center gap-x-4 gap-y-3">
              {narrow && picker}
              <ToggleGroup spacing={0} variant="outline" aria-label="Which view" value={[lastRun ? "last-run" : "design"]} onValueChange={(v: string[]) => v[0] && setView(v[0])}>
                <ToggleGroupItem value="design">Design</ToggleGroupItem>
                <ToggleGroupItem value="last-run">Last run</ToggleGroupItem>
              </ToggleGroup>
              {!lastRun && <Legend />}
              {lastRun && shown && (
                <>
                  <Button variant="outline" disabled={n === 0} onClick={replay.playing ? replay.pause : replay.play}>
                    <Icon name={replay.playing ? "pause" : "play"} />
                    {replay.playing ? "Pause" : "Replay run"}
                  </Button>
                  <IconButton label="Step back" icon="chevron--left" size="icon-sm" disabled={replay.at <= 1} onClick={() => replay.goTo(replay.at - 1)} />
                  <IconButton label="Step forward" icon="chevron--right" size="icon-sm" disabled={replay.at >= n} onClick={() => replay.goTo(replay.at + 1)} />
                  <Progress className="min-w-24 flex-1" tone="primary" value={replay.at} max={Math.max(n, 1)} aria-label="Replay" aria-valuetext={stepWords(shown, replay.at)} />
                  <p aria-live="polite" className="type-meta uppercase text-text-secondary">
                    {stepWords(shown, replay.at)}
                  </p>
                </>
              )}
            </div>
          }
        />
        {!harness ? (
          <AppFrameInset>
            <EmptyState overline="Diagram · 0" title="No harness chosen." body="Open a harness from the catalog to see its diagram." />
          </AppFrameInset>
        ) : (
          <ListRead name="Diagram" loadingLabel="Drawing the diagram" read={q} empty={!!g && g.nodes.length === 0} emptyWords={{ title: "This harness has nothing to draw." }} failedTitle="Couldn't draw this harness">
            {g && (
              <AppFrameInset>
                <div className="flex h-full min-h-0 flex-col gap-6 lg:flex-row lg:items-start">
                  <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col gap-2">
                    {lastRun && shown && lr.data ? (
                      <p className="type-meta uppercase text-text-label">
                        Run {runNumber(lr.data, shown.run)} · from hook events{shown.session ? ` · session ${shown.session}` : ""}
                      </p>
                    ) : (
                      builtFrom && <p className="type-meta uppercase text-text-label">Built from {builtFrom}</p>
                    )}
                    <HarnessCanvas graph={g} run={canvasRun} chosen={chosen?.id ?? null} onSelect={choose} />
                  </div>
                  {chosen && hold && shown ? (
                    <GatePanel graph={g} node={chosen} hold={hold} run={shown.run} work={workFile(shown)} harness={records.data?.harnesses.find((h) => h.id === g.harness)} harnessFile={harnessFile} />
                  ) : chosen ? (
                    <NodePanel graph={g} node={chosen} state={shown?.states[chosen.id]} harnessFile={harnessFile} />
                  ) : lastRun ? (
                    <ListRead name="Last run" loadingLabel="Reading the hooks' events" read={lr} empty={!!lr.data && !lr.data.run} emptyWords={{ title: run ? "That run isn't here." : "No runs yet.", body: "A run shows here once an agent works under this harness with Synapse's hooks in place." }} failedTitle="Couldn't read the last run">
                      {lr.data && shown && (
                        <RunPanel view={lr.data} run={shown} graph={g} at={replay.at} goTo={replay.goTo} onStop={shown.result === "blocked" && shown.stopped_at ? () => choose(shown.stopped_at!) : undefined} />
                      )}
                    </ListRead>
                  ) : (
                    <NoNode />
                  )}
                </div>
              </AppFrameInset>
            )}
          </ListRead>
        )}
      </div>
    </AppFrameColumn>
  );
}
