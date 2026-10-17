import { useCallback } from "react";
import { Icon, type IconName, cn } from "@unicron/ui";
import brand from "@brand/brand.json";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useRouterState } from "@tanstack/react-router";
import { dragRegion, useTitleBar } from "@/components/TitleBar";
import { overviewQuery, severityCounts } from "@/lib/engine";

export type Place =
  | "home" | "library" | "graph" | "skills" | "health" | "projects"
  | "personas" | "integrations" | "apps" | "agents" | "create" | "import" | "plugins" | "settings";

export const PLACES: { group: string; items: { id: Place; label: string; icon: IconName }[] }[] = [
  { group: "Workspace", items: [
    { id: "home", label: "Home", icon: "home" },
    { id: "library", label: "Library", icon: "folder_open" },
    { id: "graph", label: "Graph", icon: "hub" },
    { id: "skills", label: "Domains & skills", icon: "category" },
    { id: "health", label: "Health", icon: "monitor_heart" },
    { id: "projects", label: "Projects", icon: "view_kanban" },
  ] },
  { group: "Connect", items: [
    { id: "personas", label: "Personas & access", icon: "shield_person" },
    { id: "integrations", label: "Integrations", icon: "cable" },
    { id: "apps", label: "Agent apps", icon: "apps" },
    { id: "agents", label: "Agents", icon: "smart_toy" },
  ] },
  { group: "Build", items: [
    { id: "create", label: "Create", icon: "add_circle" },
    { id: "import", label: "Import", icon: "download" },
    { id: "plugins", label: "Plugins", icon: "extension" },
  ] },
];

const ALL: Place[] = [...PLACES.flatMap((g) => g.items.map((i) => i.id)), "settings"];
export const isPlace = (s: string): s is Place => (ALL as string[]).includes(s);
export const placeLabel = (p: Place) => PLACES.flatMap((g) => g.items).find((i) => i.id === p)?.label ?? "Settings";

/** The place the address shows: "/" is Home, "/health" is Health, "/<place>" the rest. */
export function usePlace(): Place {
  const path = useRouterState({ select: (s) => s.location.pathname });
  const name = path.replace(/^\//, "") || "home";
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
      : p === "apps" ? navigate({ to: "/apps" })
      : p === "settings" ? navigate({ to: "/settings" })
      : navigate({ to: "/$place", params: { place: p } }),
    [navigate],
  );
}

function PlaceLink({ place, ...props }: { place: Place } & Omit<React.ComponentProps<"a">, "href">) {
  if (place === "home") return <Link to="/" {...props} />;
  if (place === "health") return <Link to="/health" {...props} />;
  if (place === "projects") return <Link to="/projects" {...props} />;
  if (place === "skills") return <Link to="/skills" {...props} />;
  if (place === "apps") return <Link to="/apps" {...props} />;
  if (place === "settings") return <Link to="/settings" {...props} />;
  return <Link to="/$place" params={{ place }} {...props} />;
}

const itemClass = (current: boolean) =>
  cn(
    "flex h-8 w-full items-center gap-2.5 rounded-md px-2 text-left text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring",
    current ? "bg-sidebar-accent font-medium text-sidebar-accent-foreground" : "hover:bg-sidebar-accent/60",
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
        <span className="flex size-6 items-center justify-center rounded-md bg-primary text-primary-foreground">
          <Icon className="size-4" name="hub" fill />
        </span>
        <span className="text-sm font-semibold">{brand.name}</span>
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-2 pb-2">
        {PLACES.map((g) => (
          <div key={g.group}>
            <p className="px-2 pb-1 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">{g.group}</p>
            <ul className="flex flex-col gap-px">
              {g.items.map((it) => (
                <li key={it.id}>
                  <PlaceLink place={it.id} aria-current={place === it.id ? "page" : undefined} className={itemClass(place === it.id)}>
                    <Icon className="size-4.5" name={it.icon} fill={place === it.id} />
                    <span className="flex-1 truncate">{it.label}</span>
                    {it.id === "health" && urgent > 0 && (
                      <span className="rounded-full bg-warning-surface px-1.5 text-[11px] font-medium tabular-nums text-warning-text">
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
      <div className="border-t p-2">
        <PlaceLink place="settings" aria-current={place === "settings" ? "page" : undefined} className={itemClass(place === "settings")}>
          <Icon className="size-4.5" name="settings" fill={place === "settings"} />
          Settings
        </PlaceLink>
      </div>
    </nav>
  );
}
