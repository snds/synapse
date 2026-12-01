// The desktop's navigation column (the briefs' Y-01; tray design G8, the approved redesign's
// sidebar): the lockup, the workspace switcher, "New skill" when creating one is real, Search,
// Overview and Graph, the Library group with Knowledge and Checks, Work, then Agent apps, and
// Settings pinned at the foot beside the collapse control. Collapsed by choice (⌘\), or at
// medium width, the frame draws the same items as its rail.
import { useQuery } from "@tanstack/react-query";
import { AppFrameSidebar, AppLockup, DropdownMenu, DropdownMenuTrigger, Icon, InitialTile, NavItem, NavSection, SidebarFoot, formatNavCount } from "@unicron/ui";
import brand from "@brand/brand.json";
import { useTitleBar } from "@/components/TitleBar";
import { keys } from "@/lib/keys";
import { profileQuery } from "@/lib/engine";
import { usePref } from "@/components/settings/store";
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

/** One or two letters for a name's tile ("Sean Sands" → "SS", "workspace" → "W"). */
const initialsOf = (name: string) => {
  const words = name.trim().split(/[\s._-]+/).filter(Boolean);
  return (words.length > 1 ? words[0][0] + words[1][0] : (words[0]?.[0] ?? "?")).toUpperCase();
};

/** A folder's last two parts, as the switcher's second line writes it (`snds/workspace`). */
const shortPath = (path: string) => path.split(/[\\/]/).filter(Boolean).slice(-2).join("/");

/**
 * The 2.0 sidebar's switcher (the approved redesign): the workspace's tile, its name over where it
 * lives, and the up-down mark that opens the workspace menu.
 */
function WorkspaceSwitcher() {
  const { name, path } = useWorkspaceList();
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <button
            type="button"
            className="flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-start outline-none hover:bg-fill-hover focus-visible:ring-2 focus-visible:ring-ring data-[popup-open]:bg-fill-hover"
          />
        }
      >
        <InitialTile size="s" initials={initialsOf(name || "W")} />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="type-label truncate text-text-primary">{name || " "}</span>
          {path && <span className="type-caption truncate font-mono text-text-secondary">{shortPath(path)}</span>}
        </span>
        <span className="sr-only">, switch or add a workspace</span>
        <span className="flex text-text-secondary">
          <Icon name="unfold--open" />
        </span>
      </DropdownMenuTrigger>
      <WorkspaceMenuRows />
    </DropdownMenu>
  );
}

export function Sidebar() {
  const current = useCurrentItem();
  const nav = useNavCounts();
  const parts = useShellParts();
  const ownTitleBar = useTitleBar();
  const sw = useWorkspaceSwitch();
  const newSkill = useNewSkill();
  const profile = useQuery(profileQuery);
  const named = usePref<string>("profile.name", profile.data?.name ?? "", ["everywhere"]);
  const person = named.value || profile.data?.name || "You";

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
      flush
      windowButtons={ownTitleBar}
      lockup={<AppLockup size="s" name={brand.name} />}
      switcher={
        <>
          <WorkspaceSwitcher />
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
        <SidebarFoot
          account={{
            name: person,
            initials: initialsOf(person),
            meta: profile.data?.device,
            href: hrefTo("/settings", { section: "profile" }),
          }}
          settings={{
            // With a build ready, the way into Settings lands on About, where the update rows are (decisions 3).
            onClick: () => void (window.location.hash = (nav.update ? hrefTo("/settings", { section: "about" }) : hrefTo("/settings")).slice(1)),
            current: current === "settings",
            shortcut: "⌘,",
            indicator: nav.waiting.settings
              ? { kind: "attention", said: WAITED.settings.words(nav.waiting.settings) }
              : nav.update ? { kind: "unread", said: "a new build is ready" } : undefined,
          }}
        />
      }
      collapsed={parts.collapsed}
      onCollapsedChange={parts.setCollapsed}
      drawerOpen={parts.drawer}
      onDrawerOpenChange={parts.setDrawer}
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
