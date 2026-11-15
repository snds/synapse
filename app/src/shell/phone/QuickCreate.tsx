// The phone's create button and quick create (the briefs' Y-02; States / 03). A tap runs the
// section's own create where it has one (Skills: New skill, once that is real), else it opens
// quick create. A long press or a swipe up always opens quick create: a menu over the menu
// scrim, while the button turns into a primary close. It lists only what works.
import { useRef, useState } from "react";
import { DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuTrigger, FloatButton, Icon } from "@unicron/ui";
import { canCreateSkill, useNewSkill } from "@/places/skills/create";
import { goTo } from "./clock";
import { createRows, ownCreate, type Tab } from "./tabs";

/** How far up a finger travels on the button before it counts as a swipe up. */
const SWIPE_UP = 24;

export function QuickCreate({ tab }: { tab: Tab | null }) {
  const [open, setOpen] = useState(false);
  const newSkill = useNewSkill();
  const own = ownCreate(tab, canCreateSkill);
  const downAt = useRef<number | null>(null);
  // A swipe up ends in a click on the button too; that click is the swipe's, not a tap.
  const swiped = useRef(false);
  const rows = createRows(canCreateSkill);

  return (
    <DropdownMenu
      open={open}
      onOpenChange={(next) => {
        if (!next) return setOpen(false);
        if (swiped.current) return;
        // A tap: the section's own create where it has one, else quick create.
        if (own === "skill") newSkill();
        else setOpen(true);
      }}
    >
      <DropdownMenuTrigger
        render={
          <FloatButton
            label={open ? "Close quick create" : "Create"}
            icon={open ? "close" : "add"}
            kind="primary"
            size="l"
            longPressLabel="Quick create"
            onLongPress={() => setOpen(true)}
            onPointerDown={(e) => {
              downAt.current = e.clientY;
              swiped.current = false;
            }}
            onPointerUp={(e) => {
              if (downAt.current !== null && downAt.current - e.clientY >= SWIPE_UP) {
                swiped.current = true;
                setOpen(true);
                // The click that follows the lift has passed by the next frame.
                requestAnimationFrame(() => requestAnimationFrame(() => (swiped.current = false)));
              }
              downAt.current = null;
            }}
          />
        }
      />
      <DropdownMenuContent side="top" align="end" sideOffset={8} width="auto" scrim aria-label="Create">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Create // long press</DropdownMenuLabel>
          {rows.map((r) => (
            <DropdownMenuItem key={r.id} onClick={() => (r.id === "skill" ? newSkill() : goTo(r.href!))}>
              <Icon name={r.icon} />
              {r.label}
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
