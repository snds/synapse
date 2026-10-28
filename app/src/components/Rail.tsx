import { useCallback } from "react";
import {
  Avatar, AvatarFallback, DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel,
  DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuShortcut, DropdownMenuTrigger, Icon, type IconName, cn,
} from "@unicron/ui";
import brand from "@brand/brand.json";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useRouterState } from "@tanstack/react-router";
import { dragRegion, useTitleBar } from "@/components/TitleBar";
import { overviewQuery, profileQuery, severityCounts } from "@/lib/engine";
import { PersonaDot } from "@/components/settings/Controls";
import { usePersonas, usePref, useWorkspaces, useWrite } from "@/components/settings/store";
import { initials } from "@/components/settings/YouSections";
import { workspaceName, type WorkspaceInfo } from "@/lib/connections";

/**
 * The rail's places: the workspace itself (Sean's review, F4 and F5). What connects the workspace
 * to apps, accounts, agents and plugins lives in Settings, reached from the profile menu (⌘,); the
 * workspace switcher at the top holds making and importing workspaces (D150).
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
      <div className={cn("flex h-13 shrink-0 items-center gap-2 px-2 select-none", titleBar && "pl-21")} {...dragRegion(titleBar)}>
        <WorkspaceSwitcher current={place === "create" || place === "import" || place === "merge"} />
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
      <ProfileRow settingsOpen={place === "settings"} />
    </nav>
  );
}

/**
 * The workspace switcher (D150), at the top of the rail where Slack, Linear and Notion keep theirs:
 * which workspace is open, the others on this device, and how to bring more in. Managing them is
 * Settings → Workspaces; this is the quick way.
 */
function WorkspaceSwitcher({ current }: { current: boolean }) {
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
        render={<button type="button" className={cn(itemClass(current), "h-9 min-w-0")} />}
        aria-label={`Workspace: ${name}. Switch or add a workspace`}
      >
        <span className="flex size-6 shrink-0 items-center justify-center rounded-md bg-primary text-primary-foreground">
          <Icon name="hub" fill />
        </span>
        <span className="flex min-w-0 flex-1 flex-col leading-tight">
          <span className="truncate text-sm font-semibold" title={path}>{name}</span>
          <span className="truncate type-meta text-muted-foreground">{brand.name}</span>
        </span>
        <Icon name="unfold_more" />
      </DropdownMenuTrigger>
      <DropdownMenuContent side="bottom" align="start">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Workspaces on this device</DropdownMenuLabel>
          {(list.data ?? []).map((w) => (
            <DropdownMenuItem key={w.path} onClick={() => !w.open && switchTo.mutate({ path: w.path })}>
              <Icon name="folder_special" fill={w.open} />
              <span className="min-w-0 flex-1 truncate">{w.name}</span>
              {w.open && <Icon name="check" />}
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={() => goTo("merge")}>
          <Icon name="input" /> Import into {name}…
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => goTo("import")}>
          <Icon name="download" /> Import as a new workspace…
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => goTo("create")}>
          <Icon name="add_circle" /> Create a new workspace…
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={() => void navigate({ to: "/settings", search: { section: "workspaces" } })}>
          <Icon name="tune" /> Manage workspaces…
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/**
 * You, at the rail's foot (D150): your name, the persona this device is focused on, and the one way
 * into Settings (⌘,). Personal use has no account; your devices are who you are.
 */
function ProfileRow({ settingsOpen }: { settingsOpen: boolean }) {
  const profile = useQuery(profileQuery);
  const navigate = useNavigate();
  const personas = usePersonas();
  const focus = usePref<string | null>("persona.focus", null, ["device", "surface"]);
  const nameOverride = usePref<string>("profile.name", "", ["everywhere"]);
  const me = profile.data;
  const name = nameOverride.value || me?.name || "";
  const persona = personas.data?.find((p) => p.id === focus.value);
  return (
    <div className="border-t p-2">
      <DropdownMenu>
        <DropdownMenuTrigger
          render={
            <button
              type="button"
              className={cn(
                "flex w-full items-center gap-2.5 rounded-md p-1.5 text-left outline-none hover:bg-sidebar-accent/60 focus-visible:ring-2 focus-visible:ring-sidebar-ring",
                settingsOpen && "bg-sidebar-accent",
              )}
            />
          }
        >
          {/* The name and persona are the button's name (WCAG 2.5.3); the initials only decorate. */}
          <Avatar size="sm" aria-hidden>
            <AvatarFallback>{name ? initials(name) : ""}</AvatarFallback>
          </Avatar>
          <span className="min-w-0 flex-1">
            <span className="block truncate type-support font-medium text-sidebar-foreground">{name || "\u00a0"}</span>
            <span className="flex items-center gap-1.5 truncate type-meta text-muted-foreground">
              {persona && <PersonaDot color={persona.color} className="size-2" />}
              {persona ? persona.label : "No persona in focus"}
            </span>
          </span>
          <Icon name="unfold_more" />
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
            <DropdownMenuShortcut>⌘,</DropdownMenuShortcut>
          </DropdownMenuItem>
          <DropdownMenuItem disabled>
            <Icon name="lock" /> Lock (waits for signing)
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
