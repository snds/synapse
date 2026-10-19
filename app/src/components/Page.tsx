import { useQuery } from "@tanstack/react-query";
import { Badge, Button, cn, Icon, IconButton, Kbd, DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger, Spinner } from "@unicron/ui";
import { toast } from "sonner";
import { placeLabel, type Place } from "@/components/Rail";
import { useShell, type Theme } from "@/components/Shell";
import { dragRegion, useTitleBar } from "@/components/TitleBar";
import { overviewQuery, SOURCE } from "@/lib/engine";
import { worstCase } from "@/mock/worst";

/**
 * The bar across the top of a pane, or a toolbar row under the page header: one height everywhere
 * (Sean's UI review, 2026-10-18), so bars side by side, like the Library's three, read as one band.
 * 48px: a 32px control with 8px above and below. A bar of line tabs passes `items-stretch` and its
 * `TabsList` takes `size="fill"` (Unicron), so the labels center with the controls in the bars
 * beside it and the marker sits on the bar's border. A bar that may
 * wrap passes `h-auto min-h-12 flex-wrap py-1.5` and keeps the height while it fits on one line.
 */
export function PaneBar({ className, ...props }: React.ComponentProps<"div">) {
  return <div data-slot="pane-bar" className={cn("flex h-12 shrink-0 items-center gap-2 border-b px-3", className)} {...props} />;
}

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
 * One place: its main view, the grid's second column. Its top row is 52px, matching the rail's, so
 * the two line up into one bar (the title bar on macOS). What you select opens in a DetailSheet
 * (Sean's review, F1), not a standing column.
 */
export function Page({ place, children }: { place: Place; children: React.ReactNode }) {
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
          {SOURCE === "sample" && worstCase() && (
            <Badge variant="outline">
              <Icon name="science" data-icon="inline-start" /> Worst-case sample
            </Badge>
          )}
          <div className="flex-1" />
          <IndexRefresh />
          <Button variant="outline" className="w-72 justify-start text-muted-foreground" onClick={openPalette}>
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
    </>
  );
}
