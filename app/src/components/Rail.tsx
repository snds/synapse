import { useCallback } from "react";
import { forYou } from "@/lib/remedy";
import {
  Avatar, AvatarFallback, DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel,
  DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuShortcut, DropdownMenuTrigger, Icon, IconButton, type IconName,
  Tooltip, TooltipContent, TooltipTrigger, cn,
} from "@unicron/ui";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useRouterState } from "@tanstack/react-router";
import { overviewQuery, profileQuery, severityCounts } from "@/lib/engine";
import { PersonaDot } from "@/components/settings/Controls";
import { usePersonas, usePref, useWorkspaces, useWrite } from "@/components/settings/store";
import { initials } from "@/shared/initials";
import { workspaceName, type WorkspaceInfo } from "@/lib/connections";
import { keys } from "@/lib/keys";
import { updateBadge, updateStatusQuery } from "@/lib/updates";
import { ApprovalsRailEntry } from "@/components/Approvals";

/**
 * The rail's places: the workspace itself (Sean's review, F4 and F5). What connects the workspace
 * to apps, accounts, agents and plugins lives in Settings, reached from the profile menu (⌘,); the
 * workspace switcher at the top holds making and importing workspaces (D150).
 */
export type Place =
  | "home" | "library" | "graph" | "skills" | "health" | "harnesses" | "projects" | "history" | "personas" | "agents"
  | "settings" | "search" | "welcome" | "create" | "import" | "merge";

export const PLACES: { group: string; items: { id: Place; label: string; icon: IconName }[] }[] = [
  { group: "Workspace", items: [
    { id: "home", label: "Home", icon: "dashboard" },
    { id: "library", label: "Library", icon: "book" },
    { id: "graph", label: "Graph", icon: "chart--network" },
    { id: "skills", label: "Domains & skills", icon: "skill-level" },
    { id: "health", label: "Health", icon: "checkmark--outline" },
    { id: "harnesses", label: "Harnesses", icon: "flow" },
    { id: "projects", label: "Projects", icon: "roadmap" },
    { id: "history", label: "History", icon: "recently-viewed" },
    // Sections of Settings until 2026-11; places now, so each stays one press away.
    { id: "personas", label: "Personas", icon: "user--avatar" },
    { id: "agents", label: "Agents", icon: "bot" },
  ] },
];

const LABELS: Partial<Record<Place, string>> = { settings: "Settings", search: "Search", welcome: "Welcome", create: "Create a workspace", import: "Import as a new workspace", merge: "Import into this workspace" };
const ALL: Place[] = [...PLACES.flatMap((g) => g.items.map((i) => i.id)), "settings", "search", "welcome", "create", "import", "merge"];
export const isPlace = (s: string): s is Place => (ALL as string[]).includes(s);
export const placeLabel = (p: Place) => PLACES.flatMap((g) => g.items).find((i) => i.id === p)?.label ?? LABELS[p] ?? p;

/** The place the address shows: "/" is Home, "/health" is Health, "/<place>" the rest. */
export function usePlace(): Place {
  return placeOf(useRouterState({ select: (s) => s.location.pathname }));
}

/** The place an address belongs to. */
export function placeOf(path: string): Place {
  const name = path.replace(/^\//, "") || "home";
  // A skill's page (/skill) belongs to Domains & skills.
  if (name === "skill") return "skills";
  return isPlace(name) ? name : "home";
}

/** Goes to a place, for code that isn't a link (the command palette). */
export function useGoTo() {
  const navigate = useNavigate();
  return useCallback(
    (p: Place) =>
      p === "home" ? navigate({ to: "/" })
      : p === "health" ? navigate({ to: "/health" })
      : p === "projects" ? navigate({ to: "/projects" })
      : p === "library" ? navigate({ to: "/library" })
      : p === "graph" ? navigate({ to: "/graph" })
      : p === "skills" ? navigate({ to: "/skills" })
      : p === "settings" ? navigate({ to: "/settings" })
      : p === "personas" ? navigate({ to: "/personas" })
      : p === "agents" ? navigate({ to: "/agents" })
      : p === "search" ? navigate({ to: "/search" })
      : p === "import" ? navigate({ to: "/import" })
      : p === "merge" ? navigate({ to: "/merge" })
      : p === "create" ? navigate({ to: "/create" })
      : navigate({ to: "/$place", params: { place: p } }),
    [navigate],
  );
}

function PlaceLink({ place, ...props }: { place: Place } & Omit<React.ComponentProps<"a">, "href">) {
  if (place === "home") return <Link to="/" {...props} />;
  if (place === "health") return <Link to="/health" {...props} />;
  if (place === "projects") return <Link to="/projects" {...props} />;
  if (place === "skills") return <Link to="/skills" {...props} />;
  if (place === "settings") return <Link to="/settings" {...props} />;
  if (place === "personas") return <Link to="/personas" {...props} />;
  if (place === "agents") return <Link to="/agents" {...props} />;
  return <Link to="/$place" params={{ place }} {...props} />;
}

const itemClass = (current: boolean, collapsed: boolean) =>
  cn(
    "flex h-8 items-center gap-2.5 rounded-md text-left type-support outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring",
    collapsed ? "w-8 justify-center" : "w-full px-2",
    current ? "bg-sidebar-accent font-medium text-sidebar-accent-foreground" : "text-sidebar-foreground hover:bg-state-hover",
  );

/** The rail's two widths; the shell's grid and the narrow-window sheet both read them. */
export const RAIL_WIDTH = { open: "232px", collapsed: "48px" } as const;

/**
 * A count that asks for attention: a circle, never a rounded rectangle (Sean's notes, 2026-11-07,
 * f-sidebar-collapse). Beside the label when the rail is open; on the icon's corner when it's
 * collapsed to icons. A count past 9 reads 9+, so the circle stays a circle; the full count is
 * in the words read aloud and in Health.
 */
export function CountBadge({ n, onIcon, label }: { n: number; onIcon: boolean; label: string }) {
  return (
    <span
      className={cn(
        "inline-flex size-[1.125rem] items-center justify-center rounded-full bg-warning-surface type-meta leading-none font-semibold tabular-nums text-warning-text",
        onIcon && "absolute -top-2 -right-2.5 ring-2 ring-sidebar",
      )}
    >
      {n > 9 ? "9+" : n}
      <span className="sr-only">{n > 9 ? ` (${n})` : ""} {label}</span>
    </span>
  );
}

/**
 * A new build is ready (U4): the same circle, on the Settings entry's corner. It's its own link,
 * beside the profile menu rather than inside it, and lands on Settings → About.
 */
function UpdateBadge() {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <Link
            to="/settings"
            search={{ section: "about" }}
            aria-label="A new build is ready. Open About to restart and update"
            className="absolute top-0.5 left-6 inline-flex size-[1.125rem] items-center justify-center rounded-full bg-info-surface type-meta text-info-text ring-2 ring-sidebar outline-none focus-visible:ring-sidebar-ring"
          />
        }
      >
        <Icon name="arrow--up" />
      </TooltipTrigger>
      <TooltipContent side="right">A new build is ready</TooltipContent>
    </Tooltip>
  );
}

export function Rail({ place, collapsed = false, onCollapse }: { place: Place; collapsed?: boolean; onCollapse?: (next: boolean) => void }) {
  const overview = useQuery(overviewQuery);
  // Upkeep is Synapse's (D193): the badge counts only what's yours.
  const counts = overview.data ? severityCounts(forYou(overview.data.issues, overview.data)) : undefined;
  const urgent = counts ? counts.critical + counts.high : 0;
  return (
    <nav aria-label="Places" className="flex min-h-0 flex-col border-r bg-sidebar text-sidebar-foreground">
      {/* The workspace switcher lives in the top bar now (f-top-bar), clear of the window buttons. */}
      <div className={cn("flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto pt-3 pb-2", collapsed ? "items-center px-1" : "px-2")}>
        {PLACES.map((g) => (
          <div key={g.group}>
            {collapsed ? <p className="sr-only">{g.group}</p> : <p className="px-2 pb-1 type-overline text-muted-foreground">{g.group}</p>}
            <ul className="flex flex-col gap-px">
              {g.items.map((it) => {
                const current = place === it.id;
                const badge = it.id === "health" && urgent > 0;
                const link = (
                  <PlaceLink place={it.id} aria-current={current ? "page" : undefined} aria-label={collapsed ? it.label : undefined} className={itemClass(current, collapsed)}>
                    <span className="relative flex">
                      <Icon name={it.icon} />
                      {collapsed && badge && <CountBadge n={urgent} onIcon label="critical or high-severity issues" />}
                    </span>
                    {!collapsed && <span className="flex-1 truncate">{it.label}</span>}
                    {!collapsed && badge && <CountBadge n={urgent} onIcon={false} label="critical or high-severity issues" />}
                  </PlaceLink>
                );
                return (
                  <li key={it.id}>
                    {/* Collapsed, the label is the link's name and its tooltip. */}
                    {collapsed ? (
                      <Tooltip>
                        <TooltipTrigger render={link} />
                        <TooltipContent side="right">{it.label}</TooltipContent>
                      </Tooltip>
                    ) : link}
                  </li>
                );
              })}
            </ul>
          </div>
        ))}
      </div>
      {/* "Ask first" (D199): only while an agent's call waits for you. */}
      <ApprovalsRailEntry collapsed={collapsed} />
      {onCollapse && (
        <div className={cn("flex px-2 pb-1", collapsed ? "justify-center" : "justify-end")}>
          <IconButton
            label={collapsed ? "Expand the sidebar" : "Collapse the sidebar to icons"}
            icon={collapsed ? "side-panel--open" : "side-panel--close"}
            size="icon-sm"
            shortcut={keys("⌘\\")}
            onClick={() => onCollapse(!collapsed)}
          />
        </div>
      )}
      <ProfileRow settingsOpen={place === "settings"} collapsed={collapsed} />
    </nav>
  );
}

/**
 * The workspace switcher (D150), in the top bar beside the brand (f-top-bar): which workspace is
 * open, the others on this device, and how to bring more in. Managing them is Settings →
 * Workspaces; this is the quick way. It sizes to the name, so a long one isn't cut short.
 */
export function WorkspaceSwitcher({ current }: { current: boolean }) {
  const goTo = useGoTo();
  const navigate = useNavigate();
  const list = useWorkspaces();
  const overview = useQuery(overviewQuery);
  const open = list.data?.find((w) => w.open);
  const path = open?.path ?? overview.data?.workspace ?? "";
  const name = open?.name ?? workspaceName(path);
  const switchTo = useWrite<WorkspaceInfo[]>("workspaces", "workspace_open", "Switching workspaces");
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={<button type="button" className={cn(itemClass(current, false), "w-auto max-w-96 min-w-0 shrink")} />}
        aria-label={`Workspace: ${name}. Switch or add a workspace`}
      >
        <Icon name="folder" />
        <span className="min-w-0 truncate font-semibold" title={path}>{name}</span>
        <Icon name="chevron--sort" />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="bottom" align="start" width="fit">
        <DropdownMenuGroup>
          <DropdownMenuLabel className="type-overline">On this device</DropdownMenuLabel>
          {(list.data ?? []).map((w) => (
            <DropdownMenuItem key={w.path} disabled={!w.open && !!switchTo.why} onClick={() => !w.open && switchTo.mutate({ path: w.path })}>
              <Icon name={w.open ? "folder--open" : "folder"} />
              <span className="min-w-0 flex-1 truncate">{w.name}</span>
              {w.open && <Icon name="checkmark" />}
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={() => goTo("merge")}>
          <Icon name="workspace--import" /> Import into {name}…
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => goTo("import")}>
          <Icon name="download" /> Import as a new workspace…
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => goTo("create")}>
          <Icon name="add--alt" /> Create a new workspace…
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={() => void navigate({ to: "/settings", search: { section: "workspaces" } })}>
          <Icon name="settings--adjust" /> Manage workspaces…
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/**
 * You, at the rail's foot (D150): your name, the persona this device is focused on, and the one way
 * into Settings (⌘,). Personal use has no account; your devices are who you are.
 */
function ProfileRow({ settingsOpen, collapsed = false }: { settingsOpen: boolean; collapsed?: boolean }) {
  const profile = useQuery(profileQuery);
  const update = useQuery(updateStatusQuery);
  const navigate = useNavigate();
  const personas = usePersonas();
  const focus = usePref<string | null>("persona.focus", null, ["device", "surface"]);
  const nameOverride = usePref<string>("profile.name", "", ["everywhere"]);
  const me = profile.data;
  const name = nameOverride.value || me?.name || "";
  const persona = personas.data?.find((p) => p.id === focus.value);
  return (
    <div className={cn("relative border-t", collapsed ? "flex justify-center p-1.5" : "p-2")}>
      {updateBadge(update.data) && <UpdateBadge />}
      <DropdownMenu>
        <DropdownMenuTrigger
          render={
            <button
              type="button"
              aria-label={collapsed ? `${name || "You"}. ${persona ? persona.label : "No persona in focus"}` : undefined}
              className={cn(
                "flex items-center gap-2.5 rounded-md p-1.5 text-left outline-none hover:bg-state-hover focus-visible:ring-2 focus-visible:ring-sidebar-ring",
                collapsed ? "w-auto" : "w-full",
                settingsOpen && "bg-sidebar-accent",
              )}
            />
          }
        >
          {/* The name and persona are the button's name (WCAG 2.5.3); the initials only decorate. */}
          <Avatar size="sm" aria-hidden>
            <AvatarFallback>{name ? initials(name) : ""}</AvatarFallback>
          </Avatar>
          {!collapsed && <span className="min-w-0 flex-1">
            <span className="block truncate type-support font-medium text-sidebar-foreground">{name || "\u00a0"}</span>
            <span className="flex items-center gap-1.5 truncate type-meta text-muted-foreground">
              {persona && <PersonaDot color={persona.color} className="size-2" />}
              {persona ? persona.label : "No persona in focus"}
            </span>
          </span>}
          {!collapsed && <Icon name="chevron--sort" />}
        </DropdownMenuTrigger>
        <DropdownMenuContent side="right" align="end">
          {me && (
            <DropdownMenuGroup>
              <DropdownMenuLabel>{name}</DropdownMenuLabel>
              <p className="px-2 pb-1.5 text-xs text-muted-foreground">
                On {me.device} as <span className="font-mono">{me.user}</span>
              </p>
            </DropdownMenuGroup>
          )}
          <DropdownMenuSeparator />
          <DropdownMenuGroup>
            <DropdownMenuLabel>Persona in focus</DropdownMenuLabel>
            <DropdownMenuRadioGroup value={focus.value ?? ""} onValueChange={(v) => focus.set(v || undefined)}>
              {personas.data?.map((p) => (
                <DropdownMenuRadioItem key={p.id} value={p.id}>
                  <PersonaDot color={p.color} /> {p.label}
                </DropdownMenuRadioItem>
              ))}
              <DropdownMenuRadioItem value="">No persona</DropdownMenuRadioItem>
            </DropdownMenuRadioGroup>
          </DropdownMenuGroup>
          <DropdownMenuSeparator />
          <DropdownMenuItem onClick={() => void navigate({ to: "/settings" })}>
            <Icon name="settings" /> Settings
            <DropdownMenuShortcut>{keys("⌘,")}</DropdownMenuShortcut>
          </DropdownMenuItem>
          <DropdownMenuItem disabled>
            <Icon name="locked" /> Lock (waits for signing)
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
