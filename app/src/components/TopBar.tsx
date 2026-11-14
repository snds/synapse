import { useQuery } from "@tanstack/react-query";
import { Badge, Button, cn, Icon, IconButton, Kbd, Spinner } from "@unicron/ui";
import { toast } from "@unicron/ui";
import brand from "@brand/brand.json";
import { WorkspaceSwitcher, type Place } from "@/components/Rail";
import { dragRegion, useTitleBar } from "@/components/TitleBar";
import { overviewQuery, SOURCE } from "@/lib/engine";
import { worstCase } from "@/mock/worst";
import { keys } from "@/lib/keys";

/** Re-reads the workspace now, and says what the refresh did. */
function IndexRefresh() {
  const overview = useQuery(overviewQuery);
  const refresh = async () => {
    const r = await overview.refetch();
    if (r.error) toast.error(`Couldn't read the workspace: ${String(r.error)}`);
    else if (r.data?.source === "engine") {
      const { parsed, millis } = r.data.report;
      toast(`Index refreshed: ${parsed.toLocaleString()} ${parsed === 1 ? "file" : "files"} re-read in ${millis} ms`);
    }
  };
  return (
    // While it refreshes, the glyph spins but says nothing: the button's name stays its label
    // (WCAG 2.5.3), and aria-busy says it's working.
    <IconButton label="Refresh the index" disabled={overview.isFetching} aria-busy={overview.isFetching} onClick={refresh}>
      {overview.isFetching ? <Spinner role="presentation" aria-label="" aria-hidden /> : <Icon name="renew" />}
    </IconButton>
  );
}

/**
 * The control bar across the top of the window (Sean's feedback, 2026-10-28, f-top-bar): the brand,
 * the workspace picker, search (⌘K) and the index refresh. It's 52px, and on macOS it's the window's
 * title bar: the window buttons sit at its left, so the brand starts after them (pl-21) and the
 * picker's name has the room it needs. Drag it to move the window. Windows keeps its native frame
 * above it. The page's own heading sits below, with its content (Page).
 */
export function TopBar({ place, onSearch }: { place: Place; onSearch: () => void }) {
  const titleBar = useTitleBar();
  return (
    <header
      className={cn("flex h-13 shrink-0 items-center gap-2 border-b bg-sidebar px-3 text-sidebar-foreground select-none", titleBar && "pl-21")}
      {...dragRegion(titleBar)}
    >
      <span className="flex shrink-0 items-center gap-2 px-1">
        <span aria-hidden className="flex size-6 items-center justify-center rounded-md bg-primary text-primary-foreground">
          <Icon name="chart--relationship" />
        </span>
        <span className="text-sm font-semibold whitespace-nowrap">{brand.name}</span>
      </span>
      <span aria-hidden className="text-muted-foreground">/</span>
      <WorkspaceSwitcher current={place === "create" || place === "import" || place === "merge"} />
      {SOURCE === "sample" && worstCase() && (
        <span className="flex shrink-0">
          <Badge variant="outline">
            <Icon name="chemistry" data-icon="inline-start" /> Worst-case sample
          </Badge>
        </span>
      )}
      <div className="min-w-4 flex-1" />
      <Button variant="outline" className="w-56 shrink-0 justify-start text-muted-foreground lg:w-72" onClick={onSearch}>
        <Icon name="search" />
        {/* Narrow windows keep the short label, so it never trails off. */}
        <span className="flex-1 truncate text-left">
          <span className="lg:hidden">Search</span>
          <span className="hidden lg:inline">Search or run a command</span>
        </span>
        <Kbd>{keys("⌘K")}</Kbd>
      </Button>
      <IndexRefresh />
    </header>
  );
}
