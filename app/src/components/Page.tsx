import { useQuery } from "@tanstack/react-query";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Icon } from "@/components/ui/icon";
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { placeLabel, type Place } from "@/components/Rail";
import { useShell, type Theme } from "@/components/Shell";
import { dragRegion, useTitleBar } from "@/components/TitleBar";
import { overviewQuery } from "@/lib/engine";
import { cn } from "@/lib/utils";

/** Marks data the engine doesn't provide yet, so nothing sample passes for real. */
export function SampleTag() {
  return (
    <span
      title="Sample data: the engine doesn't provide this yet"
      className="rounded-full border px-1.5 text-[10px] font-medium uppercase tracking-wide text-muted-foreground"
    >
      Sample
    </span>
  );
}

/** Re-reads the workspace now, and says what the refresh did. */
function RefreshButton() {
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
    <Button variant="ghost" size="icon" aria-label="Refresh the index" disabled={overview.isFetching} onClick={refresh}>
      <Icon name="refresh" size={18} className={cn(overview.isFetching && "animate-spin")} />
    </Button>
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
          <h1 className="text-sm font-semibold">{placeLabel(place)}</h1>
          <span className="flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs text-muted-foreground">
            <Icon name="person" size={14} /> Personal
          </span>
          <div className="flex-1" />
          <RefreshButton />
          <Button variant="outline" size="sm" className="w-56 justify-start text-muted-foreground" onClick={openPalette}>
            <Icon name="search" size={16} />
            <span className="flex-1 text-left">Search or run a command</span>
            <kbd className="font-sans text-[11px]">⌘K</kbd>
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger render={<Button variant="ghost" size="icon" aria-label="Appearance" />}>
              <Icon name={theme === "dark" ? "dark_mode" : theme === "light" ? "light_mode" : "contrast"} size={18} />
            </DropdownMenuTrigger>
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
