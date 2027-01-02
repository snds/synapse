// The top of a place (the briefs' Y-01, Y-02, Y-04 and 5.3): Unicron's page head, then on a
// desktop the needs-you block when something waits. Every place draws its head with this, so the
// block is always in the same spot, and so the head can switch workspace where the sidebar's
// switcher isn't on show (cross-app decisions 7):
//
//   expanded, sidebar open   a plain head; the sidebar's switcher switches
//   the sidebar as its rail  the head is a button that opens the workspace popover
//   a phone, a tab's root    the whole head is a button that opens the switch sheet; a sideways
//                            swipe on it steps through the workspaces; once scrolled, the small
//                            centred title is the same button
//
// On a phone there is no block: what waits is the status strip's (one needs-you shape at a time).
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useRouterState } from "@tanstack/react-router";
import { AppFramePageHead, Popover, PopoverContent, PopoverHeader, PopoverTrigger, useAppFrame, type AppFramePageHeadProps } from "@unicron/ui";
import { SOURCE } from "@/lib/engine";
import { useShellParts } from "@/shell/actions";
import { SwitchSheet, type Switching } from "@/shell/phone/SwitchSheet";
import { phoneScreen, stepWorkspace, tabOverline } from "@/shell/phone/tabs";
import { useRailShown } from "@/shell/rail";
import { WaitingBlock } from "@/shell/WaitingBlock";
import { WorkspaceNavRows } from "@/shell/WorkspaceMenu";
import { useWorkspaceList, useWorkspaceSwitch } from "@/shell/workspaces";
import { useNavCounts } from "@/shared/hooks";
import type { Own } from "@/shared/needs-you";
import { harnessesQuery } from "@/shared/queries";

export type PlaceHeadProps = Pick<AppFramePageHeadProps, "title" | "overline" | "count" | "meta" | "metaPosition" | "status" | "actions" | "below" | "gap"> & {
  /**
   * Unicron's sizes: `md` (48/48, the default) heads a place; `sm` (32/36) heads a detail beside
   * a list. The briefs call these two "lg" and "md".
   */
  size?: "md" | "sm";
  /**
   * The needs-you block under the head, on a desktop. On by default. A place that puts the block
   * somewhere of its own (the Overview, under its metrics; a list + detail, at the top of the
   * detail) turns it off here and renders `WaitingBlock` there.
   */
  waiting?: boolean;
  /** What this place already lists of the things that wait, beyond what its address says. */
  own?: Own;
  /** A head that never switches workspace: the head of a detail, which is an item's, not the place's. */
  plain?: boolean;
};

export function PlaceHead(props: PlaceHeadProps) {
  const frame = useAppFrame();
  return frame.phone ? <PhoneHead {...props} /> : <DesktopHead {...props} />;
}

function DesktopHead({ title, overline, count, meta, metaPosition, status, actions, below, gap, size = "md", waiting = true, own, plain }: PlaceHeadProps) {
  const { collapsed } = useShellParts();
  const rail = useRailShown(collapsed) && !plain;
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
          // The approved redesign heads a desktop place with its title alone: an overline that only
          // restates the place and its count ("Checks · 006 failing" over "Checks 6") is dropped.
          // One that says more (an import's source, a harness's run) stays.
          overline={size === "md" && (count !== undefined || overline === title) ? undefined : overline}
          count={count}
          meta={meta}
          metaPosition={metaPosition}
          status={status}
          actions={actions}
          below={below}
          gap={gap}
          // The approved redesign heads a desktop place in the title role (20/28), as Unicron 2.0's
          // desktop frames draw it; the display sizes stay the phone's.
          size={size === "md" ? "sm" : size}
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

/**
 * The head on a phone. A tab's root switches workspace; every other screen's head is plain. The
 * overline is the place's own, or for a tab's root the one its frame draws; on sample data it
 * ends with `// Sample` (Y-04: the phone has no status line for the badge).
 */
function PhoneHead({ title, overline, count, meta, metaPosition, status, actions, below, gap, size = "md", plain }: PlaceHeadProps) {
  const path = useRouterState({ select: (s) => s.location.pathname });
  const screen = phoneScreen(path);
  const root = screen.kind === "root" && !plain ? screen.tab : null;
  const [show, setShow] = useState<Switching>(null);
  const { all, name } = useWorkspaceList();
  const sw = useWorkspaceSwitch();
  const nav = useNavCounts();
  const harnesses = useQuery(harnessesQuery);

  const own = overline ?? (root
    ? tabOverline(root, { workspace: name || undefined, skills: nav.counts.skills, files: nav.counts.knowledge, harnesses: nav.counts.harnesses, proposed: harnesses.data?.proposals.length })
    : undefined);
  const sample = SOURCE === "sample";
  const line = !sample ? own : own ? <>{own} · Sample</> : "Sample";

  const change = (next: Switching) => {
    setShow(next);
    // Focus goes back to the head that opened the sheet, wherever it is drawn now (the head, or the small title).
    if (!next) requestAnimationFrame(() => [...document.querySelectorAll<HTMLElement>("[data-slot=page-head-switcher], button[data-slot=app-frame-top-row-title]")].find((el) => el.offsetParent !== null)?.focus());
  };
  return (
    <>
      <AppFramePageHead
        title={title}
        overline={line}
        count={count}
        meta={meta}
        metaPosition={metaPosition}
        status={status}
        actions={actions}
        below={below}
        gap={gap}
        size={size}
        switcher={root ? {
          label: `workspace ${name}, switch`,
          "aria-haspopup": "dialog",
          "aria-expanded": show !== null,
          onClick: () => change("switch"),
          // A sideways swipe steps to the next workspace, where switching is served.
          onSwipe: sw.why ? undefined : (direction) => {
            const next = stepWorkspace(all, direction);
            if (next) void sw.open(next);
          },
        } : undefined}
      />
      {root && <SwitchSheet show={show} onShow={change} />}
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
