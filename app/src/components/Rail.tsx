import { useCallback } from "react";
import {
  Avatar, AvatarFallback, DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel,
  DropdownMenuSeparator, DropdownMenuTrigger, Icon, type IconName, cn,
} from "@unicron/ui";
import brand from "@brand/brand.json";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useRouterState } from "@tanstack/react-router";
import { dragRegion, useTitleBar } from "@/components/TitleBar";
import { overviewQuery, profileQuery, severityCounts } from "@/lib/engine";

/**
 * The rail's places: the workspace itself (Sean's review, F4 and F5). What connects the workspace
 * to apps, accounts, agents and plugins lives in Settings; making a workspace (Create, Import) is
 * the "Add a workspace" control below Settings.
 */
export type Place = "home" | "library" | "graph" | "skills" | "health" | "harnesses" | "projects" | "settings" | "create" | "import" | "merge";

export const PLACES: { group: string; items: { id: Place; label: string; icon: IconName }[] }[] = [
  { group: "Workspace", items: [
    { id: "home", label: "Home", icon: "home" },
    { id: "library", label: "Library", icon: "folder_open" },
    { id: "graph", label: "Graph", icon: "hub" },
    { id: "skills", label: "Domains & skills", icon: "category" },
    { id: "health", label: "Health", icon: "monitor_heart" },
    { id: "harnesses", label: "Harnesses", icon: "verified" },
    { id: "projects", label: "Projects", icon: "view_kanban" },
  ] },
];

const LABELS: Partial<Record<Place, string>> = { settings: "Settings", create: "Create a workspace", import: "Import as a new workspace", merge: "Import into this workspace" };
const ALL: Place[] = [...PLACES.flatMap((g) => g.items.map((i) => i.id)), "settings", "create", "import", "merge"];
export const isPlace = (s: string): s is Place => (ALL as string[]).includes(s);
export const placeLabel = (p: Place) => PLACES.flatMap((g) => g.items).find((i) => i.id === p)?.label ?? LABELS[p] ?? p;

/** The place the address shows: "/" is Home, "/health" is Health, "/<place>" the rest. */
export function usePlace(): Place {
  const path = useRouterState({ select: (s) => s.location.pathname });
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
  return <Link to="/$place" params={{ place }} {...props} />;
}

const itemClass = (current: boolean) =>
  cn(
    "flex h-8 w-full items-center gap-2.5 rounded-md px-2 text-left type-support outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring",
    current ? "bg-sidebar-accent font-medium text-sidebar-accent-foreground" : "text-sidebar-foreground hover:bg-sidebar-accent/60",
  );

export function Rail({ place }: { place: Place }) {
  const titleBar = useTitleBar();
  const overview = useQuery(overviewQuery);
  const counts = overview.data ? severityCounts(overview.data.issues) : undefined;
  const urgent = counts ? counts.critical + counts.high : 0;
  return (
    <nav aria-label="Places" className="flex min-h-0 flex-col border-r bg-sidebar text-sidebar-foreground">
      {/* The 52px top row: on macOS the window buttons sit at its left, and the row moves the window. */}
      <div className={cn("flex h-13 shrink-0 items-center gap-2 px-4 select-none", titleBar && "pl-21")} {...dragRegion(titleBar)}>
        <span className="flex size-6 items-center justify-center rounded-md bg-primary type-support text-primary-foreground">
          <Icon name="hub" fill />
        </span>
        <span className="text-sm font-semibold">{brand.name}</span>
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-2 pb-2">
        {PLACES.map((g) => (
          <div key={g.group}>
            <p className="px-2 pb-1 type-overline text-muted-foreground">{g.group}</p>
            <ul className="flex flex-col gap-px">
              {g.items.map((it) => (
                <li key={it.id}>
                  <PlaceLink place={it.id} aria-current={place === it.id ? "page" : undefined} className={itemClass(place === it.id)}>
                    <Icon name={it.icon} fill={place === it.id} />
                    <span className="flex-1 truncate">{it.label}</span>
                    {it.id === "health" && urgent > 0 && (
                      <span className="rounded-full bg-warning-surface px-1.5 type-meta font-medium tabular-nums text-warning-text">
                        {urgent}
                        <span className="sr-only"> critical or high-severity issues</span>
                      </span>
                    )}
                  </PlaceLink>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
      <div className="flex flex-col gap-px border-t p-2">
        <PlaceLink place="settings" aria-current={place === "settings" ? "page" : undefined} className={itemClass(place === "settings")}>
          <Icon name="settings" fill={place === "settings"} />
          Settings
        </PlaceLink>
        <WorkspaceControl current={place === "create" || place === "import" || place === "merge"} />
      </div>
      <ProfileRow />
    </nav>
  );
}

/**
 * The workspace control (F5, D99): the open workspace, and how to bring more in. For someone who
 * already has a workspace, the everyday job is importing into it (another workspace, or parts of
 * one), so that comes first; making another workspace (import as new, create) comes after, and
 * switching joins them once there's more than one. The flows arrive with Stage 3.
 */
function WorkspaceControl({ current }: { current: boolean }) {
  const goTo = useGoTo();
  const overview = useQuery(overviewQuery);
  const path = overview.data?.workspace ?? "";
  const name = path.split(/[\\/]/).filter(Boolean).pop() ?? "Workspace";
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<button type="button" className={itemClass(current)} />}>
        <Icon name="folder_special" fill={current} />
        <span className="flex-1 truncate" title={path}>{name}</span>
        <Icon name="unfold_more" />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="right" align="end">
        <DropdownMenuGroup>
          <DropdownMenuLabel>{name}</DropdownMenuLabel>
          <DropdownMenuItem onClick={() => goTo("merge")}>
            <Icon name="input" /> Import into this workspace…
          </DropdownMenuItem>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={() => goTo("import")}>
          <Icon name="download" /> Import as a new workspace…
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => goTo("create")}>
          <Icon name="add_circle" /> Create a new workspace…
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Two initials from a name, for the avatar. */
function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  return ((parts[0]?.[0] ?? "") + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase() || "?";
}

/**
 * You (F6), at the rail's foot: your name and this device. Personal use has no account, so this
 * is you as the device knows you; personas are yours but separate, and switch in the header.
 */
function ProfileRow() {
  const profile = useQuery(profileQuery);
  const goTo = useGoTo();
  const me = profile.data;
  return (
    <div className="border-t p-2">
      <DropdownMenu>
        <DropdownMenuTrigger
          render={
            <button
              type="button"
              className="flex w-full items-center gap-2.5 rounded-md p-1.5 text-left outline-none hover:bg-sidebar-accent/60 focus-visible:ring-2 focus-visible:ring-sidebar-ring"
            />
          }
        >
          {/* The name and device are the button's name (WCAG 2.5.3); the initials only decorate. */}
          <Avatar size="sm" aria-hidden>
            <AvatarFallback>{me ? initials(me.name) : ""}</AvatarFallback>
          </Avatar>
          <span className="min-w-0 flex-1">
            <span className="block truncate type-support font-medium text-sidebar-foreground">{me?.name ?? "\u00a0"}</span>
            <span className="block truncate type-meta text-muted-foreground">{me?.device ?? "\u00a0"}</span>
          </span>
          <Icon name="unfold_more" />
        </DropdownMenuTrigger>
        <DropdownMenuContent side="right" align="end">
          {me && (
            <DropdownMenuGroup>
              <DropdownMenuLabel>{me.name}</DropdownMenuLabel>
              <div className="flex max-w-64 flex-col gap-0.5 px-2 pb-1.5 text-xs text-muted-foreground">
                <span>
                  Signed in to this computer as <span className="font-mono">{me.user}</span>
                </span>
                <span>No account: on your own devices, your devices are who you are.</span>
              </div>
            </DropdownMenuGroup>
          )}
          <DropdownMenuSeparator />
          <DropdownMenuItem onClick={() => goTo("settings")}>
            <Icon name="settings" /> Settings
          </DropdownMenuItem>
          <DropdownMenuItem disabled>
            <Icon name="lock" /> Lock (waits for signing)
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
