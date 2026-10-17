import { useQuery } from "@tanstack/react-query";
import { Badge, Button, Icon, IconButton, Kbd, DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger, Spinner } from "@unicron/ui";
import { toast } from "sonner";
import { placeLabel, type Place } from "@/components/Rail";
import { useShell, type Theme } from "@/components/Shell";
import { dragRegion, useTitleBar } from "@/components/TitleBar";
import { overviewQuery } from "@/lib/engine";

/** Marks data the engine doesn't provide yet, so nothing sample passes for real. */
export function SampleTag() {
  return (
    <Badge variant="outline" title="Sample data: the engine doesn't provide this yet">
      Sample
    </Badge>
  );
}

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
      {overview.isFetching ? <Spinner role="presentation" aria-label="" aria-hidden /> : <Icon name="refresh" />}
    </IconButton>
  );
}

/**
 * One place: its main view and the inspector, the grid's second and third columns. Both top rows
 * are 52px, matching the rail's, so the three line up into one bar (the title bar on macOS).
 */
export function Page({ place, inspectorLabel, inspector, children }: {
  place: Place;
  inspectorLabel: string;
  inspector?: React.ReactNode;
  children: React.ReactNode;
}) {
  const { openPalette, theme, setTheme } = useShell();
  const titleBar = useTitleBar();
  return (
    <>
      <main className="flex min-h-0 min-w-0 flex-col">
        <header className="flex h-13 shrink-0 items-center gap-3 border-b px-6 select-none" {...dragRegion(titleBar)}>
          <h1 className="text-sm font-semibold whitespace-nowrap">{placeLabel(place)}</h1>
          <Badge variant="outline">
            <Icon name="person" data-icon="inline-start" /> Personal
          </Badge>
          <div className="flex-1" />
          <IndexRefresh />
          <Button variant="outline" size="sm" className="w-56 justify-start text-muted-foreground" onClick={openPalette}>
            <Icon name="search" />
            <span className="flex-1 text-left">Search or run a command</span>
            <Kbd>⌘K</Kbd>
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger
              render={<IconButton label="Appearance" icon={theme === "dark" ? "dark_mode" : theme === "light" ? "light_mode" : "contrast"} />}
            />
            <DropdownMenuContent align="end">
              <DropdownMenuRadioGroup value={theme} onValueChange={(v) => setTheme(v as Theme)}>
                <DropdownMenuRadioItem value="system">Match the system</DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="light">Light</DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="dark">Dark</DropdownMenuRadioItem>
              </DropdownMenuRadioGroup>
            </DropdownMenuContent>
          </DropdownMenu>
        </header>
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">{children}</div>
      </main>

      <aside aria-label="Inspector" className="flex min-h-0 flex-col border-l">
        <div className="flex h-13 shrink-0 items-center border-b px-4 select-none" {...dragRegion(titleBar)}>
          <p className="text-xs font-medium uppercase tracking-wide text-muted-foreground">{inspectorLabel}</p>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto">
          {inspector ?? <p className="p-4 text-sm text-muted-foreground">Select something to see its details.</p>}
        </div>
      </aside>
    </>
  );
}
