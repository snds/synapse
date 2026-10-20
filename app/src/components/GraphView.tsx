import { useCallback, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import {
  Button, buttonVariants, DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel,
  DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuSub, DropdownMenuSubContent,
  DropdownMenuSubTrigger, DropdownMenuTrigger, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, Input, NativeSelect, NativeSelectOption,
  Spinner, Toggle, ToggleGroup, ToggleGroupItem, cn,
} from "@unicron/ui";
import { DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { Graph3D, type Graph3DHandle, type Palette3D } from "@/components/Graph3D";
import { changedOn } from "@/components/Inspector";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { useShell } from "@/components/Shell";
import type { Graph as GraphData } from "@/generated/Graph";
import type { GraphNode } from "@/generated/GraphNode";
import { SOURCE, api } from "@/lib/engine";
import { type Filters, EDGE_STYLES, describeEdges, edgeStyle, oklchToHex, regionOf, visible } from "@/lib/graph";

const graphQuery = { queryKey: ["graph"], queryFn: () => api<GraphData>("graph"), staleTime: 30_000 };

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
  const view: View = search.view === "list" ? "list" : "graph";
  const selected = search.node;
  const select = (node?: string) => navigate({ search: (prev) => ({ ...prev, node }), replace: true });
  const flat = !!search.flat;
  const height = search.height ?? "structure";
  const setFlat = (on: boolean) => navigate({ search: (prev) => ({ ...prev, flat: on || undefined }), replace: true });
  const [filters, setFilters] = useState<Filters>({ types: [] });
  // How many filters are on, for the Filters button.
  const active = (filters.types.length > 0 ? 1 : 0) + (filters.region ? 1 : 0) + (filters.days !== undefined ? 1 : 0) + (filters.issues ? 1 : 0);
  const nodes = data.data?.nodes ?? [];
  const edges = data.data?.edges ?? [];
  const types = useMemo(() => [...new Set(nodes.map((n) => n.node_type ?? "unknown"))].sort(), [nodes]);
  const regions = useMemo(() => [...new Set(nodes.map(regionOf))].sort(), [nodes]);
  const now = Date.now() / 1000;
  // In the list the find box filters; in the graph it only finds, so the picture keeps its context.
  const shown = useMemo(() => nodes.filter((n) => visible(n, filters, now)), [nodes, filters, now]);
  const drawn = useMemo(() => nodes.filter((n) => visible(n, { ...filters, query: undefined }, now)), [nodes, filters, now]);
  const byPath = useMemo(() => new Map(nodes.map((n) => [n.path, n])), [nodes]);
  const chosen = selected ? byPath.get(selected) : undefined;

  return (
    <Page place="graph">
      <NodeDetails node={chosen} data={data.data} onSelect={select} typeIndex={types.indexOf(chosen?.node_type ?? "unknown")} onClose={() => select(undefined)} />
      <PaneBar className="h-auto min-h-12 flex-wrap px-4 py-1.5">
        <ToggleGroup
          variant="outline"
          aria-label="View"
          value={[view]}
          onValueChange={(v: string[]) => {
            const next = v.find((x) => x !== view) ?? view;
            void navigate({ search: (prev) => ({ ...prev, view: next === "list" ? "list" : undefined }), replace: true });
          }}
        >
          <ToggleGroupItem value="graph">Graph</ToggleGroupItem>
          <ToggleGroupItem value="list">List</ToggleGroupItem>
        </ToggleGroup>
        {view === "graph" && (
          <>
            <Toggle variant="outline" aria-label="Flatten to the 2D map" pressed={flat} onPressedChange={(on: boolean) => setFlat(on)}>
              <Icon name="layers" /> Flatten
            </Toggle>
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
        <div className="w-48">
          <Input
            value={filters.query ?? ""}
            onChange={(e) => setFilters({ ...filters, query: e.target.value })}
            onKeyDown={(e) => {
              if (e.key === "Enter" && shown[0]) select(shown[0].path);
            }}
            placeholder="Find a file"
            aria-label="Find a file; Enter selects the first match"
          />
        </div>
        {/* One menu for the filters, so the toolbar stays one 48px row at the window's default width. */}
        <DropdownMenu>
          <DropdownMenuTrigger render={<Button variant="outline" />}>
            <Icon name="filter_list" data-icon="inline-start" /> Filters
            {active > 0 && <span className="tabular-nums"> ({active})</span>}
            <Icon name="keyboard_arrow_down" />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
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
            {active > 0 && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={() => setFilters({ query: filters.query, types: [] })}>Clear filters</DropdownMenuItem>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
        <div className="flex-1" />
        <span className="text-xs text-muted-foreground tabular-nums">
          {(view === "graph" ? drawn : shown).length.toLocaleString()} of {nodes.length.toLocaleString()} files
        </span>
        {SOURCE === "sample" && <SampleTag />}
      </PaneBar>
      {data.isPending ? (
        <p className="flex items-center gap-2 p-6 text-sm text-muted-foreground"><Spinner /> Reading the graph…</p>
      ) : data.isError ? (
        <p className="p-6 text-sm text-danger-text">Couldn't read the graph: {String(data.error)}</p>
      ) : nodes.length === 0 ? (
        <Empty>
          <EmptyHeader>
            <EmptyMedia variant="icon"><Icon name="hub" /></EmptyMedia>
            <EmptyTitle>No typed files to draw</EmptyTitle>
          </EmptyHeader>
        </Empty>
      ) : view === "graph" ? (
        <div className="relative min-h-0 flex-1">
          <GraphStage data={data.data!} types={types} filters={filters} selected={selected} onSelect={select} flat={flat} height={height} onFlat={setFlat} />
          <Legend kinds={[...new Set(edges.map((e) => e.kind))]} />
        </div>
      ) : (
        <NodeList nodes={shown} data={data.data!} selected={selected} onSelect={select} />
      )}
    </Page>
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
function GraphStage({ data, types, filters, selected, onSelect, flat, height, onFlat }: {
  data: GraphData;
  types: string[];
  filters: Filters;
  selected?: string;
  onSelect: (node?: string) => void;
  flat: boolean;
  height: "structure" | "recency";
  onFlat: (on: boolean) => void;
}) {
  const { theme } = useShell();
  const navigate = useNavigate({ from: "/graph" });
  const [unavailable, setUnavailable] = useState(false);
  const onUnavailable = useCallback(() => setUnavailable(true), []);
  const handle = useRef<Graph3DHandle | null>(null);
  // In the graph, the find box only finds: the picture keeps its context.
  const drawFilters = useMemo(() => ({ ...filters, query: undefined }), [filters]);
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
          <EmptyMedia variant="icon"><Icon name="hub" /></EmptyMedia>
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
        filters={drawFilters}
        selected={selected}
        onSelect={onSelect}
        flat={flat}
        height={height}
        colors={colors}
        onUnavailable={onUnavailable}
        handle={handle}
      />
      <p className="pointer-events-none absolute right-3 bottom-3 rounded-md border bg-card/90 px-2 py-1 type-meta text-muted-foreground shadow-sm">
        {flat ? "Drag to pan · scroll to zoom · F lifts it" : "Drag to turn · right-drag to pan · scroll to zoom · F flattens"}
      </p>
    </div>
  );
}

/** What each kind of edge looks like: its color, solid (a typed relation) or dashed (a text link), and its words. */
function Legend({ kinds }: { kinds: string[] }) {
  const dark = document.documentElement.classList.contains("dark");
  const colors = palette(dark);
  const shown = Object.keys(EDGE_STYLES).filter((k) => kinds.includes(k)).concat(kinds.filter((k) => !(k in EDGE_STYLES)).sort());
  return (
    <div className="pointer-events-none absolute bottom-3 left-3 rounded-md border bg-card/90 p-2 text-xs shadow-sm">
      <p className="mb-1 font-medium">Edges</p>
      <ul className="grid grid-cols-2 gap-x-4 gap-y-0.5">
        {shown.map((k) => {
          const s = edgeStyle(k);
          return (
            <li key={k} className="flex items-center gap-1.5">
              <svg width="22" height="8" aria-hidden>
                <line x1="1" y1="4" x2="21" y2="4" stroke={colors.edge(s.hue)} strokeWidth="2" strokeDasharray={s.arrow ? undefined : "3 2"} />
              </svg>
              <span>{s.words}</span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

const LIST_PAGE = 300;

/** The list version: the same nodes and edges in words, by keyboard (S10). */
function NodeList({ nodes, data, selected, onSelect }: { nodes: GraphNode[]; data: GraphData; selected?: string; onSelect: (n?: string) => void }) {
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
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <table className="w-full text-sm">
        <caption className="sr-only">Files in the graph, with their links</caption>
        <thead className="sticky top-0 bg-background text-left text-xs text-muted-foreground">
          <tr className="border-b">
            <th scope="col" className="w-full px-4 py-2 font-medium">File</th>
            <th scope="col" className="px-2 py-2 font-medium">Type</th>
            <th scope="col" className="px-2 py-2 font-medium">Region</th>
            <th scope="col" className="px-2 py-2 text-right font-medium whitespace-nowrap">Links out</th>
            <th scope="col" className="px-2 py-2 text-right font-medium whitespace-nowrap">Links in</th>
            <th scope="col" className="px-4 py-2 text-right font-medium">Issues</th>
          </tr>
        </thead>
        <tbody>
          {nodes.slice(0, limit).map((n) => (
            <tr key={n.path} className={cn("border-b", selected === n.path && "bg-accent")}>
              <td className="max-w-0 px-4 py-1.5">
                <button
                  type="button"
                  aria-current={selected === n.path ? "true" : undefined}
                  onClick={() => onSelect(n.path)}
                  className="block w-full truncate text-left outline-none focus-visible:underline"
                  title={n.path}
                >
                  {n.label} <span className="text-xs text-muted-foreground">{n.path}</span>
                </button>
              </td>
              <td className="px-2 py-1.5 text-muted-foreground">{n.node_type ?? "unknown"}</td>
              <td className="px-2 py-1.5 whitespace-nowrap text-muted-foreground">{regionOf(n)}</td>
              <td className="px-2 py-1.5 text-right tabular-nums">{counts.out.get(n.path) ?? 0}</td>
              <td className="px-2 py-1.5 text-right tabular-nums">{counts.inn.get(n.path) ?? 0}</td>
              <td className={cn("px-4 py-1.5 text-right tabular-nums", n.issues > 0 && "text-warning-text")}>{n.issues}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {nodes.length > limit && (
        <div className="p-3">
          <Button variant="outline" onClick={() => setLimit(nodes.length)}>Show all {nodes.length.toLocaleString()}</Button>
        </div>
      )}
    </div>
  );
}

/** The selected node (F2): what it is, then every edge in words, each a way to move along it. */
function NodeDetails({ node, data, onSelect, typeIndex, onClose }: { node?: GraphNode; data?: GraphData; onSelect: (n?: string) => void; typeIndex: number; onClose: () => void }) {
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
            <Icon name="edit_note" /> Open in the Library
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
              <Fact label="Issues"><span className={cn("tabular-nums", node.issues > 0 && "text-warning-text")}>{node.issues}</span></Fact>
              <Fact label="Changed">{node.modified ? changedOn(node.modified) : "unknown"}</Fact>
            </dl>
          </SheetSection>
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
