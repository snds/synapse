// The change, file by file (the briefs' Y-09, row 3; contract 5.1b #43; cross-app decisions 11):
// one DiffBlock per file with its path, `+n −n` and its state Badge. Added lines on the neutral
// wash, removed lines on critical-soft, the `+` and `−` always there (DiffBlock's own). The first
// file is open and the rest are folded; past five files a file list comes first, and a row opens
// its file's diff and brings it into view. A long file shows 80 lines, then "Show n more lines".
//
// On a phone the change is the file list (as drawn on Mobile / 02): a row pushes its diff as a
// screen of its own, with the way back in the top bar.
import { useRef, useState } from "react";
import { AppFramePeek, Banner, Button, DiffBlock, ListRow, SectionHeader, Skeleton, TruncatedText, useAppFrame, type DiffFile } from "@unicron/ui";
import { FILE_LIST_PAST, FILE_STATE_WORD, MAX_LINES, diffStats, serviceWords, statsWords } from "./model";

/** The change as the review reads it: its files, while it is read, or why it couldn't be. */
export type ChangeRead = {
  files?: DiffFile[];
  pending?: boolean;
  error?: unknown;
  retry?: () => void;
};

const domId = (i: number) => `review-file-${i}`;

/** One row per file: its path, `+n −n`, and its state. A press opens its diff. */
function FileRows({ files, onOpen }: { files: DiffFile[]; onOpen: (i: number) => void }) {
  return (
    <section aria-labelledby="review-files" className="flex flex-col gap-3">
      <div id="review-files">
        <SectionHeader title="Files" count={files.length} />
      </div>
      <ul aria-label="Files in this change" className="flex flex-col">
        {files.map((f, i) => (
          <ListRow
            key={`${i}-${f.path}`}
            render={<li />}
            title={<TruncatedText cut="middle">{f.path || "The change"}</TruncatedText>}
            meta={statsWords(diffStats(f.lines))}
            status={FILE_STATE_WORD[f.state]}
            onClick={() => onOpen(i)}
          />
        ))}
      </ul>
    </section>
  );
}

export function FileDiffs({ change, title, inline }: {
  change: ChangeRead;
  title: string;
  /** On a phone, a change of one file stands in the page instead of behind its row. */
  inline?: boolean;
}) {
  const frame = useAppFrame();
  const files = change.files ?? [];
  const [open, setOpen] = useState<Set<number>>(() => new Set([0]));
  const [pushed, setPushed] = useState<number | null>(null);
  const box = useRef<HTMLDivElement>(null);

  if (change.pending)
    return (
      <div role="status" aria-busy aria-label="Reading the change" className="flex flex-col">
        <Skeleton variant="row" />
        <Skeleton variant="row" />
      </div>
    );
  if (change.error !== undefined && change.error !== null)
    return (
      <Banner
        tone="critical"
        title="Couldn't read the change"
        body={serviceWords(change.error) || undefined}
        action={change.retry ? <Button variant="ghost" size="sm" onClick={change.retry}>Try again</Button> : undefined}
      />
    );
  if (files.length === 0) return <p className="type-body text-text-secondary">This change has no lines to show.</p>;

  if (frame.phone && !(inline && files.length === 1)) {
    const f = pushed === null ? undefined : files[pushed];
    return (
      <>
        <FileRows files={files} onOpen={setPushed} />
        {f && (
          // The file's name as the title, its folder as the overline (as typed); the DiffBlock's header holds the rest.
          <AppFramePeek open onOpenChange={(o) => !o && setPushed(null)} title={f.path.split("/").pop() || title} overline={<span className="normal-case">{f.path.split("/").slice(0, -1).join("/") || "/"}</span>} closeLabel="Back to the change">
            <DiffBlock aria-label={`The change to ${f.path}`} path={f.path} previousPath={f.previousPath} state={f.state} lines={f.lines} maxLines={MAX_LINES} />
          </AppFramePeek>
        )}
      </>
    );
  }

  const toggle = (i: number, on: boolean) =>
    setOpen((was) => {
      const next = new Set(was);
      if (on) next.add(i);
      else next.delete(i);
      return next;
    });
  const show = (i: number) => {
    toggle(i, true);
    requestAnimationFrame(() => box.current?.querySelector(`#${domId(i)}`)?.scrollIntoView({ block: "start", behavior: "smooth" }));
  };
  return (
    <div ref={box} className="flex flex-col gap-8">
      {files.length > FILE_LIST_PAST && <FileRows files={files} onOpen={show} />}
      <div className="flex flex-col gap-4">
        {files.map((f, i) => (
          <DiffBlock
            key={`${i}-${f.path}`}
            id={domId(i)}
            aria-label={f.path ? `The change to ${f.path}` : "The change"}
            path={f.path || undefined}
            previousPath={f.previousPath}
            state={f.path ? f.state : undefined}
            lines={f.lines}
            foldable={files.length > 1}
            open={files.length > 1 ? open.has(i) : undefined}
            onOpenChange={(on) => toggle(i, on)}
            maxLines={MAX_LINES}
          />
        ))}
      </div>
    </div>
  );
}
