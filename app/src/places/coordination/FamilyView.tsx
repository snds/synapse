// Coordination › the session family tree (SY-64; Figma page 06 Coordination, frame 8:7670). One
// project's thread, top to bottom in time: who started, forked or took over from whom, across apps
// and machines. Each node says how it began and when, and Live, Waiting or Ended in words, so state
// never rides on colour; each edge is labelled with what passed along it. The chosen session's
// details sit beside the tree. The engine is sy-hub's `family::tree` (L5.7), through
// `coord_family`.
//
// Unicron parts: PlaceHead, FilterChipGroup, FilterChip, SectionHeader, FieldRow, Button. Graph Node
// and Graph Edge are the harness diagrams' (`places/harnesses/diagram/parts.tsx`, G7 and G8), so
// the two read the same way; they aren't in Unicron's code library yet.
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameColumn, AppFrameInset, Banner, Button, FieldRow, FilterChip, FilterChipGroup, SectionHeader } from "@unicron/ui";
import type { ReactNode } from "react";
import type { FamilyEdge } from "@/generated/FamilyEdge";
import type { FamilyNode } from "@/generated/FamilyNode";
import { api } from "@/lib/engine";
import { NODE_H, NODE_W, type DiagramEdge, type DiagramNode, type Point } from "@/lib/harness-diagram";
import { GraphEdge, GraphNode } from "@/places/harnesses/diagram/parts";
import { PlaceHead } from "@/shared/PlaceHead";
import { HOW, NODE_STATE, appName, clock, edgeWords, layoutTree, machineName } from "./words";

type Tree = {
  projects: string[];
  nodes: FamilyNode[];
  edges: FamilyEdge[];
  names: Record<string, string | null>;
  holds: Record<string, string[]>;
};

const COL = NODE_W + 200;
const ROW = NODE_H + 72;
const PAD = 32;

export function FamilyView({ views }: { views: ReactNode }) {
  const navigate = useNavigate({ from: "/coordination" });
  const { project, session } = useSearch({ from: "/coordination" });
  const all = useQuery({ queryKey: ["coord_family", ""], queryFn: () => api<Tree>("coord_family", {}) });
  const chosenProject = project ?? all.data?.projects[0];
  const q = useQuery({
    queryKey: ["coord_family", chosenProject ?? ""],
    queryFn: () => api<Tree>("coord_family", { project: chosenProject }),
    enabled: !!chosenProject,
    refetchInterval: 10_000,
  });
  const t = q.data;
  const nodes = t?.nodes ?? [];
  const edges = t?.edges ?? [];
  const at = layoutTree(nodes, edges);
  const place = (id: string) => {
    const p = at.get(id) ?? { row: 0, col: 0 };
    return { x: PAD + p.col * COL, y: PAD + p.row * ROW };
  };
  const picked = nodes.find((n) => n.member.session === session) ?? nodes[nodes.length - 1];
  const machine = (d: string) => machineName(t?.names[d], d);
  const title = (n: FamilyNode) => `${appName(n.member.surface)} · ${machine(n.member.device)}`;
  const parentOf = (n: FamilyNode) => nodes.find((x) => x.member.session === n.member.parent);
  const width = Math.max(1, ...[...at.values()].map((p) => p.col + 1)) * COL + PAD;
  const height = Math.max(1, ...[...at.values()].map((p) => p.row + 1)) * ROW + PAD;

  const diagramNode = (n: FamilyNode): DiagramNode => {
    const { x, y } = place(n.member.session);
    return {
      id: n.member.session, kind: "step", of: "step", title: title(n), label: `${HOW[n.member.how]} // ${clock(n.member.began)}`,
      node: null, group: null, count: 1, column: 0, row: 0, x, y,
    };
  };
  const diagramEdge = (e: FamilyEdge, i: number): DiagramEdge | null => {
    if (!e.to || !at.has(e.from) || !at.has(e.to)) return null;
    const a = place(e.from);
    const b = place(e.to);
    const mid = a.y + NODE_H + (b.y - a.y - NODE_H) / 2;
    const points: Point[] = a.x === b.x
      ? [[a.x + NODE_W / 2, a.y + NODE_H], [b.x + NODE_W / 2, b.y]]
      : [[a.x + NODE_W / 2, a.y + NODE_H], [a.x + NODE_W / 2, mid], [b.x + NODE_W / 2, mid], [b.x + NODE_W / 2, b.y]];
    return { id: `e${i}`, kind: "context", from: e.from, to: e.to, shape: "down", points };
  };

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <PlaceHead
          overline="06 // Coordination"
          title="Session family tree"
          below={
            <>
              <p className="type-body text-text-secondary">Who started, forked or took over from whom.</p>
              {views}
            </>
          }
        />
        <AppFrameInset>
          <div className="flex flex-col gap-6">
            {(all.error ?? q.error) && <Banner tone="critical" title={((all.error ?? q.error) as Error).message} />}
            {(all.data?.projects.length ?? 0) > 0 && (
              <FilterChipGroup
                label="Project"
                scroll
                value={chosenProject ?? ""}
                onValueChange={(v) => void navigate({ search: (prev) => ({ ...prev, project: String(v), session: undefined }), replace: true })}
              >
                {all.data!.projects.map((p) => <FilterChip key={p} value={p}>{p}</FilterChip>)}
              </FilterChipGroup>
            )}
            {all.isSuccess && all.data.projects.length === 0 ? (
              <p className="type-body text-text-secondary">No sessions yet. The tree grows as apps start, fork and hand off.</p>
            ) : (
              <div className="grid grid-cols-1 gap-8 lg:grid-cols-[1fr_280px]">
                <div className="overflow-auto border bg-surface-raised" role="group" aria-label={`The ${chosenProject ?? ""} thread`}>
                  <div className="relative" style={{ width: width + 120, height }}>
                    <svg aria-hidden className="absolute inset-0" width={width + 120} height={height}>
                      {edges.map((e, i) => {
                        const d = diagramEdge(e, i);
                        return d ? <GraphEdge key={d.id} e={d} state={e.pending ? "pulse" : "ran"} /> : null;
                      })}
                    </svg>
                    {edges.map((e, i) => {
                      const d = diagramEdge(e, i);
                      if (!d) return null;
                      const [x, y] = d.points[Math.floor(d.points.length / 2)];
                      return (
                        <span key={`l${i}`} className="type-caption absolute whitespace-nowrap text-text-secondary" style={{ left: x + 8, top: y - 18 }}>
                          {edgeWords(e)}
                        </span>
                      );
                    })}
                    {nodes.map((n) => {
                      const d = diagramNode(n);
                      const chosen = picked?.member.session === n.member.session;
                      return (
                        <div key={d.id}>
                          <GraphNode
                            d={d}
                            state={chosen ? "selected" : n.state === "live" || n.state === "waiting" ? "ran" : "idle"}
                            tabbable={chosen}
                            // The words on show, in their order (WCAG 2.5.3, label in name), then the state beside it.
                            name={`${HOW[n.member.how]}, ${clock(n.member.began)}${!chosen && (n.state === "live" || n.state === "waiting") ? ", ran" : ""}: ${title(n)}, ${NODE_STATE[n.state] ?? n.state}`}
                            describedBy=""
                            onChoose={() => void navigate({ search: (prev) => ({ ...prev, session: n.member.session }), replace: true })}
                            onFocus={() => {}}
                          />
                          <span className="type-ui absolute text-text-body" style={{ left: d.x + NODE_W + 12, top: d.y + NODE_H / 2 - 10 }}>
                            {NODE_STATE[n.state] ?? n.state}
                          </span>
                        </div>
                      );
                    })}
                  </div>
                </div>
                {picked && (
                  <section aria-label="Selected session" className="flex flex-col gap-4">
                    <SectionHeader title="Selected session" />
                    <div className="flex flex-col">
                      <FieldRow size="stacked" label="App and machine">{title(picked)}</FieldRow>
                      <FieldRow size="stacked" label="Began">
                        {parentOf(picked)
                          ? `${clock(picked.member.began)}, ${HOW[picked.member.how].toLowerCase()} from the ${clock(parentOf(picked)!.member.began)} session`
                          : `${clock(picked.member.began)}, ${HOW[picked.member.how].toLowerCase()}`}
                      </FieldRow>
                      <FieldRow size="stacked" label="Working on">{picked.member.via ?? picked.member.branch ?? "—"}</FieldRow>
                      <FieldRow size="stacked" label="Holds">{(t?.holds[picked.member.session] ?? []).join(", ") || "Nothing"}</FieldRow>
                      <FieldRow size="stacked" label="State">{NODE_STATE[picked.state] ?? picked.state}</FieldRow>
                    </div>
                    <div className="flex flex-wrap gap-2">
                      {picked.state !== "ended" && picked.state !== "elsewhere" && (
                        <Button onClick={() => void navigate({ search: { view: "handoff", session: picked.member.session } })}>Open the handoff</Button>
                      )}
                      <Button variant="outline" onClick={() => void navigate({ search: { view: "claims" } })}>Show its claims</Button>
                    </div>
                  </section>
                )}
              </div>
            )}
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
