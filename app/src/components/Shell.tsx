import { createContext, useContext, useEffect, useState } from "react";
import { Outlet } from "@tanstack/react-router";
import { Toaster } from "@/components/ui/sonner";
import { CommandPalette } from "@/components/CommandPalette";
import { Rail, usePlace } from "@/components/Rail";
import { syncWindowTheme } from "@/components/TitleBar";

export type Theme = "light" | "dark" | "system";

function useTheme(): [Theme, (t: Theme) => void] {
  const [theme, setTheme] = useState<Theme>("system");
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && media.matches));
    apply();
    syncWindowTheme(theme);
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [theme]);
  return [theme, setTheme];
}

type ShellState = { openPalette: () => void; theme: Theme; setTheme: (t: Theme) => void };
const ShellContext = createContext<ShellState | null>(null);

export function useShell(): ShellState {
  const state = useContext(ShellContext);
  if (!state) throw new Error("useShell is only for pages inside the Shell");
  return state;
}

/**
 * Fontface's layout (D84): places, the main view, and an inspector for whatever is selected.
 * Each route renders the main view and the inspector itself (Page), as the grid's last two columns.
 */
export function Shell() {
  const [palette, setPalette] = useState(false);
  const [theme, setTheme] = useTheme();
  const place = usePlace();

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

  // The palette and the toaster sit outside the grid: as grid children they would wrap into a
  // second row and squeeze the three columns.
  return (
    <ShellContext.Provider value={{ openPalette: () => setPalette(true), theme, setTheme }}>
      <div className="grid h-full grid-cols-[232px_1fr_clamp(280px,28vw,360px)]">
        <Rail place={place} />
        <Outlet />
      </div>
      <CommandPalette open={palette} onOpenChange={setPalette} onTheme={setTheme} />
      <Toaster position="bottom-center" />
    </ShellContext.Provider>
  );
}
