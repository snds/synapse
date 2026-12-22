import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameInset, EmptyState, IconTile, ListRow, NavItem, NavSection, SearchField, SectionHeader, Skeleton, StatusOrb, formatNavCount, toast, useAppFrame } from "@unicron/ui";
import { ListDetail, NothingChosen, useBlockInHead } from "@/shared/list-detail";
import { KnowledgeViews } from "@/places/knowledge/KnowledgeViews";
import type { Graph as GraphData } from "@/generated/Graph";
import { PlaceHead } from "@/shared/PlaceHead";
import { TodaysNote } from "@/places/knowledge/TodaysNote";
import { forYou } from "@/lib/remedy";
import { type EditorHandle } from "@/components/Editor";
import { anchorOffset } from "@/lib/links";
import { remember } from "@/lib/palette";
import { counted } from "@/lib/remedy";
import { type Folder, buildTree, resolveLink } from "@/lib/doc";
import { type Entry, api, filesQuery, overviewQuery } from "@/lib/engine";
import { NoteDetail } from "@/places/knowledge/NoteDetail";
import { MemoryList } from "@/places/knowledge/MemoryList";
import { ClockTime, metaLine } from "@/shared/ClockTime";

/** The Library (Stage 2 item 9): the workspace's files in its own layout, an editor, and each file's details. */
export function LibraryView() {
  const { file, item, view, folder } = useSearch({ from: "/library" });
  const navigate = useNavigate({ from: "/library" });
  const files = useQuery(filesQuery);
  const entries = useMemo(() => files.data ?? [], [files.data]);
  const editor = useRef<EditorHandle>(null);
  useEffect(() => {
    if (file) remember({ kind: "file", id: file, label: file.split("/").pop() ?? file });
  }, [file]);
  // A file opens in the view it was picked from.
  const openPath = useCallback((path: string) => navigate({ search: (prev) => ({ file: path, view: prev.view, folder: prev.folder }) }), [navigate]);
  const openFolder = useCallback((path: string) => navigate({ search: (prev) => ({ ...prev, folder: path || undefined }) }), [navigate]);
  // A link to a line in the file (D107: `item=d107`, a heading's anchor): once the text is in the
  // editor, the cursor goes there and it scrolls into view.
  useEffect(() => {
    if (!file || !item) return;
    let tries = 40;
    const find = () => {
      const text = editor.current?.text();
      if (!text) {
        if (tries-- > 0) timer = setTimeout(find, 75);
        return;
      }
      const at = anchorOffset(text, item);
      if (at >= 0) editor.current?.focusAt(at);
      else toast.error(`“${item}” isn't in this file any more.`);
    };
    let timer = setTimeout(find, 0);
    return () => clearTimeout(timer);
  }, [file, item]);
  const openLink = useCallback(
    (target: string) => {
      const path = resolveLink(target, entries);
      if (path) void openPath(path);
    },
    [entries, openPath],
  );

  const blockHere = useBlockInHead();
  const frame = useAppFrame();
  // The List view puts what needs a fix first, so beside it the first of those is open until a
  // press picks another (Y-12; 4.0 "Nothing chosen"). Folders opens nothing by itself.
  const fixes = useNeedsAFix();
  const shownFile = file ?? (frame.split && view !== "folders" && view !== "memory" ? fixes[0]?.[0] : undefined);
  // The same count as the sidebar's and the phone tab's: the files the index covers.
  const notes = useQuery(overviewQuery).data?.coverage.files;
  const back = () => void navigate({ search: (prev) => ({ ...prev, file: undefined, item: undefined, focus: undefined }) });
  const list = (
    <>
      <PlaceHead
        title="Knowledge"
        meta={notes && !frame.phone ? `${notes.toLocaleString("en-US")} notes` : undefined}
        actions={<TodaysNote />}
        waiting={blockHere}
        below={<KnowledgeViews />}
      />
      {/* List (drawn): what needs a fix, then what changed lately. Folders: the workspace's own layout (Y-12). */}
      {view === "folders" ? (
        <FileTree entries={entries} loading={files.isPending} selected={file} folder={folder ?? (file ? folderOf(file) : "")} onOpen={openPath} onFolder={openFolder} />
      ) : view === "memory" ? (
        <MemoryList selected={file} onOpen={openPath} />
      ) : (
        <>
          <NeedsAFix selected={shownFile} onOpen={openPath} />
          <Recent selected={shownFile} onOpen={openPath} />
        </>
      )}
    </>
  );
  const detail = shownFile ? (
    <NoteDetail key={shownFile} path={shownFile} entries={entries} editor={editor} onOpen={openPath} onOpenLink={openLink} onBack={back} />
  ) : (
    <AppFrameInset>
      <NothingChosen section="Knowledge" thing="a note" />
    </AppFrameInset>
  );
  return (
    <ListDetail
      label="Knowledge"
      thing="a note"
      list={list}
      detail={detail}
      open={!!file}
      onBack={back}
    />
  );
}

/**
 * "Needs a fix" (drawn: Mobile / 08, Desktop / 06): the notes a check that is yours fails on, first,
 * each with its check.
 */
function useNeedsAFix(): [string, string[]][] {
  const overview = useQuery(overviewQuery);
  return useMemo(() => {
    const by = new Map<string, string[]>();
    for (const i of overview.data ? forYou(overview.data.issues, overview.data) : []) {
      for (const n of i.nodes) if (/\.md$/i.test(n)) by.set(n, [...new Set([...(by.get(n) ?? []), i.check])]);
    }
    return [...by].sort((a, b) => a[0].localeCompare(b[0]));
  }, [overview.data]);
}

function NeedsAFix({ selected, onOpen }: { selected?: string; onOpen: (path: string) => void }) {
  const frame = useAppFrame();
  const byFile = useNeedsAFix();
  if (byFile.length === 0) return null;
  return (
    <section aria-labelledby="knowledge-fix" className="flex flex-col pb-6">
      <AppFrameInset>
        <SectionHeader id="knowledge-fix" title="Needs a fix" count={byFile.length > 5 ? `${formatNavCount(5)} of ${formatNavCount(byFile.length)}` : byFile.length} />
      </AppFrameInset>
      <ul className="flex flex-col">
        {byFile.slice(0, 5).map(([path, checks]) => (
          <ListRow
            key={path}
            render={<li />}
            leading={<IconTile size="s" icon="document" />}
            title={<NoteName path={path} />}
            meta={[folderOf(path), checks.join(" · ")].filter(Boolean).join(" · ")}
            status={<span className="flex items-center gap-1.5 whitespace-nowrap"><StatusOrb size="xs" tooltip={false} state="needs-you" />{checks.length === 1 ? "1 check" : `${checks.length} checks`}</span>}
            selected={frame.split && selected === path}
            onClick={() => onOpen(path)}
          />
        ))}
      </ul>
    </section>
  );
}

/** The graph, read under Graph's own key so the two share it; GraphView itself brings the 3D view, which the list doesn't need. */
const graphQuery = { queryKey: ["graph"], queryFn: () => api<GraphData>("graph"), staleTime: 30_000 };

/** How many notes "Recent" lists. */
const RECENT = 12;

/**
 * "Recent" (drawn: Mobile / 08, Desktop / 06): the typed files changed last, newest first. `files`
 * has no modified time; the graph has one for every typed file (Y-12), so Recent lists those.
 */
function Recent({ selected, onOpen }: { selected?: string; onOpen: (path: string) => void }) {
  const frame = useAppFrame();
  const graph = useQuery(graphQuery);
  const recent = useMemo(
    () => [...(graph.data?.nodes ?? [])].filter((n) => n.modified > 0 && /\.md$/i.test(n.path)).sort((a, b) => b.modified - a.modified).slice(0, RECENT),
    [graph.data],
  );
  if (graph.isPending) return <AppFrameInset><Skeleton variant="row" /></AppFrameInset>;
  if (recent.length === 0) return null;
  return (
    <section aria-labelledby="knowledge-recent" className="flex flex-col pb-8">
      <AppFrameInset>
        <SectionHeader id="knowledge-recent" title="Recent" count={recent.length} />
      </AppFrameInset>
      <ul className="flex flex-col">
        {recent.map((n) => (
          <ListRow
            key={n.path}
            render={<li />}
            leading={<IconTile size="s" icon="document" />}
            title={<NoteName path={n.path} />}
            meta={metaLine(folderOf(n.path), n.node_type)}
            status={<ClockTime at={n.modified * 1000} />}
            selected={frame.split && selected === n.path}
            onClick={() => onOpen(n.path)}
          />
        ))}
      </ul>
    </section>
  );
}

/** A note's file name, in mono as the canvas draws it (v66); its folder goes in the meta line. */
function NoteName({ path }: { path: string }) {
  const parts = path.split("/");
  // A file named for its role (SKILL.md, README.md) says nothing alone: its folder names it.
  const generic = /^(\d+-)?(skill|readme|index|session-state)\.md$/i.test(parts.at(-1) ?? "");
  return <span className="font-mono [overflow-wrap:anywhere]">{parts.slice(generic ? -2 : -1).join("/")}</span>;
}

/** The folder a note sits in, or nothing at the workspace's root. */
const folderOf = (path: string): string => path.split("/").slice(0, -1).join("/");

/** The folders that hold a path. */
function ancestors(path?: string): string[] {
  if (!path) return [];
  const parts = path.split("/").slice(0, -1);
  return parts.map((_, i) => parts.slice(0, i + 1).join("/"));
}

/**
 * Folders (Y-12, canvas v66): the workspace's folders as a tree, and under it the notes in the
 * folder picked, each with its title. The tree holds folders only, so it stays short; a note the
 * checks name, or one the index couldn't type, has a mark that says which. Folders show no count:
 * a count in a tree item fails axe's label-content-name-mismatch (a Unicron gap). The folders that
 * hold the open file start open. While the filter has text the tree becomes a flat list of the
 * matching notes, each with its full path.
 */
/** How many notes a folder lists before it asks for a narrower folder or a filter. */
const CAP = 200;

function FileTree({ entries, loading, selected, folder, onOpen, onFolder }: {
  entries: Entry[];
  loading: boolean;
  selected?: string;
  /** The folder whose notes show: "" is the workspace's top level. */
  folder: string;
  onOpen: (path: string) => void;
  onFolder: (path: string) => void;
}) {
  const frame = useAppFrame();
  const [filter, setFilter] = useState("");
  const tree = useMemo(() => buildTree(entries), [entries]);
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set([...ancestors(selected), ...ancestors(`${folder}/x`)]));
  useEffect(() => {
    if (selected) setExpanded((prev) => new Set([...prev, ...ancestors(selected)]));
  }, [selected]);
  const overview = useQuery(overviewQuery);
  const issuesOn = useMemo(() => {
    const by = new Map<string, number>();
    for (const i of overview.data?.issues ?? []) for (const n of i.nodes) by.set(n, (by.get(n) ?? 0) + 1);
    return by;
  }, [overview.data]);
  const q = filter.trim().toLowerCase();
  const matches = q ? entries.filter((e) => e.path.toLowerCase().includes(q) || e.title?.toLowerCase().includes(q)).slice(0, 200) : null;
  const toggle = (path: string, open: boolean) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (open) next.add(path);
      else next.delete(path);
      return next;
    });
  // The folder picked, found in the tree; a folder that's gone falls back to the top level.
  const shown = useMemo(() => {
    let at: Folder | undefined = tree;
    for (const name of folder ? folder.split("/") : []) at = at?.folders.find((f) => f.name === name);
    return at ?? tree;
  }, [tree, folder]);
  const noteRow = (e: Entry, full?: boolean) => {
    const issues = issuesOn.get(e.path) ?? 0;
    const untyped = e.class !== "typed";
    return (
      <ListRow
        key={e.path}
        render={<li />}
        leading={<IconTile size="s" icon="document" />}
        title={full ? <span className="font-mono [overflow-wrap:anywhere]">{e.path}</span> : <NoteName path={e.path} />}
        meta={e.title ?? (folderOf(e.path) !== shown.path ? folderOf(e.path).slice(shown.path ? shown.path.length + 1 : 0) : undefined)}
        status={issues ? (
          <span className="flex items-center gap-1.5 whitespace-nowrap"><StatusOrb size="xs" tooltip={false} state="needs-you" />{counted(issues, "check")}</span>
        ) : untyped ? (
          <span className="flex items-center gap-1.5 whitespace-nowrap"><StatusOrb size="xs" tooltip={false} state="idle" />Not typed</span>
        ) : undefined}
        selected={frame.split && selected === e.path}
        onClick={() => onOpen(e.path)}
      />
    );
  };
  const items = (at: Folder, level: number): React.ReactNode[] =>
    at.folders.flatMap((f) => {
      const open = expanded.has(f.path);
      return [
        <NavItem
          key={f.path}
          label={f.name}
          icon={open ? "folder--open" : "folder"}
          level={level}
          current={f.path === shown.path}
          expanded={f.folders.length ? open : undefined}
          onExpandedChange={f.folders.length ? (o) => toggle(f.path, o) : undefined}
          onClick={() => {
            onFolder(f.path);
            if (f.folders.length) toggle(f.path, true);
          }}
        />,
        ...(open ? items(f, level + 1) : []),
      ];
    });
  // The folder's notes and its subfolders', as the canvas counts them; a long list stops at CAP.
  const notes = useMemo(() => {
    const all: Entry[] = [];
    const walk = (f: Folder) => { all.push(...f.files); f.folders.forEach(walk); };
    walk(shown);
    return all;
  }, [shown]);

  return (
    <div className="flex flex-col gap-6 pb-8">
      <AppFrameInset>
        <div className="flex flex-col gap-6">
          <SearchField label="Filter notes" value={filter} onValueChange={setFilter} />
          {!loading && !matches && tree.folders.length > 0 && (
            <NavSection title="Folders" tree>
              <NavItem label="Top level" icon="home" level={0} current={shown.path === ""} onClick={() => onFolder("")} />
              {items(tree, 0)}
            </NavSection>
          )}
        </div>
      </AppFrameInset>
      {loading ? (
        <AppFrameInset><Skeleton variant="row" /></AppFrameInset>
      ) : matches ? (
        matches.length === 0 ? (
          <AppFrameInset><EmptyState overline="Notes · 0" title="No note matches." body={`Nothing is named like “${filter.trim()}”.`} /></AppFrameInset>
        ) : (
          <section aria-labelledby="knowledge-matches" className="flex flex-col">
            <AppFrameInset><SectionHeader id="knowledge-matches" title="Matches" count={matches.length} /></AppFrameInset>
            <ul className="flex flex-col">{matches.map((e) => noteRow(e, true))}</ul>
          </section>
        )
      ) : (
        <section aria-labelledby="knowledge-folder" className="flex flex-col">
          <AppFrameInset><SectionHeader id="knowledge-folder" title={shown.name || "Top level"} count={notes.length || undefined} /></AppFrameInset>
          {notes.length ? (
            <ul className="flex flex-col">{notes.slice(0, CAP).map((e) => noteRow(e))}</ul>
          ) : (
            <AppFrameInset><p className="type-caption text-text-secondary">No notes in this folder.</p></AppFrameInset>
          )}
          {notes.length > CAP && (
            <AppFrameInset><p className="type-caption pt-2 text-text-secondary">{`The first ${CAP} show. Pick a folder or filter to find the rest.`}</p></AppFrameInset>
          )}
        </section>
      )}
    </div>
  );
}
