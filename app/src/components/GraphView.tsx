import { useCallback, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import {
  Button, buttonVariants, DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel,
  DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuSub, DropdownMenuSubContent,
  DropdownMenuSubTrigger, DropdownMenuTrigger, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyState, EmptyTitle, FloatButton, Icon, IconButton, NativeSelect,
  NativeSelectOption, Separator, Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle, Spinner, Toggle, ToggleGroup, ToggleGroupItem, cn,
  AppFrameColumn, AppFrameInset, ListRow, SearchField, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, useAppFrame, formatNavCount,
} from "@unicron/ui";
import { DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { Graph3D, type Graph3DHandle, type Palette3D } from "@/components/Graph3D";
import { changedOn } from "@/shared/format";
import { PlaceHead } from "@/shared/PlaceHead";
import { KnowledgeViews } from "@/places/knowledge/KnowledgeViews";
import { counted } from "@/lib/remedy";
import { NodeHealth } from "@/places/graph/NodeHealth";
import { usePlaceFact } from "@/shell/Shell";
import { useShell } from "@/components/Shell";
import type { Graph as GraphData } from "@/generated/Graph";
import type { GraphNode } from "@/generated/GraphNode";
import { api } from "@/lib/engine";
import { type Filters, EDGE_STYLES, describeEdges, edgeStyle, findMatches, linkedPaths, nodeRadius, oklchToHex, regionOf, visible } from "@/lib/graph";

export const graphQuery = { queryKey: ["graph"], queryFn: () => api<GraphData>("graph"), staleTime: 30_000 };

/** The hues the graph uses, from the design system's hue angles (Unicron's --g-hue-*). */
function hue(name: string): number {
  const fallback: Record<string, number> = { red: 25, orange: 55, yellow: 95, green: 150, teal: 190, blue: 245, purple: 300, pink: 350, brown: 65 };
  const v = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue(`--g-hue-${name}`));
  return Number.isFinite(v) ? v : (fallback[name] ?? 0);
}

const TYPE_HUES = ["blue", "orange", "green", "purple", "pink", "teal", "yellow", "red", "brown"];

/** The colors for the current theme, as plain hex for WebGL. */
function palette(dark: boolean) {
  const L = dark ? 0.74 : 0.58;
  return {
    label: oklchToHex(dark ? 0.93 : 0.24, 0, 0),
    card: oklchToHex(dark ? 0.24 : 0.99, 0, 0),
    border: oklchToHex(dark ? 0.36 : 0.86, 0, 0),
    muted: oklchToHex(dark ? 0.62 : 0.52, 0, 0),
    faded: oklchToHex(dark ? 0.32 : 0.88, 0, 0),
    neutralEdge: oklchToHex(dark ? 0.42 : 0.8, 0, 0),
    edge: (name: string) => (name === "neutral" ? oklchToHex(dark ? 0.42 : 0.8, 0, 0) : oklchToHex(L, 0.13, hue(name))),
    node: (i: number) => oklchToHex(L, 0.12, hue(TYPE_HUES[i % TYPE_HUES.length])),
  };
}

type View = "graph" | "list";

/**
 * The graph (Stage 2 item 10; in 3D since Sean's review, F8): every typed file, laid out with
 * domains as regions, areas as clusters and spokes around their hub, lifted by tier into 3D.
 * Flatten gives the 2D map. The list version has the same information and works by keyboard (S10).
 */
export function GraphView() {
  const search = useSearch({ from: "/graph" });
  const navigate = useNavigate({ from: "/graph" });
  const data = useQuery(graphQuery);
  const frame = useAppFrame();
  // A phone opens on the list (Y-15, "Phone"); the picture is one chip away.
  const view: View = search.view === "list" || (frame.phone && search.view !== "graph") ? "list" : "graph";
  const selected = search.node;
  const select = (node?: string) => navigate({ search: (prev) => ({ ...prev, node }), replace: true });
  const flat = !!search.flat;
  const height = search.height ?? "structure";
  const setFlat = (on: boolean) => navigate({ search: (prev) => ({ ...prev, flat: on || undefined }), replace: true });
  const [filters, setFilters] = useState<Filters>({ types: [] });
  // The legend (Sean's review, 2026-10-28): open by default, folded into the toolbar's toggle; each
  // type and edge kind in it can be hidden. It shapes the graph only, not the list.
  // Collapsed until asked for; its button floats at the stage's corner (Sean's notes, 2026-11-07).
  const [legendOpen, setLegendOpen] = useState(false);
  // The group spheres in 3D: drawn unless the legend hides them; the grouping stays either way.
  const [spheres, setSpheres] = useState(true);
  const [hidden, setHidden] = useState<string[]>([]);
  const [hiddenEdges, setHiddenEdges] = useState<string[]>([]);
  // Find's results sheet, and the result under the pointer or focus, which the graph lights.
  const [findOpen, setFindOpen] = useState(false);
  const [preview, setPreview] = useState<string>();
  const findBox = useRef<HTMLInputElement>(null);
  // How many filters are on, for the Filters button.
  const active = (filters.types.length > 0 ? 1 : 0) + (filters.region ? 1 : 0) + (filters.days !== undefined ? 1 : 0) + (filters.issues ? 1 : 0) + (filters.unlinked ? 1 : 0);
  const nodes = data.data?.nodes ?? [];
  const edges = data.data?.edges ?? [];
  const types = useMemo(() => [...new Set(nodes.map((n) => n.node_type ?? "unknown"))].sort(), [nodes]);
  const regions = useMemo(() => [...new Set(nodes.map(regionOf))].sort(), [nodes]);
  const now = Date.now() / 1000;
  // In the list the find box filters; in the graph it only finds, so the picture keeps its context.
  const linked = useMemo(() => linkedPaths(edges), [edges]);
  const shown = useMemo(() => nodes.filter((n) => visible(n, filters, now, linked)), [nodes, filters, now, linked]);
  const drawFilters = useMemo<Filters>(() => ({ ...filters, query: undefined, hidden, hiddenEdges }), [filters, hidden, hiddenEdges]);
  const drawn = useMemo(() => nodes.filter((n) => visible(n, drawFilters, now, linked)), [nodes, drawFilters, now, linked]);
  const matches = useMemo(() => (view === "graph" ? findMatches(drawn, filters.query ?? "") : []), [view, drawn, filters.query]);
  const found = useMemo(() => matches.map((n) => n.path), [matches]);
  const findShown = findOpen && view === "graph" && !!filters.query?.trim() && !selected;
  const pick = (node: string) => {
    setFindOpen(false);
    setPreview(undefined);
    select(node);
  };
  const byPath = useMemo(() => new Map(nodes.map((n) => [n.path, n])), [nodes]);
  const chosen = selected ? byPath.get(selected) : undefined;

  // The status line's fact (Y-15): what the graph holds.
  usePlaceFact(
    data.data ? [counted(nodes.length, "file"), counted(edges.length, "link"), data.data.unresolved ? `${data.data.unresolved.toLocaleString("en-US")} unresolved` : null].filter(Boolean).join(" · ") : null,
  );

  return (
    <AppFrameColumn>
      {/* On a phone the frame's column is the scroller, so the chrome follows the scroll; on a
          desktop the head stays and the stage fills the rest of the window. */}
      <div className={frame.phone ? "flex min-h-full flex-col" : "flex h-full min-h-0 flex-col"}>
      <PlaceHead title="Knowledge" below={<KnowledgeViews />} />
      <NodeDetails node={chosen} data={data.data} onSelect={select} typeIndex={types.indexOf(chosen?.node_type ?? "unknown")} onClose={() => select(undefined)} />
      <AppFrameInset>
      <div data-slot="graph-toolbar" className="flex min-h-12 flex-wrap items-end gap-2 pb-3">
        {/* Graph or list: one toggle, icons only; each says its name in a tooltip (Sean's review, 2026-10-28). */}
        <ToggleGroup spacing={0}
          variant="outline"
          aria-label="View"
          value={[view]}
          onValueChange={(v: string[]) => {
            const next = v.find((x) => x !== view) ?? view;
            void navigate({ search: (prev) => ({ ...prev, view: next === "list" ? (frame.phone ? undefined : "list") : frame.phone ? "graph" : undefined }), replace: true });
          }}
        >
          <IconButton label="Graph" icon="chart--network" render={<ToggleGroupItem value="graph" />} />
          <IconButton label="List" icon="list" render={<ToggleGroupItem value="list" />} />
        </ToggleGroup>
        {view === "graph" && (
          <>
            <IconButton
              label="Flatten to the 2D map"
              icon="layers"
              shortcut="F"
              render={<Toggle variant="outline" pressed={flat} onPressedChange={(on: boolean) => setFlat(on)} />}
            />
            <NativeSelect
              aria-label="Height"
              value={height}
              disabled={flat}
              onChange={(e) => navigate({ search: (prev) => ({ ...prev, height: e.target.value === "recency" ? "recency" : undefined }), replace: true })}
            >
              <NativeSelectOption value="structure">Height: tier</NativeSelectOption>
              <NativeSelectOption value="recency">Height: last change</NativeSelectOption>
            </NativeSelect>
          </>
        )}
        <div className="w-60">
          <SearchField
            ref={findBox}
            label="Find a file"
            value={filters.query ?? ""}
            onValueChange={(q: string) => {
              setFilters({ ...filters, query: q });
              setFindOpen(view === "graph" && q.trim() !== "");
            }}
            onFocus={() => setFindOpen(view === "graph" && !!filters.query?.trim())}
            onKeyDown={(e: React.KeyboardEvent<HTMLInputElement>) => {
              const first = view === "graph" ? matches[0] : shown[0];
              if (e.key === "Enter" && first) pick(first.path);
              if (e.key === "ArrowDown" && findOpen) {
                e.preventDefault();
                document.querySelector<HTMLElement>("[data-find-result]")?.focus();
              }
              if (e.key === "Escape" && findOpen) {
                e.stopPropagation();
                setFindOpen(false);
              }
            }}
            aria-description={view === "graph" ? "Matches light up on the graph; Enter selects the first, Down arrow goes to the results" : "Enter selects the first match"}
          />
        </div>
        {/* One menu for the filters, so the toolbar stays one 48px row at the window's default width.
            An icon with no select arrow (Sean's review, 2026-10-28). Carbon has no filled funnel, so
            the button shows how many are on beside it. */}
        <DropdownMenu>
          <DropdownMenuTrigger
            render={<Button variant="ghost" size="sm" aria-label={active > 0 ? `Filters: ${active} on` : "Filters"} />}
          >
            <Icon name="filter" /> Filters{active > 0 && <span aria-hidden className="tabular-nums">{formatNavCount(active)}</span>}
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" width="auto">
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>
                Types{filters.types.length > 0 && <span className="ml-auto pl-3 text-muted-foreground tabular-nums">{filters.types.length}</span>}
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                <DropdownMenuGroup>
                  <DropdownMenuLabel>Show these types (none checked shows all)</DropdownMenuLabel>
                  <DropdownMenuSeparator />
                  {types.map((t) => (
                    <DropdownMenuCheckboxItem
                      key={t}
                      checked={filters.types.includes(t)}
                      onCheckedChange={(on: boolean) =>
                        setFilters({ ...filters, types: on ? [...filters.types, t] : filters.types.filter((x) => x !== t) })
                      }
                    >
                      {t}
                    </DropdownMenuCheckboxItem>
                  ))}
                </DropdownMenuGroup>
              </DropdownMenuSubContent>
            </DropdownMenuSub>
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>
                Region<span className="ml-auto max-w-32 truncate pl-3 text-muted-foreground">{filters.region ?? "Every region"}</span>
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                <DropdownMenuRadioGroup value={filters.region ?? ""} onValueChange={(v: string) => setFilters({ ...filters, region: v || undefined })}>
                  <DropdownMenuRadioItem value="">Every region</DropdownMenuRadioItem>
                  {regions.map((r) => <DropdownMenuRadioItem key={r} value={r}>{r}</DropdownMenuRadioItem>)}
                </DropdownMenuRadioGroup>
              </DropdownMenuSubContent>
            </DropdownMenuSub>
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>
                Changed<span className="ml-auto pl-3 text-muted-foreground">{CHANGED.find(([d]) => d === (filters.days === undefined ? "" : String(filters.days)))?.[1]}</span>
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                <DropdownMenuRadioGroup
                  value={filters.days === undefined ? "" : String(filters.days)}
                  onValueChange={(v: string) => setFilters({ ...filters, days: v ? Number(v) : undefined })}
                >
                  {CHANGED.map(([d, label]) => <DropdownMenuRadioItem key={d} value={d}>{label}</DropdownMenuRadioItem>)}
                </DropdownMenuRadioGroup>
              </DropdownMenuSubContent>
            </DropdownMenuSub>
            <DropdownMenuSeparator />
            <DropdownMenuCheckboxItem checked={filters.issues ?? false} onCheckedChange={(on: boolean) => setFilters({ ...filters, issues: on || undefined })}>
              With issues
            </DropdownMenuCheckboxItem>
            <DropdownMenuCheckboxItem checked={filters.unlinked ?? false} onCheckedChange={(on: boolean) => setFilters({ ...filters, unlinked: on || undefined })}>
              With no links
            </DropdownMenuCheckboxItem>
            {active > 0 && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={() => setFilters({ query: filters.query, types: [] })}>Clear filters</DropdownMenuItem>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      </AppFrameInset>
      {data.isPending ? (
        <p role="status" className="type-body flex flex-1 items-center justify-center gap-2 text-text-label"><Spinner /> Reading the graph</p>
      ) : data.isError ? (
        <AppFrameInset>
          <EmptyState tone="critical" overline="Graph · not read" title="Couldn't read the graph." body={String(data.error)} actionLabel="Try again" onAction={() => void data.refetch()} />
        </AppFrameInset>
      ) : nodes.length === 0 ? (
        <AppFrameInset>
          <EmptyState overline="Graph · 0" title="Nothing to draw yet." body="The graph draws the files the index could type." />
        </AppFrameInset>
      ) : (view === "graph" ? drawn : shown).length === 0 && active > 0 ? (
        <AppFrameInset>
          <EmptyState overline="Graph · 0" title="No file matches these filters." actionLabel="Clear filters" onAction={() => setFilters({ query: filters.query, types: [] })} />
        </AppFrameInset>
      ) : view === "graph" ? (
        <div className="relative min-h-0 flex-1">
          <GraphStage
            data={data.data!}
            types={types}
            filters={drawFilters}
            selected={selected}
            found={found}
            preview={findShown ? preview : undefined}
            onSelect={select}
            flat={flat}
            height={height}
            spheres={spheres}
            onFlat={setFlat}
          />
          {/* The legend's floating button, at the corner beside the keyboard hints. */}
          <span className="absolute right-3 bottom-3 z-10">
            <FloatButton size="m" label={legendOpen ? "Hide the legend" : "Legend"} icon="legend" aria-pressed={legendOpen} onClick={() => setLegendOpen(!legendOpen)} />
          </span>
          {legendOpen && (
            <Legend
              nodes={nodes}
              types={types}
              kinds={[...new Set(edges.map((e) => e.kind))]}
              hidden={hidden}
              hiddenEdges={hiddenEdges}
              onHidden={setHidden}
              onHiddenEdges={setHiddenEdges}
              spheres={spheres}
              onSpheres={setSpheres}
              flat={flat}
              onClose={() => setLegendOpen(false)}
            />
          )}
          <FindResults
            open={findShown}
            query={filters.query?.trim() ?? ""}
            matches={matches}
            types={types}
            onPreview={setPreview}
            onPick={pick}
            onClose={() => {
              setFindOpen(false);
              setPreview(undefined);
            }}
            onBack={() => findBox.current?.focus()}
          />
        </div>
      ) : (
        <NodeList nodes={shown} data={data.data!} selected={selected} onSelect={select} />
      )}
      </div>
    </AppFrameColumn>
  );
}

/** The "Changed" filter's choices: days (empty for any time) and their labels. */
const CHANGED: [string, string][] = [
  ["", "Any time"],
  ["7", "This week"],
  ["30", "This month"],
  ["90", "In 90 days"],
];

/**
 * The 3D view and its keyboard: arrows turn (or pan, when flat), + and − zoom, F flattens, Home
 * goes back to the start, Escape lets go of the selection. Without WebGL, it says so and offers
 * the list.
 */
function GraphStage({ data, types, filters, selected, found, preview, onSelect, flat, height, spheres, onFlat }: {
  data: GraphData;
  types: string[];
  /** What's drawn: the filters and the legend, without the find box (it lights, not hides). */
  filters: Filters;
  selected?: string;
  found: string[];
  preview?: string;
  onSelect: (node?: string) => void;
  flat: boolean;
  height: "structure" | "recency";
  spheres: boolean;
  onFlat: (on: boolean) => void;
}) {
  const { theme } = useShell();
  const navigate = useNavigate({ from: "/graph" });
  const [unavailable, setUnavailable] = useState(false);
  const onUnavailable = useCallback(() => setUnavailable(true), []);
  const handle = useRef<Graph3DHandle | null>(null);
  const colors = useMemo<Palette3D>(() => {
    const dark = document.documentElement.classList.contains("dark");
    const p = palette(dark);
    return { node: p.node, edge: p.edge, faded: p.faded, label: p.label, grid: p.border, background: p.card };
    // The theme setting decides the colors.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [theme]);

  if (unavailable) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="icon"><Icon name="chart--network" /></EmptyMedia>
          <EmptyTitle>This computer can't draw the graph</EmptyTitle>
          <EmptyDescription>WebGL isn't available here. The list has the same files and links.</EmptyDescription>
        </EmptyHeader>
        <Button variant="outline" onClick={() => void navigate({ search: (prev) => ({ ...prev, view: "list" }), replace: true })}>
          Show the list
        </Button>
      </Empty>
    );
  }
  const onKey = (e: React.KeyboardEvent) => {
    const h = handle.current;
    if (!h) return;
    const keys: Record<string, () => void> = {
      ArrowLeft: () => h.turn(-6, 0),
      ArrowRight: () => h.turn(6, 0),
      ArrowUp: () => h.turn(0, -6),
      ArrowDown: () => h.turn(0, 6),
      "+": () => h.zoom(0.85),
      "=": () => h.zoom(0.85),
      "-": () => h.zoom(1.18),
      f: () => onFlat(!flat),
      F: () => onFlat(!flat),
      Home: () => h.reset(),
      Escape: () => onSelect(undefined),
    };
    const run = keys[e.key];
    if (run && !e.metaKey && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      run();
    }
  };
  return (
    <div
      tabIndex={0}
      role="application"
      aria-roledescription="3D graph"
      aria-label={`Graph of ${data.nodes.length.toLocaleString()} files${flat ? ", flattened to a map" : " in 3D"}. Arrow keys turn, plus and minus zoom, F flattens, Home goes back to the start. The List view has the same information.`}
      onKeyDown={onKey}
      className="absolute inset-0 outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
    >
      <Graph3D
        data={data}
        types={types}
        filters={filters}
        selected={selected}
        found={found}
        preview={preview}
        onSelect={onSelect}
        flat={flat}
        height={height}
        spheres={spheres}
        colors={colors}
        onUnavailable={onUnavailable}
        handle={handle}
      />
      <p className="pointer-events-none absolute right-16 bottom-4 border bg-background px-2 py-1 type-meta text-text-label">
        {flat ? "Drag to pan · scroll to zoom · F lifts it" : "Drag to turn · right-drag to pan · scroll to zoom · F flattens"}
      </p>
    </div>
  );
}

/** The links a node of the legend's sizes has: none, a few, many. */
const SIZES: [number, string][] = [[0, "No links"], [10, "10"], [100, "100 or more"]];

/**
 * What the picture means (Sean's review, 2026-10-28): a node's color is its type, its size is how
 * many links it has, and each kind of edge has a color and a stroke: solid for a typed relation,
 * dashed for a text link. Each type and kind is a button that hides or shows it on the graph.
 */
function Legend({ nodes, types, kinds, hidden, hiddenEdges, onHidden, onHiddenEdges, spheres, onSpheres, flat, onClose }: {
  nodes: GraphNode[];
  types: string[];
  kinds: string[];
  hidden: string[];
  hiddenEdges: string[];
  onHidden: (v: string[]) => void;
  onHiddenEdges: (v: string[]) => void;
  spheres: boolean;
  onSpheres: (on: boolean) => void;
  flat: boolean;
  onClose: () => void;
}) {
  const dark = document.documentElement.classList.contains("dark");
  const colors = palette(dark);
  const shown = Object.keys(EDGE_STYLES).filter((k) => kinds.includes(k)).concat(kinds.filter((k) => !(k in EDGE_STYLES)).sort());
  const count = useMemo(() => {
    const m = new Map<string, number>();
    for (const n of nodes) m.set(n.node_type ?? "unknown", (m.get(n.node_type ?? "unknown") ?? 0) + 1);
    return m;
  }, [nodes]);
  const flip = (list: string[], x: string) => (list.includes(x) ? list.filter((y) => y !== x) : [...list, x]);
  // The size scale's dots, in pixels: the largest node at 14px.
  const px = (links: number) => Math.round((nodeRadius(links) / nodeRadius(Infinity)) * 14);
  return (
    <section
      aria-label="Legend"
      className="absolute right-3 bottom-16 z-10 flex max-h-[calc(100%-5rem)] w-64 flex-col rounded-md border bg-card text-xs shadow-md"
    >
      <div className="flex items-center gap-1 py-1 pr-1 pl-3">
        <h2 className="flex-1 font-medium">Legend</h2>
        {(hidden.length > 0 || hiddenEdges.length > 0) && (
          <Button variant="ghost" onClick={() => { onHidden([]); onHiddenEdges([]); }}>Show all</Button>
        )}
        <IconButton label="Hide the legend" icon="close" onClick={onClose} />
      </div>
      <Separator />
      <div className="flex min-h-0 flex-col gap-3 overflow-y-auto p-2">
        <LegendGroup title="Color: type">
          {types.map((t, i) => (
            <LegendItem key={t} label={t} count={count.get(t)} hidden={hidden.includes(t)} onToggle={() => onHidden(flip(hidden, t))}>
              <span className="size-2.5 rounded-full" style={{ background: colors.node(i) }} />
            </LegendItem>
          ))}
        </LegendGroup>
        <LegendGroup title="Size: links">
          <li className="flex items-end gap-3 px-1">
            {SIZES.map(([links, words]) => (
              <span key={links} className="flex items-center gap-1.5">
                <span aria-hidden className="shrink-0 rounded-full bg-muted-foreground/60" style={{ width: px(links), height: px(links) }} />
                <span>{words}</span>
              </span>
            ))}
          </li>
        </LegendGroup>
        <LegendGroup title="Lines: links between files">
          {shown.map((k) => {
            const s = edgeStyle(k);
            return (
              <LegendItem key={k} label={s.words} hidden={hiddenEdges.includes(k)} onToggle={() => onHiddenEdges(flip(hiddenEdges, k))}>
                <svg width="22" height="8">
                  <line x1="1" y1="4" x2="21" y2="4" stroke={colors.edge(s.hue)} strokeWidth="2" strokeDasharray={s.arrow ? undefined : "3 2"} />
                </svg>
              </LegendItem>
            );
          })}
        </LegendGroup>
        {/* Spheres show the groups in 3D; flat, each group is its cluster on the map. */}
        <LegendGroup title="Groups: one area of a domain">
          <LegendItem label={flat ? "Group spheres (in 3D)" : "Group spheres"} hidden={!spheres} onToggle={() => onSpheres(!spheres)}>
            <svg width="22" height="14" aria-hidden>
              <circle cx="11" cy="7" r="6" fill="currentColor" fillOpacity="0.12" stroke="currentColor" strokeOpacity="0.5" />
            </svg>
          </LegendItem>
        </LegendGroup>
      </div>
    </section>
  );
}

function LegendGroup({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <h3 className="px-1 type-overline text-muted-foreground">{title}</h3>
      <ul className="flex flex-col">{children}</ul>
    </div>
  );
}

/** One type or kind: its mark and name, pressed while it's shown. A hidden one is struck through. */
function LegendItem({ label, count, hidden, onToggle, children }: { label: string; count?: number; hidden: boolean; onToggle: () => void; children: React.ReactNode }) {
  return (
    <li>
      <button
        type="button"
        aria-pressed={!hidden}
        title={hidden ? `Show ${label}` : `Hide ${label}`}
        onClick={onToggle}
        className="flex min-h-7 w-full items-center gap-2 rounded px-1 text-left outline-none hover:bg-state-hover focus-visible:ring-2 focus-visible:ring-ring active:bg-state-pressed"
      >
        <span aria-hidden className={cn("flex w-6 shrink-0 justify-center", hidden && "opacity-30")}>{children}</span>
        <span className={cn("min-w-0 flex-1 truncate", hidden && "text-muted-foreground line-through")}>{label}</span>
        {count !== undefined && <span className="text-muted-foreground tabular-nums">{count.toLocaleString()}</span>}
        <span className="flex text-muted-foreground"><Icon name={hidden ? "view--off" : "view"} /></span>
      </button>
    </li>
  );
}

const FIND_PAGE = 100;

/**
 * Find's results (Sean's review, 2026-10-28): a sheet beside the graph, with no backdrop, so the
 * graph stays in view and lit. Typing stays in the find box. A result under the pointer or focus
 * lights its node and its links and dims the rest; choosing one selects it.
 */
function FindResults({ open, query, matches, types, onPreview, onPick, onClose, onBack }: {
  open: boolean;
  query: string;
  matches: GraphNode[];
  types: string[];
  onPreview: (path?: string) => void;
  onPick: (path: string) => void;
  onClose: () => void;
  /** Up from the first result: back to the find box. */
  onBack: () => void;
}) {
  const [limit, setLimit] = useState(FIND_PAGE);
  const dark = document.documentElement.classList.contains("dark");
  const colors = palette(dark);
  const move = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    const all = [...document.querySelectorAll<HTMLElement>("[data-find-result]")];
    const at = all.indexOf(e.currentTarget);
    if (e.key === "ArrowDown") all[at + 1]?.focus();
    else if (e.key === "ArrowUp") (at === 0 ? onBack() : all[at - 1]?.focus());
    else return;
    e.preventDefault();
  };
  return (
    <Sheet open={open} onOpenChange={(next) => !next && onClose()} modal={false} closeOnOutsideClick={false}>
      <SheetContent backdrop={false} size="lg" initialFocus={false} finalFocus={false} data-detail-sheet="">
        <div className="flex min-h-0 flex-1 flex-col">
          <SheetHeader>
            <p className="type-overline text-muted-foreground">Find</p>
            <SheetTitle>
              {matches.length === 0 ? "No files match" : `${matches.length.toLocaleString()} ${matches.length === 1 ? "file matches" : "files match"}`}
            </SheetTitle>
            <SheetDescription>
              <span className="break-all">“{query}”</span>, in the files the graph draws now. Point at one to see it lit on the graph.
            </SheetDescription>
          </SheetHeader>
          <Separator />
          <ul className="min-h-0 flex-1 overflow-y-auto py-1" aria-label="Matching files" onPointerLeave={() => onPreview(undefined)}>
            {matches.slice(0, limit).map((n) => (
              <li key={n.path}>
                <button
                  type="button"
                  data-find-result=""
                  onClick={() => onPick(n.path)}
                  onPointerEnter={() => onPreview(n.path)}
                  onFocus={() => onPreview(n.path)}
                  onBlur={() => onPreview(undefined)}
                  onKeyDown={move}
                  className="flex w-full items-center gap-2 px-4 py-1.5 text-left outline-none hover:bg-state-hover focus-visible:bg-accent focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
                >
                  <span aria-hidden className="size-2.5 shrink-0 rounded-full" style={{ background: colors.node(types.indexOf(n.node_type ?? "unknown")) }} />
                  <span className="flex min-w-0 flex-1 flex-col">
                    <span className="truncate text-sm">{n.label}</span>
                    <span className="truncate font-mono text-xs text-muted-foreground" title={n.path}>{n.path}</span>
                  </span>
                  <span className="type-meta text-muted-foreground">{n.node_type ?? "unknown"}</span>
                </button>
              </li>
            ))}
          </ul>
          {matches.length > limit && (
            <>
              <Separator />
              <div className="p-3">
                <Button variant="outline" onClick={() => setLimit(matches.length)}>Show all {matches.length.toLocaleString()}</Button>
              </div>
            </>
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}

const LIST_PAGE = 300;

/** The list version: the same nodes and edges in words, by keyboard (S10). */
function NodeList({ nodes, data, selected, onSelect }: { nodes: GraphNode[]; data: GraphData; selected?: string; onSelect: (n?: string) => void }) {
  const frame = useAppFrame();
  const [limit, setLimit] = useState(LIST_PAGE);
  const counts = useMemo(() => {
    const out = new Map<string, number>();
    const inn = new Map<string, number>();
    for (const e of data.edges) {
      out.set(e.source, (out.get(e.source) ?? 0) + 1);
      inn.set(e.target, (inn.get(e.target) ?? 0) + 1);
    }
    return { out, inn };
  }, [data.edges]);
  const more = nodes.length > limit && (
    <AppFrameInset>
      <div className="pt-6 pb-8">
        <Button variant="secondary" onClick={() => setLimit(nodes.length)}>Show all {nodes.length.toLocaleString("en-US")}</Button>
      </div>
    </AppFrameInset>
  );
  // On a phone, rows (Y-15, "Phone"): the label; its type and region; how many links.
  if (frame.phone) {
    return (
      <>
        <ul aria-label="Files in the graph" className="flex flex-col">
          {nodes.slice(0, limit).map((n) => {
            const links = (counts.out.get(n.path) ?? 0) + (counts.inn.get(n.path) ?? 0);
            return (
              <ListRow
                key={n.path}
                render={<li />}
                title={n.label}
                meta={[n.node_type ?? "unknown", regionOf(n)].join(" · ")}
                metaStyle="label"
                status={counted(links, "link")}
                onClick={() => onSelect(n.path)}
              />
            );
          })}
        </ul>
        {more}
      </>
    );
  }
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <AppFrameInset>
        <Table label="Files in the graph, with their links" stickyHeader>
          <TableHeader>
            <TableRow>
              <TableHead>File</TableHead>
              <TableHead>Type</TableHead>
              <TableHead>Region</TableHead>
              <TableHead numeric>Links out</TableHead>
              <TableHead numeric>Links in</TableHead>
              <TableHead numeric>Issues</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {nodes.slice(0, limit).map((n) => (
              <TableRow key={n.path} selected={selected === n.path}>
                <TableCell>
                  <button
                    type="button"
                    aria-current={selected === n.path ? "true" : undefined}
                    title={n.path}
                    onClick={() => onSelect(n.path)}
                    className="type-ui min-h-11 text-left text-primary-text underline-offset-2 outline-none hover:underline focus-visible:underline"
                  >
                    {n.label}
                  </button>
                </TableCell>
                <TableCell>{n.node_type ?? "unknown"}</TableCell>
                <TableCell>{regionOf(n)}</TableCell>
                <TableCell numeric>{counts.out.get(n.path) ?? 0}</TableCell>
                <TableCell numeric>{counts.inn.get(n.path) ?? 0}</TableCell>
                <TableCell numeric>{n.issues}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </AppFrameInset>
      {more}
    </div>
  );
}

/** The selected node (F2): what it is, then every edge in words, each a way to move along it. */
export function NodeDetails({ node, data, onSelect, typeIndex, onClose }: { node?: GraphNode; data?: GraphData; onSelect: (n?: string) => void; typeIndex: number; onClose: () => void }) {
  const label = (p: string) => data?.nodes.find((n) => n.path === p)?.label ?? p;
  const words = node && data ? describeEdges(node.path, data.edges, label) : { out: [], in: [] };
  const out = node && data ? data.edges.filter((e) => e.source === node.path) : [];
  const inn = node && data ? data.edges.filter((e) => e.target === node.path) : [];
  const dark = document.documentElement.classList.contains("dark");
  return (
    <DetailSheet
      open={!!node}
      onClose={onClose}
      kind={node?.node_type ?? "Node"}
      webPath={node?.path}
      title={
        node && (
          <span className="flex items-center gap-2">
            <span aria-hidden className="size-2.5 shrink-0 rounded-full" style={{ background: palette(dark).node(typeIndex) }} />
            {node.label}
          </span>
        )
      }
      description={node && <span className="font-mono text-xs break-all">{node.path}</span>}
      actions={
        node && (
          <Link to="/library" search={{ file: node.path }} className={cn(buttonVariants({ variant: "outline" }))}>
            <Icon name="edit" /> Open in the Library
          </Link>
        )
      }
    >
      {node && (
        <>
          <SheetSection title="About" defaultOpen>
            <dl className="grid grid-cols-2 gap-4">
              <Fact label="Type">{node.node_type ?? "unknown"}{node.tier && ` · ${node.tier}`}</Fact>
              <Fact label="Region">{regionOf(node)}{node.area && ` · ${node.area}`}</Fact>
              {node.hub && <Fact label="Hub">{label(node.hub)}</Fact>}
              <Fact label="Changed">{node.modified ? changedOn(node.modified) : "unknown"}</Fact>
            </dl>
          </SheetSection>
          <NodeHealth node={node} linked={out.length + inn.length > 0} reached={inn.length > 0} />
          {([["Links out", out, words.out, (e: (typeof out)[number]) => e.target], ["Links in", inn, words.in, (e: (typeof out)[number]) => e.source]] as const).map(([title, list, text, other]) => (
            <SheetSection key={title} title={title} count={list.length} defaultOpen={list.length > 0 && list.length <= 12}>
              <MoreList
                items={list}
                render={(e, i) => (
                  <button type="button" className="w-full text-left text-sm break-words hover:underline focus-visible:underline outline-none" onClick={() => onSelect(other(e))}>
                    {text[i]}
                  </button>
                )}
                empty={<p className="text-sm text-muted-foreground">None.</p>}
              />
            </SheetSection>
          ))}
        </>
      )}
    </DetailSheet>
  );
}
