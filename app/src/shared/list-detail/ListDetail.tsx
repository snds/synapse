// List + detail (the briefs' 4.0 and Y-03, rule 1; contract 5.1b #10 and 5.1c C8), on Unicron's
// frame parts. The frame draws the widths and the order they give way in (widths.ts says it in
// numbers): list 432, a rule, detail 648; the detail narrows first, then the list, then the
// sidebar shows as its rail, then the detail is pushed over the list. At medium width and on a
// phone the list is the screen and the detail a pushed one, with the way back in the status line
// (medium) or the top bar (a phone).
import type { KeyboardEvent, ReactNode } from "react";
import { AppFrameDetail, AppFrameInset, AppFrameList, useAppFrame } from "@unicron/ui";
import { WaitingBlock } from "@/shell/WaitingBlock";
import { DetailColumnContext } from "./DetailColumn";

const ROW = "[data-slot=list-row-main]";

/** ↑ and ↓ move between the rows of the list; Enter opens, as on any button or link. */
function rowKeys(e: KeyboardEvent<HTMLElement>) {
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  const at = (e.target as HTMLElement).closest?.<HTMLElement>(ROW);
  if (!at) return;
  const rows = [...e.currentTarget.querySelectorAll<HTMLElement>(ROW)];
  const next = rows[rows.indexOf(at) + (e.key === "ArrowDown" ? 1 : -1)];
  if (!next) return;
  e.preventDefault();
  next.focus();
}

export function ListDetail({ label, section, thing, list, detail, open, onBack, onRefresh }: {
  /** The list's name ("Checks"). */
  label: string;
  /** The section, as the overline of "Nothing open." Default: the list's name. */
  section?: string;
  /** What the list holds, with its article ("a check"), for "Pick a check to see it here." */
  thing: string;
  list: ReactNode;
  detail: ReactNode;
  /** Something is open: below the expanded width the detail is then pushed over the list. */
  open: boolean;
  /** The way back from a pushed detail: clear the selection. */
  onBack: () => void;
  /** A pull on the list on a phone. Keep a plain "Check again" too (cross-app decisions 8). */
  onRefresh?: () => unknown;
}) {
  const frame = useAppFrame();
  return (
    <DetailColumnContext.Provider value={{ section: section ?? label, thing }}>
      <AppFrameList aria-label={label} onRefresh={onRefresh} onKeyDown={rowKeys}>
        {list}
      </AppFrameList>
      {/* Pushed, the detail is its own scroller; a detail of read-only rows has nothing else that
          takes focus, so the region takes it, and the keyboard can scroll it (WCAG 2.1.1). */}
      <AppFrameDetail open={open} onBack={onBack} backLabel={`Back to ${label}`} aria-label={`${label}: what is open`} tabIndex={frame.split ? undefined : 0}>
        {/* Beside the list, what waits on you stands once, at the top of the detail, whatever is open
            (Y-04). Where the detail is a pushed screen the list's own head carries it (`useBlockInHead`). */}
        {frame.split && !frame.phone && (
          <AppFrameInset>
            <div className="pb-8 empty:hidden">
              <WaitingBlock />
            </div>
          </AppFrameInset>
        )}
        {detail}
      </AppFrameDetail>
    </DetailColumnContext.Provider>
  );
}

/**
 * Whether a list's own head shows the needs-you block (`PlaceHead waiting`): only where the detail
 * is not beside it, since beside it the block stands at the top of the detail.
 */
export function useBlockInHead(): boolean {
  return !useAppFrame().split;
}
