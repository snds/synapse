// Structure by kind (SY-30, Stage L item L3.10): the four kinds first with their counts, the
// chosen kind as a compact table, and the source filter over the table, since it narrows this
// list and not the whole app. A file in the wrong place shows as one info banner, never as a pile
// of findings. The tree is for kinds and knowledge folders only, not every file. Unicron has no
// Tree Row yet (DESIGN-L G3), so the tree is NavSection's tree of NavItems, which carry the
// indent, the count and the open/close a Tree Row draws.
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  Banner, Button, FilterChip, FilterChipGroup, NavItem, NavSection, SectionHeader, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
  useAppFrame, type IconName,
} from "@unicron/ui";
import { projectChecksQuery } from "@/lib/engine";
import { ListRead } from "@/shared/list-states";
import { hrefTo } from "@/shell/nav";
import { AskAbout } from "@/shared/AskAbout";
import { cameFrom, kindLabel, kindOne, looseAsks, shownKind, summaryWords, treeRows, type TreeRow } from "./model";
import { itemsQuery, structureQuery } from "./queries";
import { Inset, WorkspaceHead } from "./WorkspaceView";

const KIND_ICON: Record<string, IconName> = { skill: "skill-level", knowledge: "book", framework: "layers", tool: "tools", rule: "rule", harness: "flow" };

/** The kinds and the knowledge folders, as one tree. */
function Kinds({ rows, kind, folder, source }: { rows: TreeRow[]; kind: string; folder?: string; source?: string }) {
  const [shut, setShut] = useState<Set<string>>(new Set());
  const top = rows.filter((r) => r.level === 0);
  const hasChildren = (k: string) => rows.some((r) => r.level === 1 && r.kind === k);
  const toggle = (k: string, open: boolean) => setShut((s) => { const n = new Set(s); if (open) n.delete(k); else n.add(k); return n; });
  return (
    <NavSection title="Kinds" count={top.length} tree>
      {rows
        .filter((r) => r.level === 0 || !shut.has(r.kind))
        .map((r) => (
          <NavItem
            key={r.id}
            label={r.label}
            icon={r.level === 0 ? KIND_ICON[r.kind] ?? "folder" : "folder"}
            count={r.count}
            level={r.level}
            current={r.kind === kind && (r.folder ?? undefined) === folder}
            href={hrefTo("/workspace", { kind: r.kind, folder: r.folder, source })}
            expanded={r.level === 0 && hasChildren(r.kind) ? !shut.has(r.kind) : undefined}
            onExpandedChange={r.level === 0 && hasChildren(r.kind) ? (open) => toggle(r.kind, open) : undefined}
          />
        ))}
    </NavSection>
  );
}

/** Files that sit outside every project in the projects area: one banner, with the way to ask about them. */
function Misplaced() {
  const q = useQuery(projectChecksQuery());
  const loose = looseAsks(q.data?.projects ?? []);
  if (loose.length === 0) return null;
  const files = loose.flatMap((a) => a.refs);
  const n = Math.max(files.length, loose.length);
  return (
    <Banner
      tone="info"
      title={n === 1 ? "1 file is in the wrong place" : `${n} files are in the wrong place`}
      body={loose.length === 1 ? `${loose[0].question} ${loose[0].fix}` : loose.map((a) => a.question).join(" ")}
      action={<AskAbout question={loose.length === 1 ? `${loose[0].question} ${loose[0].fix}` : loose.map((a) => a.question).join(" ")} />}
    />
  );
}

export function StructureView({ kind: asked, folder, source }: { kind?: string; folder?: string; source?: string }) {
  const frame = useAppFrame();
  const navigate = useNavigate();
  const structure = useQuery(structureQuery);
  const kind = shownKind(structure.data?.kinds ?? [], asked);
  const items = useQuery({ ...itemsQuery(kind, folder), enabled: !!structure.data });
  const all = items.data?.rows ?? [];
  const rows = source ? all.filter((r) => r.item.source === source) : all;
  const tree = structure.data ? treeRows(structure.data) : [];
  const title = folder ? `${kindLabel(kind)} // ${folder.split("/").pop()}` : kindLabel(kind);
  const setSource = (v: string) => void navigate({ to: "/workspace", search: (prev) => ({ ...prev, source: v === "all" ? undefined : v }), replace: true });
  const open = (path: string, from: string) => void navigate({ to: "/workspace", search: (prev) => ({ ...prev, item: path, from }) });

  return (
    <>
      <WorkspaceHead
        overline="Workspace"
        title="Workspace"
        sub="Everything your agents can use, sorted by kind."
        actions={<Button onClick={() => void navigate({ to: "/draft" })}>Add an item</Button>}
      />
      <Inset>
        <ListRead
          name="Workspace"
          loadingLabel="Reading the workspace"
          read={structure}
          empty={!!structure.data && structure.data.kinds.length === 0}
          emptyWords={{ title: "Nothing here yet.", body: "Add a skill, a note or a tool, or connect a source, and it shows here by kind." }}
          failedTitle="Couldn't read the workspace"
        >
          <div className={frame.layout === "expanded" ? "grid grid-cols-[--spacing(50)_minmax(0,1fr)] gap-10" : "flex flex-col gap-8"}>
            <Kinds rows={tree} kind={kind} folder={folder} source={source} />
            <section aria-label={title} className="flex min-w-0 flex-col gap-3">
              <SectionHeader title={`${title} // by source`} count={rows.length} />
              {(items.data?.sources.length ?? 0) > 1 && (
                <FilterChipGroup label="Source" scroll value={source ?? "all"} onValueChange={setSource}>
                  <FilterChip value="all" count={all.length}>All sources</FilterChip>
                  {items.data!.sources.map((s) => (
                    <FilterChip key={s.source} value={s.source} count={s.items}>{s.source}</FilterChip>
                  ))}
                </FilterChipGroup>
              )}
              <ListRead
                name={kindLabel(kind)}
                loadingLabel={`Reading the ${kindLabel(kind).toLowerCase()}`}
                read={items}
                empty={!!items.data && rows.length === 0}
                emptyWords={{ title: `No ${kindLabel(kind).toLowerCase()} yet.`, body: source ? "This source holds none of this kind." : "None of your sources holds this kind." }}
                failedTitle={`Couldn't read the ${kindLabel(kind).toLowerCase()}`}
              >
                <Table label={`${kindLabel(kind)}, by source`} selectable>
                  <colgroup>
                    <col className="w-44" />
                    <col />
                    <col className="w-64" />
                    <col className="w-28" />
                  </colgroup>
                  <TableHeader>
                    <TableRow>
                      <TableHead>{kindOne(kind)}</TableHead>
                      <TableHead>What it does (one line)</TableHead>
                      <TableHead>Came from</TableHead>
                      <TableHead>Summary</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {rows.map((r) => (
                      <TableRow key={`${r.item.source}:${r.item.path}`} onClick={() => open(r.item.path, r.item.source)}>
                        <TableCell>{r.item.name}</TableCell>
                        <TableCell>{r.l0 ?? r.item.description ?? ""}</TableCell>
                        <TableCell>{cameFrom(r.item)}</TableCell>
                        <TableCell>{summaryWords(r.summary)}</TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </ListRead>
              <Misplaced />
            </section>
          </div>
        </ListRead>
      </Inset>
    </>
  );
}
