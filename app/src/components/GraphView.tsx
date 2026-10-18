import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import Graph from "graphology";
import Sigma from "sigma";
import { EdgeArrowProgram, EdgeLineProgram } from "sigma/rendering";
import {
  Button, buttonVariants, DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuLabel, DropdownMenuSeparator,
  DropdownMenuTrigger, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, Input, NativeSelect, NativeSelectOption,
  Spinner, Switch, ToggleGroup, ToggleGroupItem, cn,
} from "@unicron/ui";
import { DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { changedOn } from "@/components/Inspector";
import { Page, SampleTag } from "@/components/Page";
import { useShell } from "@/components/Shell";
import type { Graph as GraphData } from "@/generated/Graph";
import type { GraphNode } from "@/generated/GraphNode";
import { SOURCE, api } from "@/lib/engine";
import { type Filters, EDGE_STYLES, describeEdges, edgeStyle, layout, oklchToHex, regionOf, visible } from "@/lib/graph";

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
 * The 2D graph (Stage 2 item 10): every typed file, laid out with domains as regions, areas as
 * clusters and spokes around their hub. The list version has the same information and works by
 * keyboard (S10).
 */
export function GraphView() {
  const search = useSearch({ from: "/graph" });
  const navigate = useNavigate({ from: "/graph" });
  const data = useQuery(graphQuery);
  const view: View = search.view === "list" ? "list" : "graph";
  const selected = search.node;
  const select = (node?: string) => navigate({ search: (prev) => ({ ...prev, node }), replace: true });
  const [filters, setFilters] = useState<Filters>({ types: [] });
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
      <div className="flex flex-wrap items-center gap-2 border-b px-4 py-2">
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
        <DropdownMenu>
          <DropdownMenuTrigger render={<Button variant="outline" />}>
            Types{filters.types.length > 0 && <span className="tabular-nums"> ({filters.types.length})</span>}
            <Icon name="keyboard_arrow_down" />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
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
          </DropdownMenuContent>
        </DropdownMenu>
        <div>
          <NativeSelect aria-label="Region" value={filters.region ?? ""} onChange={(e) => setFilters({ ...filters, region: e.target.value || undefined })}>
            <NativeSelectOption value="">Every region</NativeSelectOption>
            {regions.map((r) => <NativeSelectOption key={r} value={r}>{r}</NativeSelectOption>)}
          </NativeSelect>
        </div>
        <div>
          <NativeSelect
            aria-label="Changed within"
            value={filters.days === undefined ? "" : String(filters.days)}
            onChange={(e) => setFilters({ ...filters, days: e.target.value ? Number(e.target.value) : undefined })}
          >
            <NativeSelectOption value="">Any time</NativeSelectOption>
            <NativeSelectOption value="7">Changed this week</NativeSelectOption>
            <NativeSelectOption value="30">Changed this month</NativeSelectOption>
            <NativeSelectOption value="90">Changed in 90 days</NativeSelectOption>
          </NativeSelect>
        </div>
        <label className="flex items-center gap-2 text-sm">
          <Switch checked={filters.issues ?? false} onCheckedChange={(on: boolean) => setFilters({ ...filters, issues: on || undefined })} />
          With issues
        </label>
        <div className="flex-1" />
        <span className="text-xs text-muted-foreground tabular-nums">
          {(view === "graph" ? drawn : shown).length.toLocaleString()} of {nodes.length.toLocaleString()} files
        </span>
        {SOURCE === "sample" && <SampleTag />}
      </div>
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
          <GraphCanvas data={data.data!} types={types} filters={{ ...filters, query: undefined }} selected={selected} onSelect={select} />
          <Legend kinds={[...new Set(edges.map((e) => e.kind))]} />
        </div>
      ) : (
        <NodeList nodes={shown} data={data.data!} selected={selected} onSelect={select} />
      )}
    </Page>
  );
}

/** The WebGL view. Filters and the selection change what's drawn, never the layout. */
function GraphCanvas({ data, types, filters, selected, onSelect }: {
  data: GraphData;
  types: string[];
  filters: Filters;
  selected?: string;
  onSelect: (node?: string) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const sigma = useRef<Sigma | null>(null);
  const state = useRef({ filters, selected, onSelect });
  state.current = { filters, selected, onSelect };
  const { theme } = useShell();
  const [unavailable, setUnavailable] = useState(false);
  const navigate = useNavigate({ from: "/graph" });

  useEffect(() => {
    const dark = document.documentElement.classList.contains("dark");
    const colors = palette(dark);
    const at = layout(data.nodes);
    const degree = new Map<string, number>();
    for (const e of data.edges) {
      degree.set(e.source, (degree.get(e.source) ?? 0) + 1);
      degree.set(e.target, (degree.get(e.target) ?? 0) + 1);
    }
    const g = new Graph({ multi: true, type: "directed" });
    for (const n of data.nodes) {
      const p = at.get(n.path)!;
      g.addNode(n.path, {
        x: p.x,
        y: p.y,
        label: n.label,
        size: Math.min(10, 2.5 + Math.sqrt(degree.get(n.path) ?? 0) * 0.7),
        color: colors.node(types.indexOf(n.node_type ?? "unknown")),
      });
    }
    data.edges.forEach((e, i) => {
      if (!g.hasNode(e.source) || !g.hasNode(e.target)) return;
      const style = edgeStyle(e.kind);
      g.addDirectedEdgeWithKey(`e${i}`, e.source, e.target, {
        kind: e.kind,
        color: colors.edge(style.hue),
        type: style.arrow ? "arrow" : "line",
        size: style.arrow ? 1.2 : 0.6,
      });
    });
    const neighbors = (node: string) => new Set([node, ...g.neighbors(node)]);
    let near = state.current.selected && g.hasNode(state.current.selected) ? neighbors(state.current.selected) : null;
    const now = Date.now() / 1000;
    const byPath = new Map(data.nodes.map((n) => [n.path, n]));
    // Without WebGL (some virtual machines, a disabled GPU) Sigma can't draw: say so, and offer the list.
    const probe = document.createElement("canvas");
    if (!probe.getContext("webgl2") && !probe.getContext("webgl")) {
      setUnavailable(true);
      return;
    }
    let s: Sigma;
    try {
      s = new Sigma(g, host.current!, {
      renderEdgeLabels: true,
      defaultEdgeType: "line",
      edgeProgramClasses: { arrow: EdgeArrowProgram, line: EdgeLineProgram },
      labelColor: { color: colors.label },
      edgeLabelColor: { color: colors.muted },
      labelFont: "Inter, system-ui, sans-serif",
      edgeLabelFont: "Inter, system-ui, sans-serif",
      labelRenderedSizeThreshold: 7,
      // The hovered or selected label on a card in the theme's colors (Sigma's default is a white box).
      defaultDrawNodeHover: (ctx, d, settings) => {
        const size = settings.labelSize;
        ctx.font = `${settings.labelWeight} ${size}px ${settings.labelFont}`;
        const w = d.label ? ctx.measureText(d.label).width : 0;
        const pad = 4;
        const x = d.x + d.size + 3;
        ctx.fillStyle = colors.card;
        ctx.strokeStyle = colors.border;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.roundRect(x - pad, d.y - size / 2 - pad, w + pad * 2, size + pad * 2, 4);
        ctx.fill();
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(d.x, d.y, d.size + 2, 0, Math.PI * 2);
        ctx.strokeStyle = colors.label;
        ctx.lineWidth = 1.5;
        ctx.stroke();
        if (d.label) {
          ctx.fillStyle = colors.label;
          ctx.fillText(d.label, x, d.y + size / 3);
        }
      },
      zIndex: true,
      nodeReducer: (node, attrs) => {
        const n = byPath.get(node)!;
        const out = { ...attrs };
        if (!visible(n, state.current.filters, now)) return { ...out, hidden: true };
        if (near) {
          if (node === state.current.selected) return { ...out, highlighted: true, zIndex: 2, forceLabel: true };
          if (near.has(node)) return { ...out, zIndex: 1, forceLabel: true };
          return { ...out, color: colors.faded, label: "", zIndex: 0 };
        }
        return out;
      },
      edgeReducer: (edge, attrs) => {
        const [a, b] = g.extremities(edge);
        const out = { ...attrs };
        if (!visible(byPath.get(a)!, state.current.filters, now) || !visible(byPath.get(b)!, state.current.filters, now)) {
          return { ...out, hidden: true };
        }
        if (near) {
          const sel = state.current.selected;
          if (a === sel || b === sel) {
            // Relations share the arrow pattern, so they carry their kind in words. Plain links are
            // already told apart by theirs (a thin line, no arrow), and labeling every one piles up.
            const style = edgeStyle(attrs.kind as string);
            const label = style.arrow || style.hue !== "neutral" ? style.words : "";
            return { ...out, label, forceLabel: label !== "", size: (attrs.size as number) * 1.8, zIndex: 1 };
          }
          return { ...out, hidden: true };
        }
        return out;
      },
    });
    } catch {
      setUnavailable(true);
      return;
    }
    s.on("clickNode", ({ node }) => state.current.onSelect(node));
    s.on("clickStage", () => state.current.onSelect(undefined));
    s.on("enterNode", () => { if (host.current) host.current.style.cursor = "pointer"; });
    s.on("leaveNode", () => { if (host.current) host.current.style.cursor = ""; });
    sigma.current = s;
    const resize = new ResizeObserver(() => s.resize());
    resize.observe(host.current!);
    // The selection and filters reach the reducers through refs; this redraws when they change.
    const redraw = () => {
      const sel = state.current.selected;
      near = sel && g.hasNode(sel) ? neighbors(sel) : null;
      s.refresh();
    };
    (s as Sigma & { redraw?: () => void }).redraw = redraw;
    return () => {
      resize.disconnect();
      s.kill();
      sigma.current = null;
    };
  }, [data, types, theme]);

  useEffect(() => {
    const s = sigma.current as (Sigma & { redraw?: () => void }) | null;
    if (!s) return;
    s.redraw?.();
    if (selected && s.getGraph().hasNode(selected)) {
      const d = s.getNodeDisplayData(selected);
      if (d) void s.getCamera().animate({ x: d.x, y: d.y, ratio: Math.min(s.getCamera().ratio, 0.4) }, { duration: 350 });
    }
  }, [selected, filters]);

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
  return (
    <div
      ref={host}
      role="img"
      aria-label={`Graph of ${data.nodes.length} files. The List view has the same information and works by keyboard.`}
      className="absolute inset-0"
    />
  );
}

/** What each kind of edge looks like: its color, whether it's an arrow, and its words. */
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
                <line x1="1" y1="4" x2={s.arrow ? 15 : 21} y2="4" stroke={colors.edge(s.hue)} strokeWidth="2" />
                {s.arrow && <path d="M14 0 L21 4 L14 8 Z" fill={colors.edge(s.hue)} />}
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
          <Link to="/library" search={{ file: node.path }} className={buttonVariants({ variant: "outline" })}>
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
