// A note in Knowledge's detail column (drawn: Desktop / 06 `43:2334`, Mobile / 09 `42:1463`; the
// briefs' Y-12 and Y-13). The head as drawn (overline, the title large, READ-ONLY when it can't be
// written); under it a row of text buttons, each opening a flyout (Outline, Properties, Facts,
// Checks); the text in the note's own look; then its links. The save state is the page's fact:
// the status line's on a desktop, a meta line at the top on a phone.
//
// On a phone the note opens for reading. The bottom row holds "Outline and details" (one sheet
// with all four) and Edit, which turns the text on for typing and becomes Done.
//
// Focus (the head's maximize) hides the list: the text keeps the reading measure, and a side
// panel keeps the outline always in view, with the other three one press away (Y-12, "Focus").
import { useCallback, useEffect, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AdaptiveDialog, AdaptiveMenuItem, AdaptivePopover, Badge, Button, FloatButton, OverflowMenu, SectionHeader, toast, useAppFrame } from "@unicron/ui";
import { type EditorHandle } from "@/components/Editor";
import { frontmatterBlock, outline } from "@/lib/doc";
import { type Entry, type FileAnswer, proposalsQuery } from "@/lib/engine";
import { hrefTo } from "@/shell/nav";
import { usePlaceFact } from "@/shell/Shell";
import { DetailColumn, Gone, useAddressFocus, useCopyItemLink } from "@/shared/list-detail";
import { usePhoneActions } from "@/shared/phone-actions";
import { count3 } from "@/places/checks/model";
import { FileEditor, saveFact, type SaveState } from "./FileEditor";
import { RenameNote } from "./RenameNote";
import { Checks, factCount, Facts, NoteLinks, Outline, Properties } from "./NoteParts";

type Flyout = "outline" | "properties" | "facts" | "checks";
const FLYOUT_TITLE: Record<Flyout, string> = { outline: "Outline", properties: "Properties", facts: "Facts", checks: "Checks" };

export function NoteDetail({ path, entries, editor, onOpen, onOpenLink, onBack }: {
  path: string;
  entries: Entry[];
  editor: React.RefObject<EditorHandle | null>;
  onOpen: (path: string) => void;
  onOpenLink: (target: string) => void;
  onBack: () => void;
}) {
  const frame = useAppFrame();
  const [focus] = useAddressFocus();
  const [answer, setAnswer] = useState<FileAnswer | null>(null);
  // The text as it stands, re-read when typing settles, so the outline, facts and links follow it.
  const [version, setVersion] = useState(0);
  const [text, setText] = useState("");
  useEffect(() => {
    setText(editor.current?.text() ?? answer?.file?.text ?? "");
  }, [version, answer?.file, editor]);
  const [save, setSave] = useState<{ state: SaveState; at: Date | null }>({ state: "saved", at: null });
  const onSaveState = useCallback((state: SaveState, at: Date | null) => setSave({ state, at }), []);
  const [editing, setEditing] = useState(false);
  const [open, setOpen] = useState<Flyout | null>(null);
  const [details, setDetails] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const proposals = useQuery(proposalsQuery);

  const writable = !!answer?.file && !answer.readonly;
  const fact = writable ? saveFact(save.state, save.at) : null;
  // The status line carries the fact on a desktop and at medium width; a phone has none.
  usePlaceFact(frame.phone ? null : fact);

  const name = path.split("/").pop() ?? path;
  const folder = path.split("/").slice(0, -1).join("/");
  const title = answer?.node?.title || name;
  const overline = ["Knowledge", folder || undefined, answer?.node?.type ?? undefined].filter(Boolean).join(" · ");

  const headings = useMemo(() => outline(text).length, [text]);
  const facts = useMemo(() => factCount(text), [text]);
  const waiting = (proposals.data ?? []).filter((p) => p.state === "proposed" && p.files.includes(path)).length;
  const checks = (answer?.issues.length ?? 0) + waiting;
  const properties = !!answer?.file && (frontmatterBlock(text) !== "" || !!answer.form);
  // A button with nothing behind it is left out (Y-12, part 2).
  const shown: { id: Flyout; count?: number }[] = [
    ...(headings ? [{ id: "outline" as const, count: headings }] : []),
    ...(properties ? [{ id: "properties" as const }] : []),
    ...(facts ? [{ id: "facts" as const, count: facts }] : []),
    ...(checks ? [{ id: "checks" as const, count: checks }] : []),
  ];

  const copyLink = useCopyItemLink({ to: "/library", search: { file: path }, webPath: path });
  const copyPath = () =>
    void navigator.clipboard?.writeText(path).then(
      () => toast(`Path copied`),
      () => toast.error("Couldn't copy the path. Your system blocked the clipboard."),
    );
  const graphHref = hrefTo("/graph", { node: path });

  const body = (id: Flyout) =>
    id === "outline" ? (
      <Outline text={text} editor={editor} onPick={() => setOpen(null)} />
    ) : id === "properties" && answer ? (
      <Properties answer={answer} editor={editor} text={text} />
    ) : id === "facts" ? (
      <Facts text={text} editor={editor} />
    ) : answer ? (
      <Checks path={path} answer={answer} />
    ) : null;

  // On a phone: the top bar's more button, then the bottom row (Y-12, "Phone").
  usePhoneActions(
    frame.phone
      ? {
          top: (
            <OverflowMenu label={`More actions for ${title}`} trigger={<FloatButton label={`More actions for ${title}`} icon="overflow-menu--horizontal" size="l" />}>
              <AdaptiveMenuItem icon="link" onSelect={copyLink}>Copy link</AdaptiveMenuItem>
              {writable && <AdaptiveMenuItem icon="edit" onSelect={() => setRenaming(true)}>Rename or move</AdaptiveMenuItem>}
              <AdaptiveMenuItem icon="copy" onSelect={copyPath}>Copy path</AdaptiveMenuItem>
              <AdaptiveMenuItem icon="chart--network" onSelect={() => void (window.location.hash = graphHref.replace(/^#/, ""))}>Show in graph</AdaptiveMenuItem>
            </OverflowMenu>
          ),
          start: shown.length ? <FloatButton label="Outline and details" icon="information" size="l" onClick={() => setDetails(true)} /> : undefined,
          end: writable ? (
            <FloatButton kind="primary" size="l" icon={editing ? "checkmark" : "edit"} label={editing ? "Done" : "Edit"} onClick={() => setEditing(!editing)} />
          ) : undefined,
        }
      : {},
  );

  const gone = answer && !answer.file && !answer.readonly;
  const side = focus && frame.layout === "expanded" && !frame.phone;

  return (
    <DetailColumn
      overline={overline}
      title={title}
      size="md"
      status={answer?.readonly ? <Badge>Read-only</Badge> : undefined}
      link={{ to: "/library", search: { file: path }, webPath: path }}
      ownPhoneActions
      menu={
        <>
          {writable && <AdaptiveMenuItem icon="edit" onSelect={() => setRenaming(true)}>Rename or move</AdaptiveMenuItem>}
          <AdaptiveMenuItem icon="copy" onSelect={copyPath}>Copy path</AdaptiveMenuItem>
          <AdaptiveMenuItem icon="chart--network" onSelect={() => void (window.location.hash = graphHref.replace(/^#/, ""))}>Show in graph</AdaptiveMenuItem>
        </>
      }
    >
      <div className="flex flex-col gap-6 pt-4">
        {frame.phone && fact && (
          <p role="status" aria-live="polite" className="type-overline text-text-label">{fact}</p>
        )}
        {/* The flyouts' buttons. In focus the side panel holds them instead; a phone has one sheet. */}
        {!frame.phone && !side && shown.length > 0 && (
          <div data-slot="note-flyouts" className="flex flex-wrap gap-2">
            {shown.map(({ id, count }) => (
              <FlyoutButton key={id} id={id} count={count} open={open === id} onOpenChange={(o) => setOpen(o ? id : null)}>
                {body(id)}
              </FlyoutButton>
            ))}
          </div>
        )}
        {gone ? (
          <Gone onBack={onBack} />
        ) : (
          <div className={side ? "flex gap-8" : "flex flex-col"}>
            <div className="flex min-w-0 flex-1 flex-col gap-8">
              <FileEditor
                key={path}
                bare
                readOnly={frame.phone && !editing}
                path={path}
                entries={entries}
                editor={editor}
                onAnswer={setAnswer}
                onSettled={() => setVersion((v) => v + 1)}
                onOpenLink={onOpenLink}
                onSaveState={onSaveState}
              />
              <NoteLinks path={path} text={text} entries={entries} onOpen={onOpen} />
            </div>
            {side && (
              <aside aria-label="Outline and details" className="flex w-78 shrink-0 flex-col gap-6">
                <section aria-labelledby="note-outline" className="flex flex-col">
                  <SectionHeader id="note-outline" title="Outline" count={headings || undefined} />
                  <Outline text={text} editor={editor} />
                </section>
                <div className="flex flex-col items-start gap-2">
                  {shown.filter((f) => f.id !== "outline").map(({ id, count }) => (
                    <FlyoutButton key={id} id={id} count={count} side="left" open={open === id} onOpenChange={(o) => setOpen(o ? id : null)}>
                      {body(id)}
                    </FlyoutButton>
                  ))}
                </div>
              </aside>
            )}
          </div>
        )}
      </div>
      {renaming && <RenameNote path={path} onOpenChange={setRenaming} onMoved={onOpen} />}
      {frame.phone && (
        <AdaptiveDialog open={details} onOpenChange={setDetails} title="Outline and details" overline={name} height="full">
          <div className="flex flex-col gap-8">
            {shown.map(({ id, count }) => (
              <section key={id} aria-labelledby={`note-sheet-${id}`} className="flex flex-col gap-3">
                <SectionHeader id={`note-sheet-${id}`} title={FLYOUT_TITLE[id]} count={count} />
                {id === "outline" ? <Outline text={text} editor={editor} onPick={() => setDetails(false)} /> : body(id)}
              </section>
            ))}
          </div>
        </AdaptiveDialog>
      )}
    </DetailColumn>
  );
}

/** One of the row's text buttons and the flyout it opens: a popover with its own header, closed by a press outside. */
function FlyoutButton({ id, count, open, onOpenChange, side = "bottom", children }: {
  id: Flyout;
  count?: number;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  side?: "bottom" | "left";
  children: React.ReactNode;
}) {
  return (
    <AdaptivePopover
      open={open}
      onOpenChange={onOpenChange}
      side={side}
      align="start"
      title={FLYOUT_TITLE[id]}
      overline={count !== undefined ? `${FLYOUT_TITLE[id]} · ${count3(count)}` : undefined}
      showCloseButton
      closeLabel={`Close ${FLYOUT_TITLE[id].toLowerCase()}`}
      trigger={
        <Button variant="ghost" size="sm">
          {FLYOUT_TITLE[id]}
          {count !== undefined && <span className="tabular-nums text-text-label">{count3(count)}</span>}
        </Button>
      }
    >
      <div className="max-h-96 w-80 overflow-y-auto">{children}</div>
    </AdaptivePopover>
  );
}
