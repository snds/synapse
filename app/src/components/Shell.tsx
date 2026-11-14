import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { Toaster } from "@unicron/ui";
import { Outlet, useNavigate, useRouterState } from "@tanstack/react-router";
import { toast } from "@unicron/ui";
import { appLink, linkText } from "@/lib/links";
import { CommandPalette } from "@/components/CommandPalette";
import { COPY_FAILED } from "@/components/DetailSheet";
import { InPlaceProvider } from "@/components/InPlace";
import { RAIL_WIDTH, Rail, usePlace } from "@/components/Rail";
import { TopBar } from "@/components/TopBar";
import { syncWindowTheme, useTitleBar } from "@/components/TitleBar";
import { usePref } from "@/components/settings/store";
import { PrefsSourcePrompt } from "@/components/settings/PrefsBackup";
import { QuitGuard } from "@/components/QuitGuard";
import { Approvals } from "@/components/Approvals";
import { CutTextHovercard } from "@/components/Hovercard";
import { ANY_SCOPE } from "@/lib/prefs";

export type Theme = "light" | "dark" | "system";

const THEME_KEY = "theme";

/** The saved appearance, if any. Storage can be unavailable (private windows, tests). */
function savedTheme(): Theme {
  try {
    const t = localStorage.getItem(THEME_KEY);
    return t === "light" || t === "dark" ? t : "system";
  } catch {
    return "system";
  }
}

/**
 * This app's theme in Unicron 1.0 (its identity and live colours and its tinted neutrals), as
 * index.html declares it on <html>. Read once here, so the theme's name is written in one place.
 */
const APP_THEME = typeof document === "undefined" ? undefined : document.documentElement.dataset.theme;

/**
 * The appearance setting. Unicron 1.0 has two axes on <html>: `data-theme` picks the app (set in
 * index.html and kept here), and the `dark` class picks the ground: with it graphite, without it
 * stone. The stored values stay light, dark and system; the names shown are Stone, Graphite and
 * System. The window buttons (syncWindowTheme) and the toaster follow. It's a preference like any
 * other (D149), so it can differ by device or persona; this device's last choice is kept for the
 * first paint.
 */
function useAppTheme(): [Theme, (t: Theme) => void] {
  const pref = usePref<Theme>("appearance.theme", savedTheme(), ANY_SCOPE);
  const theme = pref.ready ? pref.value : savedTheme();
  const setTheme = pref.set;
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      if (APP_THEME) document.documentElement.dataset.theme = APP_THEME;
      document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && media.matches));
    };
    apply();
    syncWindowTheme(theme);
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      // Not remembered this time; the setting still applies.
    }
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
 * Fontface's layout (D84), less its standing inspector (Sean's review, F1): the top bar across the
 * window, then places and the main view. Each route renders the main view (Page); what you select
 * opens in a sheet over it, and a sheet another page holds can open here in place (InPlace).
 */
export function Shell() {
  const [palette, setPalette] = useState(false);
  const [theme, setTheme] = useAppTheme();
  const place = usePlace();
  // The sidebar collapsed to icons (f-sidebar-collapse), remembered like any other preference.
  const rail = usePref<boolean>("layout.rail_collapsed", false, ANY_SCOPE);
  const railWidth = rail.value ? RAIL_WIDTH.collapsed : RAIL_WIDTH.open;
  const railRef = useRef(rail);
  railRef.current = rail;
  useEffect(() => {
    document.documentElement.style.setProperty("--rail-width", railWidth);
  }, [railWidth]);
  const ownTitleBar = useTitleBar();
  const location = useRouterState({ select: (s) => s.location });
  const navigate = useNavigate();

  /**
   * Copy a link to what's on screen (D107; ⌘⇧C, and the palette). The item on screen has its own
   * Copy link, which knows the web form too, so that one is pressed; otherwise the app link to
   * the place as it is.
   */
  const copyLink = useCallback(async () => {
    const own = document.querySelector<HTMLButtonElement>('[data-copy-link="primary"]');
    if (own) {
      own.click();
      return;
    }
    try {
      await navigator.clipboard.writeText(linkText(appLink(location.pathname, location.search as Record<string, unknown>)));
      toast.success("Link copied, for the app");
    } catch {
      toast.error(COPY_FAILED);
    }
  }, [location]);
  const copyLinkRef = useRef(copyLink);
  copyLinkRef.current = copyLink;

  // Popups keep clear of the title bar only while the app's own row is it (app-extension.css).
  useEffect(() => {
    document.documentElement.toggleAttribute("data-own-title-bar", ownTitleBar);
  }, [ownTitleBar]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((o) => !o);
      }
      // ⌘\ collapses the sidebar to icons, or opens it again.
      if ((e.metaKey || e.ctrlKey) && e.key === "\\") {
        e.preventDefault();
        railRef.current.set(!railRef.current.value);
      }
      // ⌘, opens Settings, as in every Mac app.
      if ((e.metaKey || e.ctrlKey) && e.key === ",") {
        e.preventDefault();
        void navigate({ to: "/settings" });
      }
      if ((e.metaKey || e.ctrlKey) && e.shiftKey && e.key.toLowerCase() === "c") {
        e.preventDefault();
        void copyLinkRef.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate]);

  // The palette and the toaster sit outside the grid: as grid children they would wrap into a
  // second row and squeeze the three columns.
  return (
    <ShellContext.Provider value={{ openPalette: () => setPalette(true), theme, setTheme }}>
      <InPlaceProvider>
        {/* The top bar across the window (f-top-bar), then the rail and the page. */}
        <div className="flex h-full flex-col">
          <TopBar place={place} onSearch={() => setPalette(true)} />
          <div className="grid min-h-0 flex-1 grid-cols-[var(--rail-width)_minmax(0,1fr)]" style={{ "--rail-width": railWidth } as React.CSSProperties}>
            <Rail place={place} collapsed={rail.value} onCollapse={rail.set} />
            <Outlet />
          </div>
        </div>
      </InPlaceProvider>
      <CommandPalette open={palette} onOpenChange={setPalette} onTheme={setTheme} onCopyLink={() => void copyLink()} />
      <Toaster position="bottom-center" theme={theme} />
      <QuitGuard />
      {/* "Ask first" (D199): the calls waiting for your answer, opened from the toast, the rail or a notification. */}
      <Approvals />
      {/* Cut-off text anywhere shows in full on hover (f-hovercard). */}
      <CutTextHovercard />
      {/* A workspace that brought preferences this app lacks asks once which to use (D149). */}
      <PrefsSourcePrompt />
    </ShellContext.Provider>
  );
}
