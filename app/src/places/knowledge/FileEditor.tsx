// One file in the editor, with its saving and its merge. It lived in the Library's view until
// 2026-11; Settings' rule editor uses it too, so it has a file of its own.
import { useCallback, useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Badge, Banner, Button, cn, Dialog, DialogBody, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyState, EmptyTitle, Icon, Skeleton, Spinner, ToggleGroup, ToggleGroupItem } from "@unicron/ui";
import { Editor, type EditorHandle } from "@/components/Editor";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { PaneBar } from "@/components/Page";
import type { Chunk } from "@/generated/Chunk";
import type { Saved } from "@/generated/Saved";
import { type Choice, linkName, mixedEndings, resolveMerge } from "@/lib/doc";
import { type Entry, type FileAnswer, type Opened, api, fileQuery } from "@/lib/engine";

/** How long typing pauses before the editor saves. */
const AUTOSAVE_MS = 1200;

export type SaveState = "saved" | "dirty" | "saving" | "busy" | "conflict" | "deleted" | "error";

/**
 * The save state as the page's fact (Y-13): mono caps, a neutral item in the status line on a
 * desktop, a meta line at the top of the note on a phone. `at` is when it last saved.
 */
export function saveFact(state: SaveState, at: Date | null): string {
  switch (state) {
    case "saved":
      return at ? `Saved · ${at.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}` : "Saved";
    case "dirty":
      return "Unsaved";
    case "saving":
      return "Saving";
    case "busy":
      return "Waiting · another app is writing";
    case "error":
      return "Not saved";
    case "conflict":
      return "Changed on disk";
    case "deleted":
      return "Deleted on disk";
  }
}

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
export function FileEditor({ path, entries, editor, onAnswer, onSettled, onOpenLink, detailsToggle, bare, readOnly: locked, onSaveState }: {
  detailsToggle?: React.ReactNode;
  /**
   * The note as Knowledge draws it (Y-12, Y-13): no bar of its own (the head is the page's, the
   * save state the page's fact through `onSaveState`), what needs the person as Banners above the
   * text, and the text in the note's own look.
   */
  bare?: boolean;
  /** Opened for reading: the text takes no cursor until editing is turned on (a phone, Y-12). */
  readOnly?: boolean;
  /** The save state and the time of the last save, each time either changes. */
  onSaveState?: (state: SaveState, savedAt: Date | null) => void;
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
  const [savedAt, setSavedAt] = useState<Date | null>(null);
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    onSaveState?.(state, savedAt);
  }, [state, savedAt, onSaveState]);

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
        if (r.outcome === "written") setSavedAt(new Date());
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

  if (bare && answer.isPending) return <Skeleton variant="row" />;
  if (bare && answer.error) {
    return <EmptyState tone="critical" overline="Knowledge · not opened" title="Couldn't open the file." body={String(answer.error)} actionLabel="Try again" onAction={() => void answer.refetch()} />;
  }
  if (answer.isPending) {
    return <p className="flex items-center gap-2 p-6 text-sm text-muted-foreground"><Spinner /> Opening {path}…</p>;
  }
  if (answer.error) {
    return <p className="p-6 text-sm text-danger-text">Couldn't open {path}: {String(answer.error)}</p>;
  }
  const readonly = answer.data?.readonly;
  const issues = answer.data?.issues ?? [];

  if (bare) {
    const copyText = () =>
      void navigator.clipboard?.writeText(editor.current?.text() ?? latest.current ?? "").then(() => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2000);
      });
    return (
      <div className="flex flex-col gap-6">
        {/* What needs the person, once, above the text (Y-13, "Saving"). */}
        {state === "error" && (
          <Banner tone="critical" title="Couldn't save." body={error} action={<Button variant="ghost" size="sm" onClick={() => void saveRef.current()}>Try again</Button>} />
        )}
        {state === "deleted" && (
          <Banner
            tone="critical"
            title="This file was deleted somewhere else."
            body="Your text is kept here until you leave."
            action={<Button variant="ghost" size="sm" onClick={copyText}>{copied ? "Copied" : "Copy text"}</Button>}
          />
        )}
        {(state === "conflict" || (onDisk && state !== "deleted")) && (
          <Banner
            tone="warning"
            size="compact"
            body="This file changed on disk while you were editing. Your next save merges the two; nothing is overwritten."
            action={state === "conflict" && merge ? <Button variant="ghost" size="sm" onClick={() => setMergeOpen(true)}>Review merge</Button> : undefined}
          />
        )}
        {initial && mixedEndings(initial.text) && (
          <Banner
            tone="info"
            size="compact"
            body={`This file mixes line endings. They're kept exactly as they are; new lines use ${initial.ending === "\r\n" ? "CRLF" : initial.ending === "\r" ? "CR" : "LF"}.`}
          />
        )}
        {readonly ? (
          <EmptyState overline="Read-only" title="This file can't be edited here." body={readonly} />
        ) : initial ? (
          <Editor
            ref={editor}
            path={path}
            text={initial.text}
            ending={initial.ending}
            readOnly={!!locked}
            flush
            onChange={onChange}
            onSave={() => void saveRef.current()}
            onOpenLink={onOpenLink}
            linkNames={linkNames}
          />
        ) : null}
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
      </div>
    );
  }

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
          <span role="status" aria-live="polite" className={cn("flex items-center gap-1.5 whitespace-nowrap", state === "error" || state === "deleted" ? "text-danger-text" : state === "conflict" || state === "busy" ? "text-message-warning-ink" : "text-muted-foreground")}>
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
        {conflicts.length > 0 && <DialogBody>
          <ol className="flex flex-col gap-4">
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
        </DialogBody>}
        <DialogFooter>
          <Button variant="ghost" onClick={onTakeTheirs}>Discard mine, use the disk's</Button>
          <Button onClick={() => onSave(resolveMerge(chunks, choices))}>Save the merge</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
