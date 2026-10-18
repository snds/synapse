import { useState } from "react";
import { Button, Icon, Separator, Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from "@unicron/ui";

/**
 * What you select opens here (Sean's review, F1): a sheet on the right that comes and goes with
 * the selection, instead of a standing inspector column. It's non-modal with no backdrop, so the
 * list stays usable: picking another row changes what the sheet shows. Escape or × closes it, and
 * closing clears the selection from the address (onClose).
 */
export function DetailSheet({ open, onClose, kind, title, description, badge, wide, actions, children }: {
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
  children: React.ReactNode;
}) {
  return (
    <Sheet open={open} onOpenChange={(next) => !next && onClose()} modal={false} disablePointerDismissal>
      <SheetContent backdrop={false} size={wide ? "xl" : "lg"}>
        {/* One column with no gaps, so the dividers sit flush between the header, the body and the
            footer (the sheet's own gap would space them apart). */}
        <div className="flex min-h-0 flex-1 flex-col">
          <SheetHeader>
            <p className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">{kind}</p>
            {badge && <div className="py-1">{badge}</div>}
            {/* Three lines at most, so a long title never pushes the content out of view; the
                sheet's first section says it in full when it's longer (Sean's review, F3). */}
            <SheetTitle>
              <span className="line-clamp-3">{title}</span>
            </SheetTitle>
            {description && <SheetDescription>{description}</SheetDescription>}
          </SheetHeader>
          <Separator />
          <div className="selectable min-h-0 flex-1 overflow-y-auto">{children}</div>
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
      <summary className="flex min-h-10 cursor-pointer list-none items-center gap-2 px-4 text-[13px] font-medium outline-none select-none hover:bg-muted/50 focus-visible:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset [&::-webkit-details-marker]:hidden">
        <span className="flex text-muted-foreground transition-transform group-open:rotate-90 motion-reduce:transition-none">
          <Icon name="chevron_right" />
        </span>
        <span className="flex-1">{title}</span>
        {count !== undefined && <span className="text-xs font-normal text-muted-foreground tabular-nums">{count.toLocaleString()}</span>}
      </summary>
      <div className="flex flex-col gap-3 px-4 pt-1 pb-4">{children}</div>
    </details>
  );
}

/** A label and its value, the sheet's way of stating a fact. */
export function Fact({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <dt className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">{label}</dt>
      <dd className="min-w-0 text-sm break-words">{children}</dd>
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
