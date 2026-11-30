// The desktop's navigation column (the briefs' Y-01; tray design G8, the approved redesign's
// sidebar): the lockup, the workspace switcher, "New skill" when creating one is real, Search,
// Overview and Graph, the Library group with Knowledge and Checks, Work, then Agent apps, and
// Settings pinned at the foot beside the collapse control. Collapsed by choice (⌘\), or at
// medium width, the frame draws the same items as its rail.
import { AppFrameSidebar, AppFrameSwitcher, AppLockup, NavItem, NavSection, formatNavCount, useAppFrame } from "@unicron/ui";
import brand from "@brand/brand.json";
import { useTitleBar } from "@/components/TitleBar";
import { keys } from "@/lib/keys";
import { canCreateSkill, useNewSkill } from "@/places/skills/create";
import { useNavCounts } from "@/shared/hooks";
import type { Counted, Marked, Waited } from "@/shared/nav-counts";
import { useShellParts } from "./actions";
import { useCurrentItem } from "./go";
import { useState } from "react";
import { ADDRESS, TOOLS_ITEM, hrefTo, shownIn, spaced, type Place, type PlaceItem } from "./nav";
import { WorkspaceMenuRows } from "./WorkspaceMenu";
import { useWorkspaceList, useWorkspaceSwitch } from "./workspaces";

/** Which count a place shows beside its name. Overview and History show none. */
const COUNT: Partial<Record<Place, Counted>> = {
  skills: "skills", library: "knowledge", harnesses: "harnesses", health: "checks", personas: "personas", projects: "projects",
};
/** What a rail mark's number means, said with the item's name ("Checks, 03 critical or high"). */
const MARK: Record<Marked, { place: Place; tone: "neutral" | "needs-you"; words: (n: number) => string }> = {
  checks: { place: "health", tone: "neutral", words: (n) => `${formatNavCount(n)} critical or high` },
  harnesses: { place: "harnesses", tone: "needs-you", words: (n) => `${formatNavCount(n)} waiting on you` },
  projects: { place: "projects", tone: "needs-you", words: (n) => `${formatNavCount(n)} ${n === 1 ? "run" : "runs"} to decide` },
};

/**
 * What a needs-you count means, said with the item's name ("Checks, 002 fixes to review"). Things
 * that can wait show here, in the needs-you tone, on every place (Synapse 4); their block shows on
 * the Overview only. In the open sidebar the count takes the place of the item's total while
 * something waits; in the rail it takes the place of the plain mark.
 */
const WAITED: Record<Waited, { place: Place; words: (n: number) => string }> = {
  checks: { place: "health", words: (n) => `${formatNavCount(n)} ${n === 1 ? "fix" : "fixes"} to review` },
  harnesses: { place: "harnesses", words: (n) => `${formatNavCount(n)} waiting on you` },
  projects: { place: "projects", words: (n) => `${formatNavCount(n)} ${n === 1 ? "run" : "runs"} to decide` },
  settings: { place: "settings", words: (n) => `${formatNavCount(n)} setup ${n === 1 ? "change" : "changes"} to review` },
};
const waitedAt = (place: Place) => (Object.keys(WAITED) as Waited[]).find((k) => WAITED[k].place === place);

/** Where the macOS window buttons end, and how far down the rail's mark sits under them (Y-01, "macOS"). */
const WINDOW_BUTTONS = { end: 88, below: 28 };

export function Sidebar() {
  const current = useCurrentItem();
  const nav = useNavCounts();
  const parts = useShellParts();
  const frame = useAppFrame();
  const ownTitleBar = useTitleBar();
  const workspaces = useWorkspaceList();
  const sw = useWorkspaceSwitch();
  const newSkill = useNewSkill();

  // The page's gutter is 48 from the wide width and 24 below it: the lockup starts after the window buttons either way.
  const gutter = frame.width === "wide" || frame.width === "ultrawide" ? 48 : 24;

  /** One place's item: its count in the open sidebar, its mark in the rail. */
  const item = (p: PlaceItem, rail: boolean, tree: { level?: number; expanded?: boolean; onExpandedChange?: (open: boolean) => void } = {}) => {
    const counted = COUNT[p.id];
    const marked = (Object.keys(MARK) as Marked[]).find((k) => MARK[k].place === p.id);
    const count = counted ? nav.counts[counted] : undefined;
    const markN = marked ? nav.marks[marked] : undefined;
    const waited = waitedAt(p.id);
    const waitN = waited ? nav.waiting[waited] : undefined;
    const waiting = waited && waitN ? { count: waitN, tone: "needs-you" as const, label: WAITED[waited].words(waitN) } : undefined;
    return (
      <NavItem
        key={p.id}
        label={!rail && (count !== undefined || waiting) ? spaced(p.navLabel ?? p.label) : (p.navLabel ?? p.label)}
        icon={p.icon}
        href={hrefTo(ADDRESS[p.id])}
        current={current === p.id}
        // Totals do not show in the rail: there a number means "look here".
        mark={waiting ?? (rail
          ? (marked && markN ? { count: markN, tone: MARK[marked].tone, label: MARK[marked].words(markN) } : undefined)
          // The name says the count as it is written (`03`), so what is read out is what is shown.
          : count === undefined ? undefined : { count, label: formatNavCount(count) })}
        level={tree.level}
        expanded={tree.expanded}
        onExpandedChange={tree.onExpandedChange}
      />
    );
  };
  const places = (group: string, rail: boolean) => shownIn(group).map((p) => item(p, rail));
  // The Library group: Sources is its row, and its destinations sit under it, open on a Library page
  // and folded elsewhere (the approved sidebar). The person can open or fold it; a Library page opens it again.
  const [libraryOpen, setLibraryOpen] = useState<boolean | null>(null);
  const [first, ...under] = shownIn("Library");
  const inLibrary = current === TOOLS_ITEM || shownIn("Library").some((p) => p.id === current);
  const open = libraryOpen ?? inLibrary;
  const tools = (rail: boolean) => (
    <NavItem key={TOOLS_ITEM} label="Tools" icon="tool-kit" level={rail ? undefined : 1} href={hrefTo(ADDRESS.health, { tab: "tools" })} current={current === TOOLS_ITEM} />
  );
  const library = (rail: boolean) =>
    rail
      ? [...shownIn("Library").map((p) => item(p, true)), tools(true)]
      : [
          item(first, false, { expanded: open, onExpandedChange: setLibraryOpen }),
          ...(open ? [...under.map((p) => item(p, false, { level: 1 })), tools(false)] : []),
        ];
  const search = <NavItem label="Search" icon="search" href={hrefTo("/search")} current={current === "search"} mark={{ keys: keys("/"), shortcut: "/" }} />;
  const agents = <NavItem label="Agents" icon="bot" href={hrefTo("/agents")} current={!!current?.startsWith("agents")} />;
  const connect = <NavItem label="Connect an app" icon="plug" href={hrefTo("/agents")} current={current === "agents"} />;
  /**
   * A group in its two forms. The frame draws these same children in the rail and, at medium
   * width, in the drawer's open sidebar too, so each form is in the tree and the one that
   * belongs shows: the rail's inside the rail, the open one everywhere else.
   */
  const group = (open: React.ReactNode, rail: React.ReactNode) => (
    <>
      <div className="[[data-state=rail]_&]:hidden">{open}</div>
      <div className="hidden [[data-state=rail]_&]:block">{rail}</div>
    </>
  );

  return (
    <AppFrameSidebar
      label="Places"
      lockup={<AppLockup name={brand.name} />}
      switcher={
        <>
          <AppFrameSwitcher
            overline={workspaces.overline}
            title={workspaces.name || " "}
            label="Switch or add a workspace"
            menu={<WorkspaceMenuRows />}
          />
          {/* A switch that failed says so beside the switcher, in the service's words; nothing was opened. */}
          {sw.failed && (
            <p role="alert" className="type-caption text-critical-text">
              Couldn't open {sw.failed.name}: {sw.failed.words}
            </p>
          )}
        </>
      }
      action={canCreateSkill ? { label: "New skill", icon: "add", onClick: newSkill } : undefined}
      footer={
        <NavItem
          // With a count beside it, the name holds the text as shown ("Settings 001"; label in name).
          label={nav.waiting.settings ? spaced("Settings") : "Settings"}
          icon="settings"
          // With a build ready, the way into Settings lands on About, where the update rows are (decisions 3).
          href={nav.update ? hrefTo("/settings", { section: "about" }) : hrefTo("/settings")}
          current={current === "settings"}
          mark={nav.waiting.settings
            ? { count: nav.waiting.settings, tone: "needs-you", label: WAITED.settings.words(nav.waiting.settings) }
            : nav.update ? { square: true, label: "a new build is ready" } : undefined}
        />
      }
      collapsed={parts.collapsed}
      onCollapsedChange={parts.setCollapsed}
      drawerOpen={parts.drawer}
      onDrawerOpenChange={parts.setDrawer}
      leadingInset={ownTitleBar ? { start: WINDOW_BUTTONS.end - gutter, top: WINDOW_BUTTONS.below } : undefined}
      // On macOS the app's own top row is the window's title bar: press anywhere here that isn't a control to move the window.
      data-tauri-drag-region={ownTitleBar ? "deep" : undefined}
    >
      {group(
        // The open sidebar draws the core places as one tight column (the approved sidebar): no heading,
        // which would repeat the workspace switcher's name, and a small gap before the Library group.
        <div className="flex flex-col gap-1">
          {search}
          {places("Start", false)}
          <div aria-hidden="true" className="h-2" />
          {library(false)}
          {places("Workspace", false)}
        </div>,
        <>
          {search}
          <NavSection title="Workspace">{places("Start", true)}{library(true)}{places("Workspace", true)}</NavSection>
        </>,
      )}
      {group(<NavSection title="Work">{places("Work", false)}</NavSection>, <NavSection title="Work">{places("Work", true)}</NavSection>)}
      {group(
        // Open: one item per agent app found here, then the way to connect one.
        <NavSection title="Agent apps">
          {nav.agents.map((a) => (
            <NavItem key={a.id} label={a.label} icon="bot" href={hrefTo("/agents", { app: a.id })} current={current === `agents:${a.id}`} />
          ))}
          {connect}
        </NavSection>,
        // The rail: one item for the whole group.
        <NavSection title="Agent apps">{agents}</NavSection>,
      )}
    </AppFrameSidebar>
  );
}
