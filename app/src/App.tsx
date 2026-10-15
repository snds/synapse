import { useCallback, useEffect, useState } from "react";
import { Toaster } from "@/components/ui/sonner";
import { Button } from "@/components/ui/button";
import { Icon } from "@/components/ui/icon";
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { CommandPalette } from "@/components/CommandPalette";
import { HealthView } from "@/components/HealthView";
import { HomeView } from "@/components/HomeView";
import { IssueInspector, ProjectInspector } from "@/components/Inspector";
import { PLACES, Rail, type Place } from "@/components/Rail";
import { issues, projects } from "@/mock/data";

type Theme = "light" | "dark" | "system";

function useTheme(): [Theme, (t: Theme) => void] {
  const [theme, setTheme] = useState<Theme>("system");
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && media.matches));
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [theme]);
  return [theme, setTheme];
}

const label = (p: Place) => PLACES.flatMap((g) => g.items).find((i) => i.id === p)?.label ?? "Settings";

/**
 * Fontface's layout (D84): places, the main view, and an inspector for whatever is selected.
 * Prototype on fixture data; Stage 2 adds the Tauri shell, TanStack Router and live engine data.
 */
export default function App() {
  const [place, setPlace] = useState<Place>("home");
  const [project, setProject] = useState(projects[0].id);
  const [issue, setIssue] = useState(issues[0].id);
  const [palette, setPalette] = useState(false);
  const [theme, setTheme] = useTheme();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((o) => !o);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const goTo = useCallback((p: Place) => setPlace(p), []);
  const inspector =
    place === "home" ? <ProjectInspector project={projects.find((p) => p.id === project)!} />
    : place === "health" ? <IssueInspector issue={issues.find((i) => i.id === issue)!} />
    : null;

  // The palette and the toaster sit outside the grid: as grid children they would wrap into a
  // second row and squeeze the three columns.
  return (
    <>
    <div className="grid h-full grid-cols-[232px_1fr_clamp(280px,28vw,360px)]">
      <Rail place={place} onPlace={goTo} />

      <main className="flex min-h-0 min-w-0 flex-col">
        <header className="flex h-13 shrink-0 items-center gap-3 border-b px-6">
          <h1 className="text-sm font-semibold">{label(place)}</h1>
          <span className="flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs text-muted-foreground">
            <Icon name="person" size={14} /> Personal
          </span>
          <div className="flex-1" />
          <Button variant="outline" size="sm" className="w-56 justify-start text-muted-foreground" onClick={() => setPalette(true)}>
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
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
          {place === "home" && <HomeView selected={project} onSelect={setProject} onHealth={() => setPlace("health")} />}
          {place === "health" && <HealthView selected={issue} onSelect={setIssue} />}
          {place !== "home" && place !== "health" && (
            <div className="flex flex-1 flex-col items-center justify-center gap-2 p-6 text-center">
              <Icon name="construction" size={36} weight={300} className="text-muted-foreground" />
              <p className="text-sm font-medium">{label(place)} isn't in this prototype</p>
              <p className="max-w-sm text-xs text-muted-foreground">The prototype shows Home and Health. The rest arrive in Stage 2.</p>
            </div>
          )}
        </div>
      </main>

      <aside aria-label="Inspector" className="flex min-h-0 flex-col border-l">
        <div className="flex h-13 shrink-0 items-center border-b px-4">
          <p className="text-xs font-medium uppercase tracking-wide text-muted-foreground">
            {place === "health" ? "Issue" : place === "home" ? "Project" : "Inspector"}
          </p>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto">
          {inspector ?? <p className="p-4 text-sm text-muted-foreground">Select something to see its details.</p>}
        </div>
      </aside>

    </div>
    <CommandPalette open={palette} onOpenChange={setPalette} onPlace={goTo} onTheme={setTheme} />
    <Toaster position="bottom-center" />
    </>
  );
}
