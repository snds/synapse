import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameInset, ListRow, SectionHeader, Skeleton, toast, useAppFrame } from "@unicron/ui";
import { ListDetail, NothingChosen, useBlockInHead, ViewsRow } from "@/shared/list-detail";
import type { Graph as GraphData } from "@/generated/Graph";
import { ago } from "@/lib/resume";
import { PlaceHead } from "@/shared/PlaceHead";
import { forYou } from "@/lib/remedy";
import { Button, cn, Icon, IconButton, type IconName, Input, NativeSelect, NativeSelectOption, Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle, Spinner, Textarea } from "@unicron/ui";
import { CopyLink } from "@/components/DetailSheet";
import { type EditorHandle } from "@/components/Editor";
import { FileEditor } from "@/places/knowledge/FileEditor";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { ImpactReview } from "@/components/ImpactReview";
import { PaneBar, SampleTag } from "@/components/Page";
import { SeverityBadge } from "@/components/Status";
import { anchorOffset } from "@/lib/links";
import { remember } from "@/lib/palette";
import { type Folder, buildTree, factSlots, frontmatterBlock, outline, resolveLink } from "@/lib/doc";
import { type Entry, type Field, type FileAnswer, type Impact, SOURCE, api, backlinksQuery, filesQuery, overviewQuery, proposalsQuery } from "@/lib/engine";

/** The Library (Stage 2 item 9): the workspace's files in its own layout, an editor, and each file's details. */
export function LibraryView() {
  const { file, item, view } = useSearch({ from: "/library" });
  const navigate = useNavigate({ from: "/library" });
  const files = useQuery(filesQuery);
  const entries = useMemo(() => files.data ?? [], [files.data]);
  const editor = useRef<EditorHandle>(null);
  // Bumped when edits settle, so the outline and the form follow the text without re-reading it per key.
  const [version, setVersion] = useState(0);
  const [answer, setAnswer] = useState<FileAnswer | null>(null);
  const [details, setDetails] = useDetailsPanel();
  useEffect(() => {
    if (file) remember({ kind: "file", id: file, label: answer?.node?.title ?? file.split("/").pop() ?? file });
  }, [file, answer?.node?.title]);
  // A file opens in the view it was picked from.
  const openPath = useCallback((path: string) => navigate({ search: (prev) => ({ file: path, view: prev.view }) }), [navigate]);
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

  const frame = useAppFrame();
  const blockHere = useBlockInHead();
  // The same count as the sidebar's and the phone tab's: the files the index covers.
  const notes = useQuery(overviewQuery).data?.coverage.files;
  // The details stand beside the editor where there is room; elsewhere under it, so nothing is lost.
  const beside = frame.layout === "expanded" && !frame.phone;
  const list = (
    <>
      <PlaceHead
        overline={notes ? `Knowledge // ${notes.toLocaleString("en-US")} notes` : "Knowledge"}
        title="Knowledge"
        waiting={blockHere}
        below={<ViewsRow param="view" label="Knowledge's views" views={[{ id: "list", label: "List" }, { id: "folders", label: "Folders" }]} />}
      />
      {/* List (drawn): what needs a fix, then what changed lately. Folders: the workspace's own layout (Y-12). */}
      {view === "folders" ? (
        <FileTree entries={entries} loading={files.isPending} selected={file} onOpen={openPath} />
      ) : (
        <>
          <NeedsAFix selected={file} onOpen={openPath} />
          <Recent selected={file} onOpen={openPath} />
        </>
      )}
    </>
  );
  const detail = file ? (
    <div className={beside ? "flex min-h-0 flex-1" : "flex flex-col"}>
      <div className="flex min-w-0 flex-1 flex-col">
        <FileEditor
          key={file}
          path={file}
          entries={entries}
          editor={editor}
          onAnswer={setAnswer}
          onSettled={() => setVersion((v) => v + 1)}
          onOpenLink={openLink}
          detailsToggle={
            <>
            <CopyLink primary path={file} anchor={item} label="Copy a link to this file" />
            {beside && (
              <IconButton
                label={details ? "Hide the file's details" : "Show the file's details"}
                icon={details ? "open-panel--filled--right" : "open-panel--right"}
                aria-pressed={details}
                onClick={() => setDetails(!details)}
              />
            )}
            </>
          }
        />
      </div>
      {/* The file's details sit beside the editor, not over it: a sheet would cover the text being
          edited. So unlike the other places' sheets (F1), this panel is shown or hidden, and
          remembered on this device. Where there is no room beside it, they follow the text. */}
      {answer && (details || !beside) && (
        <aside aria-label="File details" className={beside ? "flex w-[clamp(240px,22vw,300px)] shrink-0 flex-col overflow-y-auto border-l" : "flex flex-col border-t"}>
          <LibraryInspector key={file} path={file} answer={answer} editor={editor} version={version} entries={entries} onOpen={openPath} />
        </aside>
      )}
    </div>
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
      onBack={() => void navigate({ search: (prev) => ({ ...prev, file: undefined, item: undefined }) })}
    />
  );
}

/**
 * "Needs a fix" (drawn: Mobile / 08, Desktop / 06): the notes a check that is yours fails on, first,
 * each with its check.
 */
function NeedsAFix({ selected, onOpen }: { selected?: string; onOpen: (path: string) => void }) {
  const frame = useAppFrame();
  const overview = useQuery(overviewQuery);
  const byFile = useMemo(() => {
    const by = new Map<string, string[]>();
    for (const i of overview.data ? forYou(overview.data.issues, overview.data) : []) {
      for (const n of i.nodes) if (/\.md$/i.test(n)) by.set(n, [...new Set([...(by.get(n) ?? []), i.check])]);
    }
    return [...by].sort((a, b) => a[0].localeCompare(b[0]));
  }, [overview.data]);
  if (byFile.length === 0) return null;
  return (
    <section aria-labelledby="knowledge-fix" className="flex flex-col pb-6">
      <AppFrameInset>
        <SectionHeader id="knowledge-fix" title="Needs a fix" count={byFile.length > 5 ? `${String(5).padStart(2, "0")} of ${String(byFile.length).padStart(2, "0")}` : byFile.length} />
      </AppFrameInset>
      <ul className="flex flex-col">
        {byFile.slice(0, 5).map(([path, checks]) => (
          <ListRow
            key={path}
            render={<li />}
            title={path}
            meta={checks.join(" // ")}
            metaStyle="label"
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
            title={n.path}
            meta={[`Edited ${ago(new Date(n.modified * 1000).toISOString())}`, n.node_type].filter(Boolean).join(" // ")}
            metaStyle="label"
            selected={frame.split && selected === n.path}
            onClick={() => onOpen(n.path)}
          />
        ))}
      </ul>
    </section>
  );
}

const DETAILS_KEY = "library-details";

/** Whether the file's details show beside the editor: open at first, then as you left it. */
function useDetailsPanel(): [boolean, (open: boolean) => void] {
  const [open, setOpen] = useState(() => {
    try {
      return localStorage.getItem(DETAILS_KEY) !== "hidden";
    } catch {
      return true;
    }
  });
  const set = (next: boolean) => {
    setOpen(next);
    try {
      localStorage.setItem(DETAILS_KEY, next ? "shown" : "hidden");
    } catch {
      // Not remembered this time; the panel still follows the button.
    }
  };
  return [open, set];
}

/** The folders that hold a path. */
function ancestors(path?: string): string[] {
  if (!path) return [];
  const parts = path.split("/").slice(0, -1);
  return parts.map((_, i) => parts.slice(0, i + 1).join("/"));
}

/** The files, as folders in the workspace's layout; a filter lists matches instead. */
function FileTree({ entries, loading, selected, onOpen }: {
  entries: Entry[];
  loading: boolean;
  selected?: string;
  onOpen: (path: string) => void;
}) {
  const [filter, setFilter] = useState("");
  const tree = useMemo(() => buildTree(entries), [entries]);
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set(ancestors(selected)));
  useEffect(() => {
    if (selected) setExpanded((prev) => new Set([...prev, ...ancestors(selected)]));
  }, [selected]);
  const overview = useQuery(overviewQuery);
  const flagged = useMemo(() => new Set((overview.data?.issues ?? []).flatMap((i) => i.nodes)), [overview.data]);
  const q = filter.trim().toLowerCase();
  const matches = q
    ? entries.filter((e) => e.path.toLowerCase().includes(q) || e.title?.toLowerCase().includes(q)).slice(0, 200)
    : null;
  const toggle = (path: string) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });

  return (
    <nav aria-label="Files" className="flex min-h-0 flex-col">
      <PaneBar className="px-2">
        <Input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter files" aria-label="Filter files" />
        {SOURCE === "sample" && <SampleTag />}
      </PaneBar>
      <div className="min-h-0 flex-1 overflow-y-auto py-1 text-sm">
        {loading ? (
          <p className="flex items-center gap-2 p-3 text-muted-foreground"><Spinner /> Reading the files…</p>
        ) : matches ? (
          matches.length === 0 ? (
            <p className="p-3 text-muted-foreground">No file matches.</p>
          ) : (
            <ul>
              {matches.map((e) => (
                <li key={e.path}>
                  <FileRow entry={e} depth={0} selected={selected === e.path} flagged={flagged.has(e.path)} onOpen={onOpen} full />
                </li>
              ))}
            </ul>
          )
        ) : (
          <FolderItems folder={tree} depth={0} expanded={expanded} toggle={toggle} selected={selected} flagged={flagged} onOpen={onOpen} />
        )}
      </div>
    </nav>
  );
}

function FolderItems({ folder, depth, expanded, toggle, selected, flagged, onOpen }: {
  folder: Folder;
  depth: number;
  expanded: Set<string>;
  toggle: (path: string) => void;
  selected?: string;
  flagged: Set<string>;
  onOpen: (path: string) => void;
}) {
  return (
    <ul>
      {folder.folders.map((f) => {
        const open = expanded.has(f.path);
        return (
          <li key={f.path}>
            <button
              type="button"
              aria-expanded={open}
              onClick={() => toggle(f.path)}
              className="flex w-full items-center gap-1 py-1 pr-2 text-left outline-none hover:bg-state-hover focus-visible:bg-accent"
              style={{ paddingLeft: 8 + depth * 12 }}
            >
              <span className="flex text-muted-foreground"><Icon name={open ? "chevron--down" : "chevron--right"} /></span>
              <span className="truncate">{f.name}</span>
            </button>
            {open && (
              <FolderItems folder={f} depth={depth + 1} expanded={expanded} toggle={toggle} selected={selected} flagged={flagged} onOpen={onOpen} />
            )}
          </li>
        );
      })}
      {folder.files.map((e) => (
        <li key={e.path}>
          <FileRow entry={e} depth={depth} selected={selected === e.path} flagged={flagged.has(e.path)} onOpen={onOpen} />
        </li>
      ))}
    </ul>
  );
}

function FileRow({ entry, depth, selected, flagged, onOpen, full }: {
  entry: Entry;
  depth: number;
  selected: boolean;
  flagged: boolean;
  onOpen: (path: string) => void;
  full?: boolean;
}) {
  const name = full ? entry.path : entry.path.split("/").pop();
  return (
    <button
      type="button"
      aria-current={selected ? "page" : undefined}
      onClick={() => onOpen(entry.path)}
      title={entry.title ?? entry.path}
      className={cn(
        "flex w-full items-center gap-1.5 py-1 pr-2 text-left outline-none focus-visible:bg-accent",
        selected ? "bg-primary-soft font-medium edge-l" : "hover:bg-state-hover",
      )}
      style={{ paddingLeft: 8 + depth * 12 + 16 }}
    >
      <span className={cn("truncate", entry.class === "excluded" && "text-muted-foreground")}>{name}</span>
      {flagged && (
        <span className="ml-auto size-1.5 shrink-0 rounded-full bg-warning-text">
          <span className="sr-only">Has issues</span>
        </span>
      )}
    </button>
  );
}

/** The file panel's flyouts, each opened from its control under the outline. */
type Flyout = "properties" | "links" | "checks";

/**
 * The file panel (Sean's feedback, 2026-10-28, f-library-panel): the outline always shows, and the
 * controls under it open the rest as flyouts. Each is a Unicron sheet with its own close button
 * that also closes on a click outside, so the panel stays narrow and the text gets the room.
 */
function LibraryInspector({ path, answer, editor, version, entries, onOpen }: {
  path: string;
  answer: FileAnswer;
  editor: React.RefObject<EditorHandle | null>;
  version: number;
  entries: Entry[];
  onOpen: (path: string) => void;
}) {
  const [open, setOpen] = useState<Flyout | null>(null);
  // The open document's text, re-read when edits settle (and once the editor exists).
  const [text, setText] = useState(answer.file?.text ?? "");
  useEffect(() => {
    setText(editor.current?.text() ?? answer.file?.text ?? "");
  }, [version, answer.file, editor]);
  const issues = answer.issues.length;
  const control = (id: Flyout, icon: IconName, label: string, count?: number) => (
    <Button variant="ghost" aria-expanded={open === id} aria-haspopup="dialog" onClick={() => setOpen(open === id ? null : id)}>
      <Icon name={icon} /> {label}
      {count ? <span className="tabular-nums text-muted-foreground">{count}</span> : null}
    </Button>
  );

  return (
    <>
      <PaneBar className="px-3">
        <p className="type-overline text-muted-foreground">Outline</p>
      </PaneBar>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <Outline text={text} editor={editor} />
      </div>
      <div className="flex flex-wrap gap-1 border-t p-2">
        {control("properties", "settings--adjust", "Properties")}
        {control("links", "link", "Links")}
        {control("checks", "checkmark--outline", "Checks", issues)}
      </div>
      <Sheet open={open !== null} onOpenChange={(next) => !next && setOpen(null)} modal={false}>
        <SheetContent backdrop={false} size="md" beforeContent={<TitleBarDragStrip />}>
          <div className="flex min-h-0 flex-1 flex-col">
            <SheetHeader>
              <SheetTitle>{open === "properties" ? "Properties" : open === "links" ? "Links" : "Checks"}</SheetTitle>
              <SheetDescription><span className="font-mono break-all">{path}</span></SheetDescription>
            </SheetHeader>
            <div className="selectable min-h-0 flex-1 overflow-y-auto">
              {open === "properties" && <Properties answer={answer} editor={editor} text={text} />}
              {open === "links" && <Links path={path} text={text} entries={entries} onOpen={(p) => { setOpen(null); onOpen(p); }} />}
              {open === "checks" && <Checks path={path} answer={answer} />}
            </div>
          </div>
        </SheetContent>
      </Sheet>
    </>
  );
}

function valueAt(values: Record<string, unknown> | null | undefined, key: string): unknown {
  const [parent, child] = key.includes(".") ? key.split(".", 2) : [key, undefined];
  const v = values?.[parent];
  return child === undefined ? v : (v as Record<string, unknown> | undefined)?.[child];
}

function shown(v: unknown): string {
  if (v === undefined || v === null) return "";
  if (Array.isArray(v)) return v.map(String).join(", ");
  if (typeof v === "object") return JSON.stringify(v);
  return String(v);
}

/**
 * Frontmatter as a form built from the node's schema. A change rewrites only that key's lines in
 * the editor's text (D79), and the editor saves it as usual; the text is always there to edit.
 */
function Properties({ answer, editor, text }: {
  answer: FileAnswer;
  editor: React.RefObject<EditorHandle | null>;
  text: string;
}) {
  const block = frontmatterBlock(text);
  const values = useQuery({
    queryKey: ["frontmatter-values", block],
    queryFn: () => api<{ values: Record<string, unknown> | null; error: string | null }>("frontmatter", { text: block }),
    enabled: block !== "",
    staleTime: Infinity,
  });
  const [failed, setFailed] = useState("");
  const ending = answer.file?.ending ?? "\n";
  const set = async (key: string, value: string | string[] | null) => {
    const ed = editor.current;
    if (!ed) return;
    try {
      const r = await api<{ text: string }>("frontmatter", { text: ed.text(), key, value, ending });
      ed.replace(r.text);
      setFailed("");
    } catch (e) {
      setFailed(`${key}: ${String(e)}`);
    }
  };
  const form = answer.form;
  const vals = values.data?.values ?? null;
  const known = new Set((form ?? []).map((f) => f.key.split(".")[0]));
  const others = Object.keys(vals ?? {}).filter((k) => !known.has(k));
  const id = answer.node?.id;

  if (!answer.file) return <p className="p-4 text-sm text-muted-foreground">This file can't be edited here.</p>;
  return (
    <div className="flex flex-col gap-4 p-4">
      <div className="flex flex-col gap-0.5">
        <p className="text-base font-semibold leading-snug">{answer.node?.title ?? answer.file.path.split("/").pop()}</p>
        <p className="text-xs text-muted-foreground">
          {answer.node?.type ? `A ${answer.node.type}` : "Untyped"}
          {id && <> · <span className="font-mono">{id}</span></>}
        </p>
      </div>
      {values.data?.error && <p className="text-xs text-danger-text">The frontmatter doesn't parse: {values.data.error}. Edit it as text.</p>}
      {failed && <p className="text-xs text-danger-text">{failed}</p>}
      {!block && <p className="text-sm text-muted-foreground">No frontmatter. {form ? "Setting a field adds it." : ""}</p>}
      {form ? (
        <div className="flex flex-col gap-3">
          {form.map((f) => (
            <FormField key={`${f.key}\u0000${shown(valueAt(vals, f.key))}`} field={f} value={valueAt(vals, f.key)} nodeId={id ?? null} onSet={set} />
          ))}
        </div>
      ) : (
        block && <p className="text-xs text-muted-foreground">This file's type has no schema, so its frontmatter is edited as text.</p>
      )}
      {others.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <p className="type-overline text-muted-foreground">{form ? "Other fields (edit as text)" : "Fields"}</p>
          <dl className="flex flex-col gap-1 text-xs">
            {others.map((k) => (
              <div key={k} className="flex gap-2">
                <dt className="shrink-0 font-mono text-muted-foreground">{k}</dt>
                <dd className="selectable min-w-0 truncate">{shown(vals?.[k])}</dd>
              </div>
            ))}
          </dl>
        </div>
      )}
      <div>
        <Button variant="ghost" onClick={() => editor.current?.focusAt(0)}>
          <Icon name="code" /> Edit the frontmatter as text
        </Button>
      </div>
      <FactsInText text={text} editor={editor} />
    </div>
  );
}

/** The fact slots in the text, each with where it's used and a way to change it everywhere. */
function FactsInText({ text, editor }: { text: string; editor: React.RefObject<EditorHandle | null> }) {
  const slots = useMemo(() => factSlots(text), [text]);
  const [open, setOpen] = useState<string | null>(null);
  if (slots.length === 0) return null;
  return (
    <div className="flex flex-col gap-1.5">
      <p className="type-overline text-muted-foreground">Facts in this file ({slots.length})</p>
      <ul className="flex flex-col gap-2">
        {slots.map((s, n) => (
          <li key={n} className="flex flex-col gap-1">
            <div className="flex items-center gap-1">
              <button type="button" className="min-w-0 truncate text-left font-mono text-xs text-primary-text underline-offset-2 hover:underline" onClick={() => editor.current?.focusAt(s.from)}>
                {s.fact}
              </button>
              <span className="min-w-0 truncate text-xs text-muted-foreground">= {s.value}</span>
              <div className="flex-1" />
              <Button variant="ghost" aria-expanded={open === `${n}`} onClick={() => setOpen(open === `${n}` ? null : `${n}`)}>
                Where it's used
              </Button>
            </div>
            {open === `${n}` && <WhereUsed fact={s.fact} />}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** One form field. It commits on Enter or when focus leaves; an empty optional field is removed. */
function FormField({ field, value, nodeId, onSet }: {
  field: Field;
  value: unknown;
  nodeId: string | null;
  onSet: (key: string, value: string | string[] | null) => Promise<void>;
}) {
  const current = shown(value);
  const [draft, setDraft] = useState(current);
  const [uses, setUses] = useState(false);
  const inputId = `field-${field.key}`;
  const commit = (next: string) => {
    if (next === current) return;
    const v = next.trim();
    if (field.kind === "list") void onSet(field.key, v ? v.split(",").map((s) => s.trim()).filter(Boolean) : null);
    else void onSet(field.key, v === "" && !field.required ? null : next);
  };
  const editable = !["flag", "number"].includes(field.kind) && !(typeof value === "object" && value !== null && !Array.isArray(value));
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-1">
        <label htmlFor={inputId} className="font-mono text-xs text-muted-foreground">
          {field.key}
          {field.required && <span aria-hidden> *</span>}
          {field.required && <span className="sr-only"> (required)</span>}
        </label>
        <div className="flex-1" />
        {nodeId && !field.key.includes(".") && current && (
          <Button variant="ghost" aria-expanded={uses} onClick={() => setUses(!uses)}>
            Where it's used
          </Button>
        )}
      </div>
      {!editable ? (
        <p className="selectable text-sm">{current || <span className="text-muted-foreground">Not set</span>} <span className="text-xs text-muted-foreground">(edit as text)</span></p>
      ) : field.kind === "choice" ? (
        <NativeSelect id={inputId} value={current} onChange={(e) => commit(e.target.value)}>
          <NativeSelectOption value="">Not set</NativeSelectOption>
          {field.options.map((o) => <NativeSelectOption key={o} value={o}>{o}</NativeSelectOption>)}
          {current && !field.options.includes(current) && <NativeSelectOption value={current}>{current} (not allowed)</NativeSelectOption>}
        </NativeSelect>
      ) : field.kind === "long" ? (
        <Textarea id={inputId} rows={3} value={draft} onChange={(e) => setDraft(e.target.value)} onBlur={() => commit(draft)} />
      ) : (
        <Input
          id={inputId}
          value={draft}
          placeholder={field.kind === "list" || field.kind === "commas" ? "Separate with commas" : field.kind === "date" ? "YYYY-MM-DD" : undefined}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => commit(draft)}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit(draft);
            if (e.key === "Escape") setDraft(current);
          }}
        />
      )}
      {field.description && <p className="line-clamp-2 text-xs text-muted-foreground">{field.description}</p>}
      {uses && nodeId && <WhereUsed fact={`${nodeId}.${field.key}`} />}
    </div>
  );
}

/** Where a fact is used: its home, the slots that copy it, the views that show it, and plain mentions. */
function WhereUsed({ fact }: { fact: string }) {
  const [changing, setChanging] = useState(false);
  const impact = useQuery({
    queryKey: ["impact", fact],
    queryFn: () => api<{ impact: Impact }>("impact", { fact }),
    staleTime: 30_000,
  });
  if (impact.isPending) return <p className="flex items-center gap-2 text-xs text-muted-foreground"><Spinner /> Looking…</p>;
  if (impact.error) return <p className="text-xs text-muted-foreground">Not a tracked fact: {String(impact.error)}</p>;
  const i = impact.data.impact;
  return (
    <div className="flex flex-col gap-1 rounded-md border p-2 text-xs">
      <p>Home: <span className="font-mono">{i.home.path}</span> ({i.home.home})</p>
      <p>{i.slots.length} {i.slots.length === 1 ? "slot copies" : "slots copy"} it{i.slots.some((s) => !s[3]) && <span className="text-warning-text">, some out of date</span>}</p>
      <p>{i.views.length} {i.views.length === 1 ? "view shows" : "views show"} it · {i.mentions.length} {i.mentions.length === 1 ? "file mentions" : "files mention"} it</p>
      <ul className="selectable flex flex-col font-mono type-meta text-muted-foreground">
        {[...i.slots.map((s) => `${s[0]}:${s[1]}`), ...i.views.map((v) => `${v[0]}:${v[1]} (${v[2]})`), ...i.mentions.map((m) => `${m[0]} (${m[1]}×)`)].slice(0, 12).map((l) => <li key={l} className="truncate">{l}</li>)}
      </ul>
      {i.history.length > 0 && <p className="text-muted-foreground">{i.history.length} history {i.history.length === 1 ? "file keeps" : "files keep"} the old value</p>}
      <div>
        <Button variant="outline" onClick={() => setChanging(true)}>Change it everywhere…</Button>
      </div>
      <ImpactReview fact={fact} open={changing} onOpenChange={setChanging} />
    </div>
  );
}

function Outline({ text, editor }: { text: string; editor: React.RefObject<EditorHandle | null> }) {
  const headings = useMemo(() => outline(text), [text]);
  if (headings.length === 0) return <p className="p-4 text-sm text-muted-foreground">No headings.</p>;
  return (
    <ul className="flex flex-col py-2 text-sm" aria-label="Outline">
      {headings.map((h, n) => (
        <li key={n}>
          <button
            type="button"
            className="w-full truncate py-1 pr-3 text-left outline-none hover:bg-state-hover focus-visible:bg-accent"
            style={{ paddingLeft: 12 + (h.level - 1) * 12 }}
            onClick={() => editor.current?.focusAt(h.from)}
          >
            {h.text || <span className="text-muted-foreground">(empty heading)</span>}
          </button>
        </li>
      ))}
    </ul>
  );
}

const WIKILINKS = /\[\[([^\]\n]+)\]\]/g;

function Links({ path, text, entries, onOpen }: { path: string; text: string; entries: Entry[]; onOpen: (path: string) => void }) {
  const back = useQuery(backlinksQuery(path));
  const out = useMemo(() => {
    const seen = new Map<string, string | undefined>();
    for (const m of text.matchAll(WIKILINKS)) {
      const target = m[1].split(/[#|]/)[0].trim();
      if (!seen.has(target)) seen.set(target, resolveLink(target, entries));
    }
    return [...seen];
  }, [text, entries]);
  const sources = useMemo(() => {
    const by = new Map<string, string[]>();
    for (const b of back.data ?? []) by.set(b.source, [...(by.get(b.source) ?? []), b.kind]);
    return [...by];
  }, [back.data]);
  return (
    <div className="flex flex-col gap-4 p-4">
      <section className="flex flex-col gap-1.5">
        <p className="type-overline text-muted-foreground">Linked from {back.data && `(${sources.length})`}</p>
        {back.isPending ? <Spinner /> : sources.length === 0 ? (
          <p className="text-sm text-muted-foreground">Nothing links here.</p>
        ) : (
          <ul className="flex flex-col gap-0.5 text-sm">
            {sources.map(([source, kinds]) => (
              <li key={source} className="flex items-center gap-2">
                <button type="button" className="min-w-0 truncate text-left text-primary-text underline-offset-2 hover:underline" onClick={() => onOpen(source)}>{source}</button>
                <span className="shrink-0 text-xs text-muted-foreground">{[...new Set(kinds)].join(", ")}</span>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section className="flex flex-col gap-1.5">
        <p className="type-overline text-muted-foreground">Links out ({out.length})</p>
        {out.length === 0 ? (
          <p className="text-sm text-muted-foreground">No wikilinks in this file.</p>
        ) : (
          <ul className="flex flex-col gap-0.5 text-sm">
            {out.map(([target, resolved]) => (
              <li key={target}>
                {resolved ? (
                  <button type="button" className="truncate text-left text-primary-text underline-offset-2 hover:underline" onClick={() => onOpen(resolved)}>{target}</button>
                ) : (
                  <span className="text-danger-text">{target} <span className="text-xs">(not found)</span></span>
                )}
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

/** What the checks found in this file, and fixes waiting for it. */
function Checks({ path, answer }: { path: string; answer: FileAnswer }) {
  const proposals = useQuery(proposalsQuery);
  const navigate = useNavigate();
  const waiting = (proposals.data ?? []).filter((p) => p.state === "proposed" && p.files.includes(path));
  return (
    <div className="flex flex-col gap-4 p-4">
      {answer.issues.length === 0 ? (
        <p className="flex items-center gap-2 text-sm text-muted-foreground"><Icon name="checkmark--outline" /> The checks found nothing in this file.</p>
      ) : (
        <ul className="flex flex-col gap-3">
          {answer.issues.map((i, n) => (
            <li key={n} className="flex flex-col gap-1">
              <SeverityBadge severity={i.severity} className="self-start" />
              <p className="text-sm font-medium leading-snug">{i.summary}</p>
              <p className="text-xs text-muted-foreground">{i.fix}</p>
            </li>
          ))}
        </ul>
      )}
      {waiting.map((p) => (
        <div key={p.id}>
          <Button variant="outline" onClick={() => void navigate({ to: "/health", search: { tab: "fixes", fix: p.id } })}>
            <Icon name="tools" /> A fix is waiting: {p.title}
          </Button>
        </div>
      ))}
    </div>
  );
}
