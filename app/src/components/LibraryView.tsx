import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { toast } from "@unicron/ui";
import {
  Badge, Button, cn, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, IconButton, type IconName, Input, NativeSelect, NativeSelectOption, Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle, Spinner, Textarea, ToggleGroup, ToggleGroupItem,
} from "@unicron/ui";
import { CopyLink } from "@/components/DetailSheet";
import { Editor, type EditorHandle } from "@/components/Editor";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { ImpactReview } from "@/components/ImpactReview";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { SeverityBadge } from "@/components/Status";
import type { Chunk } from "@/generated/Chunk";
import type { Saved } from "@/generated/Saved";
import { anchorOffset } from "@/lib/links";
import { remember } from "@/lib/palette";
import {
  type Choice, type Folder, buildTree, factSlots, frontmatterBlock, linkName, mixedEndings, outline, resolveLink, resolveMerge,
} from "@/lib/doc";
import {
  type Entry, type Field, type FileAnswer, type Impact, type Opened,
  SOURCE, api, backlinksQuery, fileQuery, filesQuery, overviewQuery, proposalsQuery,
} from "@/lib/engine";

/** How long typing pauses before the editor saves. */
const AUTOSAVE_MS = 1200;

/** The Library (Stage 2 item 9): the workspace's files in its own layout, an editor, and each file's details. */
export function LibraryView() {
  const { file, item } = useSearch({ from: "/library" });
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
  const openPath = useCallback((path: string) => navigate({ search: { file: path } }), [navigate]);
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

  return (
    <Page place="library">
      <div className="flex min-h-0 flex-1">
        <FileTree entries={entries} loading={files.isPending} selected={file} onOpen={openPath} />
        <div className="flex min-w-0 flex-1 flex-col">
          {file ? (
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
                <IconButton
                  label={details ? "Hide the file's details" : "Show the file's details"}
                  icon={details ? "open-panel--filled--right" : "open-panel--right"}
                  aria-pressed={details}
                  onClick={() => setDetails(!details)}
                />
                </>
              }
            />
          ) : (
            <Empty>
              <EmptyHeader>
                <EmptyMedia variant="icon"><Icon name="document" /></EmptyMedia>
                <EmptyTitle>Pick a file to read or edit</EmptyTitle>
                <EmptyDescription>Saving goes through the writer: it never overwrites a change made elsewhere.</EmptyDescription>
              </EmptyHeader>
            </Empty>
          )}
        </div>
        {/* The file's details sit beside the editor, not over it: a sheet would cover the text being
            edited. So unlike the other places' sheets (F1), this panel is shown or hidden, and
            remembered on this device. */}
        {file && answer && details && (
          <aside aria-label="File details" className="flex w-[clamp(240px,22vw,300px)] shrink-0 flex-col overflow-y-auto border-l">
            <LibraryInspector key={file} path={file} answer={answer} editor={editor} version={version} entries={entries} onOpen={openPath} />
          </aside>
        )}
      </div>
    </Page>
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
    <nav aria-label="Files" className="flex w-64 shrink-0 flex-col border-r">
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

type SaveState = "saved" | "dirty" | "saving" | "busy" | "conflict" | "deleted" | "error";

const STATE_WORDS: Record<SaveState, string> = {
  saved: "Saved",
  dirty: "Unsaved changes",
  saving: "Saving…",
  busy: "Another app is writing this file; saving again in a few seconds",
  conflict: "Changed on disk while you edited: nothing was overwritten",
  deleted: "Deleted on disk: your text is still here, unsaved",
  error: "Couldn't save",
};

/**
 * One file in the editor. It saves itself when typing pauses (and on ⌘S), always against the hash
 * it opened, so a file changed elsewhere comes back as a merge instead of being overwritten.
 */
export function FileEditor({ path, entries, editor, onAnswer, onSettled, onOpenLink, detailsToggle }: {
  detailsToggle?: React.ReactNode;
  path: string;
  entries: Entry[];
  editor: React.RefObject<EditorHandle | null>;
  onAnswer: (a: FileAnswer | null) => void;
  onSettled: () => void;
  onOpenLink: (target: string) => void;
}) {
  const queries = useQueryClient();
  const answer = useQuery(fileQuery(path));
  const opened = answer.data?.file ?? null;
  // What the editor was created with; it changes only when the document is opened.
  const [initial, setInitial] = useState<Opened | null>(null);
  // The text and hash on disk as this editor last knew them: the base for compare and swap.
  const base = useRef<{ hash: string; text: string } | null>(null);
  const dirty = useRef(false);
  const saving = useRef(false);
  const quiet = useRef(false); // set while the editor takes the disk's text, which isn't an edit
  const latest = useRef<string | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const settle = useRef<number | undefined>(undefined);
  const [state, setState] = useState<SaveState>("saved");
  const [error, setError] = useState("");
  const [onDisk, setOnDisk] = useState(false);
  const [merge, setMerge] = useState<{ chunks: Chunk[]; current: Opened } | null>(null);
  const [mergeOpen, setMergeOpen] = useState(false);

  useEffect(() => {
    onAnswer(answer.data ?? null);
  }, [answer.data, onAnswer]);

  /** Takes the disk's text without counting it as an edit. */
  const takeDisk = useCallback((o: Opened) => {
    quiet.current = true;
    editor.current?.replace(o.text);
    quiet.current = false;
    base.current = { hash: o.hash, text: o.text };
    dirty.current = false;
    latest.current = o.text;
    setOnDisk(false);
    setState("saved");
  }, [editor]);

  // A new answer from the service: the first open, this editor's own save coming back, or a
  // change made elsewhere. Unsaved edits are never replaced; the next save merges instead.
  useEffect(() => {
    if (!opened) return;
    if (!initial) {
      setInitial(opened);
      base.current = { hash: opened.hash, text: opened.text };
      latest.current = opened.text;
      return;
    }
    if (opened.hash === base.current?.hash) return;
    if (!dirty.current) takeDisk(opened);
    else setOnDisk(true);
  }, [opened, initial, takeDisk]);

  const save = useCallback(async (): Promise<void> => {
    window.clearTimeout(timer.current);
    const b = base.current;
    const ed = editor.current;
    if (!b || !ed || saving.current) return;
    const text = ed.text();
    if (text === b.text) {
      // Rule 5: nothing to write. If the disk moved meanwhile, show its text.
      dirty.current = false;
      setState("saved");
      if (onDisk) {
        const fresh = await queries.fetchQuery({ ...fileQuery(path), staleTime: 0 });
        if (fresh.file) takeDisk(fresh.file);
      }
      return;
    }
    saving.current = true;
    setState("saving");
    try {
      const r = await api<Saved>("save", { path, base: b.hash, base_text: b.text, text });
      if (r.outcome === "written" || r.outcome === "unchanged") {
        base.current = { hash: r.hash, text };
        queries.setQueryData(fileQuery(path).queryKey, (old) =>
          old?.file ? { ...old, file: { ...old.file, text, hash: r.hash } } : old,
        );
        dirty.current = ed.text() !== text; // typed while it saved
        setOnDisk(false);
        setState(dirty.current ? "dirty" : "saved");
        if (dirty.current) timer.current = window.setTimeout(() => void saveRef.current(), AUTOSAVE_MS);
      } else if (r.outcome === "moved") {
        if (!r.current) setState("deleted");
        else {
          setMerge({ chunks: r.merge?.chunks ?? [{ kind: "conflict", base: b.text, mine: text, theirs: r.current.text }], current: r.current });
          setMergeOpen(true);
          setState("conflict");
        }
      } else {
        setState("busy");
        timer.current = window.setTimeout(() => void saveRef.current(), 3000);
      }
    } catch (e) {
      setError(String(e));
      setState("error");
    } finally {
      saving.current = false;
    }
  }, [editor, onDisk, path, queries, takeDisk]);
  const saveRef = useRef(save);
  saveRef.current = save;

  const onChange = useCallback(() => {
    if (quiet.current) return;
    dirty.current = true;
    latest.current = editor.current?.text() ?? latest.current;
    setState((s) => (s === "conflict" || s === "deleted" ? s : "dirty"));
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => void saveRef.current(), AUTOSAVE_MS);
    window.clearTimeout(settle.current);
    settle.current = window.setTimeout(onSettled, 300);
  }, [editor, onSettled]);

  // Leaving the file with unsaved edits saves them, through the same compare and swap.
  useEffect(() => () => {
    window.clearTimeout(timer.current);
    window.clearTimeout(settle.current);
    const b = base.current;
    if (dirty.current && b && latest.current !== null && latest.current !== b.text) {
      void api<Saved>("save", { path, base: b.hash, base_text: b.text, text: latest.current }).then((r) => {
        if (r.outcome === "moved" || r.outcome === "busy") {
          // There's no editor left to merge in: say so, and keep the text where it can be found.
          void navigator.clipboard?.writeText(latest.current ?? "");
        }
      });
    }
  }, [path]);

  const resolve = (text: string) => {
    if (!merge) return;
    base.current = { hash: merge.current.hash, text: merge.current.text };
    setMerge(null);
    setMergeOpen(false);
    setOnDisk(false);
    editor.current?.replace(text);
    void saveRef.current();
  };

  const linkNames = useCallback(
    () => entries.filter((e) => e.path.endsWith(".md")).map((e) => ({ name: linkName(e.path), detail: e.path.split("/").slice(0, -1).join("/") })),
    [entries],
  );

  if (answer.isPending) {
    return <p className="flex items-center gap-2 p-6 text-sm text-muted-foreground"><Spinner /> Opening {path}…</p>;
  }
  if (answer.error) {
    return <p className="p-6 text-sm text-danger-text">Couldn't open {path}: {String(answer.error)}</p>;
  }
  const readonly = answer.data?.readonly;
  const issues = answer.data?.issues ?? [];

  return (
    <>
      <PaneBar className="px-4 text-xs">
        <span className="selectable min-w-0 flex-1 truncate font-mono text-muted-foreground" title={path}>{path}</span>
        {issues.length > 0 && (
          <Badge variant="outline">
            <Icon name="warning" data-icon="inline-start" /> {issues.length} {issues.length === 1 ? "issue" : "issues"}
          </Badge>
        )}
        {readonly ? (
          <Badge variant="outline"><Icon name="locked" data-icon="inline-start" /> Read-only</Badge>
        ) : (
          <span role="status" aria-live="polite" className={cn("flex items-center gap-1.5 whitespace-nowrap", state === "error" || state === "deleted" ? "text-danger-text" : state === "conflict" || state === "busy" ? "text-warning-text" : "text-muted-foreground")}>
            {state === "saving" && <Spinner />}
            {STATE_WORDS[state]}
            {state === "error" && `: ${error}`}
          </span>
        )}
        {state === "conflict" && merge && (
          <Button variant="outline" onClick={() => setMergeOpen(true)}>Review the merge</Button>
        )}
        {detailsToggle}
      </PaneBar>
      {onDisk && state !== "conflict" && (
        <p className="border-b bg-info-surface px-4 py-1.5 text-xs text-info-text">
          This file changed on disk while you were editing. Your next save merges the two; nothing is overwritten.
        </p>
      )}
      {initial && mixedEndings(initial.text) && (
        <p className="border-b px-4 py-1.5 text-xs text-muted-foreground">
          This file mixes line endings. They're kept exactly as they are; new lines use {initial.ending === "\r\n" ? "CRLF" : initial.ending === "\r" ? "CR" : "LF"}.
        </p>
      )}
      <div className="min-h-0 flex-1">
        {readonly ? (
          <Empty>
            <EmptyHeader>
              <EmptyMedia variant="icon"><Icon name="locked" /></EmptyMedia>
              <EmptyTitle>This file can't be edited here</EmptyTitle>
              <EmptyDescription>{readonly}</EmptyDescription>
            </EmptyHeader>
          </Empty>
        ) : initial ? (
          <Editor
            ref={editor}
            path={path}
            text={initial.text}
            ending={initial.ending}
            readOnly={false}
            onChange={onChange}
            onSave={() => void saveRef.current()}
            onOpenLink={onOpenLink}
            linkNames={linkNames}
          />
        ) : null}
      </div>
      {merge && (
        <MergeDialog
          open={mergeOpen}
          onOpenChange={setMergeOpen}
          chunks={merge.chunks}
          onSave={resolve}
          onTakeTheirs={() => {
            takeDisk(merge.current);
            setMerge(null);
            setMergeOpen(false);
          }}
        />
      )}
    </>
  );
}

/**
 * The three-way merge: what both sides changed. Changes that don't overlap are already combined;
 * each place both changed is shown side by side, to keep one, the other, or both.
 */
function MergeDialog({ open, onOpenChange, chunks, onSave, onTakeTheirs }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  chunks: Chunk[];
  onSave: (text: string) => void;
  onTakeTheirs: () => void;
}) {
  const conflicts = chunks.filter((c) => c.kind === "conflict");
  const [choices, setChoices] = useState<Choice[]>(() => conflicts.map(() => "mine"));
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent beforeContent={<TitleBarDragStrip />}>
        <DialogHeader>
          <DialogTitle>The file changed on disk while you edited it</DialogTitle>
          <DialogDescription>
            {conflicts.length === 0
              ? "Your changes and the other ones don't overlap, so they fit together. Nothing has been written yet."
              : `${conflicts.length === 1 ? "One place was" : `${conflicts.length} places were`} changed on both sides. Choose what to keep in each; everything else is combined. Nothing has been written yet.`}
          </DialogDescription>
        </DialogHeader>
        <ol className="flex max-h-[55vh] flex-col gap-4 overflow-y-auto">
          {conflicts.map((c, n) => c.kind === "conflict" && (
            <li key={n} className="flex flex-col gap-2">
              <ToggleGroup spacing={0}
                variant="outline"
                aria-label={`Place ${n + 1}: what to keep`}
                value={[choices[n]]}
                onValueChange={(v: string[]) => {
                  const pick = (v.find((x) => x !== choices[n]) ?? choices[n]) as Choice;
                  setChoices((prev) => prev.map((x, i) => (i === n ? pick : x)));
                }}
              >
                <ToggleGroupItem value="mine">Keep mine</ToggleGroupItem>
                <ToggleGroupItem value="theirs">Keep the disk's</ToggleGroupItem>
                <ToggleGroupItem value="both">Keep both</ToggleGroupItem>
              </ToggleGroup>
              <div className="flex flex-col gap-2">
                {(["mine", "theirs"] as const).map((side) => (
                  <div key={side} className={cn("overflow-hidden rounded-md border", choices[n] !== side && choices[n] !== "both" && "opacity-60")}>
                    <p className="border-b bg-accent px-2 py-1 type-meta font-medium text-muted-foreground">{side === "mine" ? "Yours" : "On disk"}</p>
                    <pre className="selectable max-h-40 overflow-auto p-2 font-mono text-xs whitespace-pre-wrap">{c[side] || "(removed)"}</pre>
                  </div>
                ))}
              </div>
            </li>
          ))}
        </ol>
        <DialogFooter>
          <Button variant="ghost" onClick={onTakeTheirs}>Discard mine, use the disk's</Button>
          <Button onClick={() => onSave(resolveMerge(chunks, choices))}>Save the merge</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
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
