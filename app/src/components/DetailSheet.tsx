import { useEffect, useRef, useState } from "react";
import { useRouterState } from "@tanstack/react-router";
import { useQuery } from "@tanstack/react-query";
import { Button, Icon, IconButton, Separator, Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetHeaderActions, SheetTitle } from "@unicron/ui";
import { toast } from "sonner";
import { webBaseQuery } from "@/lib/engine";
import { appLink, linkText, webLink } from "@/lib/links";
import { useInPlaceSource } from "@/components/InPlace";

/** What copying a link says when it fails, here and in the shell (i-vqa-clipboard). */
export const COPY_FAILED = "Couldn't copy the link. Your system blocked the clipboard.";

/** The sheets open now and their widths, so the page makes room for the widest (app-extension.css). */
const roomFor = new Map<symbol, string>();

export function useMakeRoom(open: boolean, width: string) {
  useEffect(() => {
    if (!open) return;
    const key = Symbol();
    roomFor.set(key, width);
    const apply = () => {
      const root = document.documentElement;
      const widths = [...roomFor.values()];
      root.toggleAttribute("data-detail-sheet", widths.length > 0);
      if (widths.length) root.style.setProperty("--detail-sheet-width", widths.includes("42rem") ? "42rem" : "32rem");
      else root.style.removeProperty("--detail-sheet-width");
    };
    apply();
    return () => {
      roomFor.delete(key);
      apply();
    };
  }, [open, width]);
}

/**
 * What you select opens here (Sean's review, F1): a sheet on the right that comes and goes with
 * the selection, instead of a standing inspector column. It's non-modal with no backdrop, so the
 * list stays usable: picking another row changes what the sheet shows. Escape or × closes it, and
 * closing clears the selection from the address (onClose).
 */
export function DetailSheet({ open, onClose, kind, title, description, badge, wide, actions, webPath, children }: {
  open: boolean;
  onClose: () => void;
  /** What kind of thing this is ("Issue", "Skill"), above the title. */
  kind: string;
  title: React.ReactNode;
  description?: React.ReactNode;
  badge?: React.ReactNode;
  /** For content that needs the width, such as a diff. */
  wide?: boolean;
  /** The sheet's actions, kept in view at its foot. */
  actions?: React.ReactNode;
  /** The file this item is about, for Copy link's web form (D107). None for an item that stays on the Mac. */
  webPath?: string;
  children: React.ReactNode;
}) {
  // Opening lands on what you came for, the sheet's content, not its first button (Sean's review of
  // the Harnesses screen, 2026-10-28: focus went to Copy link).
  const body = useRef<HTMLDivElement>(null);
  const source = useInPlaceSource();
  useMakeRoom(open, wide ? "42rem" : "32rem");
  return (
    <Sheet open={open} onOpenChange={(next) => !next && onClose()} modal={false} closeOnOutsideClick={false}>
      <SheetContent backdrop={false} size={wide ? "xl" : "lg"} initialFocus={body} data-detail-sheet="">
        {/* One column with no gaps, so the dividers sit flush between the header, the body and the
            footer (the sheet's own gap would space them apart). */}
        <div className="flex min-h-0 flex-1 flex-col">
          <SheetHeader>
            {/* The sheet's own actions sit in one row with its ×, the same size (icon-sm) at the same
                top, so the two line up (round 2, F16; Unicron's SheetHeaderActions, snds/unicron#51);
                the kind's row is centred on them. */}
            {open && (
              <SheetHeaderActions>
                <CopyLink primary size="icon-sm" path={webPath} label={`Copy a link to this ${kind.split(" ·")[0].toLowerCase()}`} />
              </SheetHeaderActions>
            )}
            <div className="-mt-1 flex min-h-7 items-center gap-1 pr-20">
              {/* A narrow window gets the sheet full width, so it needs a way back to the list. */}
              <span className="-ml-2 flex min-[1100px]:hidden">
                <IconButton label="Back to the list" icon="arrow_back" size="icon-sm" onClick={onClose} />
              </span>
              <p className="type-overline flex-1 text-muted-foreground">{kind}</p>
            </div>
            {badge && <div className="py-1">{badge}</div>}
            {/* Three lines at most, so a long title never pushes the content out of view; the
                sheet's first section says it in full when it's longer (Sean's review, F3). */}
            <SheetTitle>
              <span className="line-clamp-3">{title}</span>
            </SheetTitle>
            {description && <SheetDescription>{description}</SheetDescription>}
            {/* Opened in place from another page: the way to its own page, with this sheet open there. */}
            {source && (
              <button type="button" onClick={source.go} className="type-support flex items-center gap-1 self-start text-primary underline-offset-2 outline-none hover:underline focus-visible:underline">
                {source.label} <Icon name="arrow_forward" />
              </button>
            )}
          </SheetHeader>
          <Separator />
          <div ref={body} tabIndex={-1} aria-label={`${kind} details`} className="selectable min-h-0 flex-1 overflow-y-auto outline-none">
            {children}
          </div>
          {actions && (
            <>
              <Separator />
              <SheetFooter>{actions}</SheetFooter>
            </>
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}

/**
 * Progressive disclosure (F2): a titled part of a sheet that opens and closes. The first thing you
 * came for starts open; the rest wait one click away, with a count so you know what's inside.
 */
export function SheetSection({ title, count, defaultOpen = false, children }: {
  title: string;
  count?: number;
  defaultOpen?: boolean;
  children: React.ReactNode;
}) {
  return (
    <details open={defaultOpen} className="group border-b last:border-b-0">
      <summary className="type-group-title flex min-h-10 cursor-pointer list-none items-center gap-2 px-4 outline-none select-none hover:bg-muted/50 focus-visible:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset [&::-webkit-details-marker]:hidden">
        <span className="flex text-muted-foreground transition-transform group-open:rotate-90 motion-reduce:transition-none">
          <Icon name="chevron_right" />
        </span>
        <span className="flex-1">{title}</span>
        {count !== undefined && <span className="type-meta font-normal text-muted-foreground tabular-nums">{count.toLocaleString()}</span>}
      </summary>
      <div className="flex flex-col gap-3 px-4 pt-1 pb-4">{children}</div>
    </details>
  );
}

/**
 * A label and its value, the sheet's way of stating a fact. `item` makes it a place a link lands
 * on (D107); `action` sits at the label's end, such as its Copy link.
 */
export function Fact({ label, item, action, children }: { label: string; item?: string; action?: React.ReactNode; children: React.ReactNode }) {
  return (
    <div data-item={item} className="flex min-w-0 flex-col gap-1">
      <dt className="type-overline flex min-h-6 items-center gap-2 text-muted-foreground">
        <span className="flex-1">{label}</span>
        {action}
      </dt>
      <dd className="type-body min-w-0 break-words">{children}</dd>
    </div>
  );
}

/** A long list shown a page at a time, so a 500-file issue doesn't become a 500-row sheet. */
export function MoreList<T>({ items, render, step = 20, empty }: {
  items: T[];
  render: (item: T, index: number) => React.ReactNode;
  step?: number;
  empty?: React.ReactNode;
}) {
  const [shown, setShown] = useState(step);
  if (items.length === 0) return <>{empty ?? null}</>;
  const rest = items.length - shown;
  return (
    <>
      <ul className="flex flex-col gap-1">
        {items.slice(0, shown).map((it, n) => <li key={n} className="min-w-0">{render(it, n)}</li>)}
      </ul>
      {rest > 0 && (
        <div>
          <Button variant="ghost" onClick={() => setShown(shown + step * 5)}>
            Show {Math.min(rest, step * 5).toLocaleString()} more <span className="text-muted-foreground tabular-nums">of {rest.toLocaleString()}</span>
          </Button>
        </div>
      )}
    </>
  );
}

/**
 * Copy link (D107): the app link to what's on screen, with `extra` naming a part of it (a baton's
 * field), and the web form for the phone when the item is a file on GitHub (`path`, at `anchor`
 * or at the line `line` finds). Both go on the clipboard, labelled.
 */
export function CopyLink({ path, anchor, line, extra, primary, size, label = "Copy a link to this" }: {
  /** The one ⌘⇧C presses: the item on screen, not a part of it. */
  primary?: boolean;
  /** `icon-sm` only in a sheet's header, beside its × (Unicron's own size for it). */
  size?: "icon-sm";
  path?: string;
  anchor?: string;
  line?: () => Promise<number | undefined>;
  /** Parameters to set, or clear with undefined (a project's own link drops the field a link named). */
  extra?: Record<string, string | undefined>;
  label?: string;
}) {
  const location = useRouterState({ select: (s) => s.location });
  const base = useQuery({ ...webBaseQuery, enabled: !!path });
  const copy = async () => {
    try {
      const app = appLink(location.pathname, { ...(location.search as Record<string, unknown>), ...extra });
      const at = line ? { line: await line() } : anchor ? { anchor } : undefined;
      const web = path ? webLink(base.data, path, at) : undefined;
      await navigator.clipboard.writeText(linkText(app, web));
      toast.success(web ? "Link copied, for the app and the web" : "Link copied, for the app");
    } catch {
      // Plain words, not the raw error (i-vqa-clipboard).
      toast.error(COPY_FAILED);
    }
  };
  return <IconButton icon="link" size={size} label={label} shortcut={primary ? "⌘⇧C" : undefined} data-copy-link={primary ? "primary" : undefined} onClick={() => void copy()} />;
}
