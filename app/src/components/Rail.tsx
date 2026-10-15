import brand from "@brand/brand.json";
import { Icon } from "@/components/ui/icon";
import { cn } from "@/lib/utils";

export type Place =
  | "home" | "library" | "graph" | "skills" | "health" | "projects"
  | "personas" | "integrations" | "apps" | "agents" | "create" | "import" | "plugins" | "settings";

export const PLACES: { group: string; items: { id: Place; label: string; icon: string; count?: number }[] }[] = [
  { group: "Workspace", items: [
    { id: "home", label: "Home", icon: "home" },
    { id: "library", label: "Library", icon: "folder_open" },
    { id: "graph", label: "Graph", icon: "hub" },
    { id: "skills", label: "Domains & skills", icon: "category" },
    { id: "health", label: "Health", icon: "monitor_heart", count: 93 },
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

export function Rail({ place, onPlace }: { place: Place; onPlace: (p: Place) => void }) {
  return (
    <nav aria-label="Places" className="flex min-h-0 flex-col border-r bg-sidebar text-sidebar-foreground">
      {/* The 52px top row: on macOS the window buttons sit here, and the row moves the window. */}
      <div className="flex h-13 shrink-0 items-center gap-2 px-4">
        <span className="flex size-6 items-center justify-center rounded-md bg-primary text-primary-foreground">
          <Icon name="hub" size={16} filled />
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
                  <button
                    type="button"
                    onClick={() => onPlace(it.id)}
                    aria-current={place === it.id ? "page" : undefined}
                    className={cn(
                      "flex h-8 w-full items-center gap-2.5 rounded-md px-2 text-left text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring",
                      place === it.id
                        ? "bg-sidebar-accent font-medium text-sidebar-accent-foreground"
                        : "hover:bg-sidebar-accent/60",
                    )}
                  >
                    <Icon name={it.icon} size={18} filled={place === it.id} />
                    <span className="flex-1 truncate">{it.label}</span>
                    {it.count !== undefined && (
                      <span className="rounded-full bg-warning-surface px-1.5 text-[11px] font-medium tabular-nums text-warning-text">
                        {it.count}
                        <span className="sr-only"> high-severity issues</span>
                      </span>
                    )}
                  </button>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
      <div className="border-t p-2">
        <button
          type="button"
          onClick={() => onPlace("settings")}
          aria-current={place === "settings" ? "page" : undefined}
          className={cn(
            "flex h-8 w-full items-center gap-2.5 rounded-md px-2 text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-sidebar-ring",
            place === "settings" ? "bg-sidebar-accent font-medium" : "hover:bg-sidebar-accent/60",
          )}
        >
          <Icon name="settings" size={18} filled={place === "settings"} />
          Settings
        </button>
      </div>
    </nav>
  );
}
