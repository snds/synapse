// The sidebar's two forms (the briefs' Y-01): open, or collapsed to its rail. At the expanded
// width the person chooses, and the choice is a preference like any other (`layout.rail_collapsed`,
// as it has been since f-sidebar-collapse). At medium width the sidebar is always its rail, and
// expanding it lays it over the content as a drawer; that state lasts only while it is open.
import { useAppFrame } from "@unicron/ui";
import { usePref } from "@/components/settings/store";
import { ANY_SCOPE } from "@/lib/prefs";

/** The person's choice at the expanded width. */
export function useRailChoice() {
  const pref = usePref<boolean>("layout.rail_collapsed", false, ANY_SCOPE);
  return { collapsed: pref.value, setCollapsed: (next: boolean) => pref.set(next) };
}

/**
 * Whether the sidebar is drawn as its rail now: by choice, at medium width, or because a list and
 * its detail need the room (the frame asks). While it is, the page head opens the workspace
 * popover, since the rail has no switcher. For parts inside the frame.
 */
export function useRailShown(collapsed: boolean): boolean {
  const frame = useAppFrame();
  return collapsed || frame.layout === "medium" || frame.sidebarRail;
}
