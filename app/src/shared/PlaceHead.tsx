// The top of a place (the briefs' Y-01, Y-04 and 5.3): Unicron's page head, then the needs-you
// block when something waits. Every place draws its head with this, so the block is always in the
// same spot, and so the head can open the workspace popover while the sidebar is its rail, where
// there is no switcher (cross-app decisions 7).
import { useState } from "react";
import { AppFramePageHead, Popover, PopoverContent, PopoverHeader, PopoverTrigger, type AppFramePageHeadProps } from "@unicron/ui";
import { useShellParts } from "@/shell/actions";
import { useRailShown } from "@/shell/rail";
import { WaitingBlock } from "@/shell/WaitingBlock";
import { WorkspaceNavRows } from "@/shell/WorkspaceMenu";
import type { Own } from "@/shared/needs-you";

export type PlaceHeadProps = Pick<AppFramePageHeadProps, "title" | "overline" | "count" | "meta" | "status" | "actions" | "below"> & {
  /**
   * Unicron's sizes: `md` (48/48, the default) heads a place; `sm` (32/36) heads a detail beside
   * a list. The briefs call these two "lg" and "md".
   */
  size?: "md" | "sm";
  /**
   * The needs-you block under the head. On by default. A place that puts the block somewhere of
   * its own (the Overview, under its metrics; a list + detail, at the top of the detail) turns it
   * off here and renders `WaitingBlock` there.
   */
  waiting?: boolean;
  /** What this place already lists of the things that wait, beyond what its address says. */
  own?: Own;
};

export function PlaceHead({ title, overline, count, meta, status, actions, below, size = "md", waiting = true, own }: PlaceHeadProps) {
  const { collapsed } = useShellParts();
  const rail = useRailShown(collapsed);
  const [switching, setSwitching] = useState(false);
  const change = (open: boolean) => {
    setSwitching(open);
    // Focus goes back to the head that opened it: the popover has no trigger of its own to return to.
    if (!open) requestAnimationFrame(() => [...document.querySelectorAll<HTMLElement>("[data-slot=page-head-switcher]")].find((el) => el.offsetParent !== null)?.focus());
  };
  return (
    <>
      <div className="relative">
        <AppFramePageHead
          title={title}
          overline={overline}
          count={count}
          meta={meta}
          status={status}
          actions={actions}
          below={below}
          size={size}
          switcher={rail ? { label: "switch or add a workspace", "aria-haspopup": "dialog", "aria-expanded": switching, onClick: () => change(true) } : undefined}
        />
        {rail && (
          <Popover open={switching} onOpenChange={change}>
            {/* Only where the popover stands, under the head: out of the layout, unseen and never focused. */}
            <PopoverTrigger nativeButton={false} render={<span aria-hidden tabIndex={-1} className="pointer-events-none absolute start-0 top-full size-0" />} />
            <PopoverContent side="bottom" align="start" aria-label="Workspaces">
              <PopoverHeader title="Switch or add a workspace" />
              <WorkspaceNavRows onDone={() => change(false)} />
            </PopoverContent>
          </Popover>
        )}
      </div>
      {waiting && <WaitingSlot own={own} />}
    </>
  );
}

/** The block with the space under it that the head has when there is none. */
function WaitingSlot({ own }: { own?: Own }) {
  return (
    <div className="empty:hidden pb-8">
      <WaitingBlock own={own} />
    </div>
  );
}
