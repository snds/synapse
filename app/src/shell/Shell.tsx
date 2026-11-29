// The app's shell (the briefs' Y-01 and Y-04) as one tree of Unicron's frame parts. The frame
// picks the layout from the window's width, so nothing here is a media query:
//
//   compact  (under 600)    the phone's floating chrome (phone/Chrome.tsx): top row, status strip,
//                           bottom row; a phone on its side takes the frame's short-screen form
//   medium   (600 to 1023)  the sidebar as its rail, the status line, one content column
//   expanded (1024 and up)  the sidebar, the status line, the content
//
// First run and a service that isn't running draw in the focus frame, with no sidebar.
import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Outlet, useNavigate, useRouterState } from "@tanstack/react-router";
import { AppFrame, AppFrameFocus, AppFrameMain, AppLockup, Toaster, toast, useAppFrame } from "@unicron/ui";
import brand from "@brand/brand.json";
import { CommandPalette } from "@/components/CommandPalette";
import { COPY_FAILED } from "@/components/DetailSheet";
import { CutTextHovercard } from "@/components/Hovercard";
import { InPlaceProvider } from "@/components/InPlace";
import { QuitGuard } from "@/components/QuitGuard";
import { syncWindowTheme } from "@/components/TitleBar";
import { usePref } from "@/components/settings/store";
import { api, overviewQuery } from "@/lib/engine";
import { routingWords, type RoutingRun } from "@/lib/routing";
import { appLink, linkText } from "@/lib/links";
import { ANY_SCOPE } from "@/lib/prefs";
import { KeysList } from "@/places/search/KeysList";
import { Blocked, serviceDown } from "@/places/welcome/blocked";
import { useFirstRun } from "@/places/welcome/useFirstRun";
import { isStart } from "@/places/start/route";
import { PeekHost } from "@/shared/peek/PeekHost";
import { flag } from "@/shared/search-params";
import { ShellActionsContext, ShellPartsContext, type ShellActions, type ShellParts } from "./actions";
import { AskFirst } from "./ask-first/AskFirst";
import { ChatPanel, ChatProvider } from "./chat/ChatPanel";
import { ConfirmDestructive } from "./guard/ConfirmDestructive";
import { AdoptGate } from "@/places/sources/AdoptGate";
import { canCreateSkill } from "@/places/skills/create";
import { NewSkill } from "@/places/skills/NewSkill";
import { useShellKeys } from "./keys";
import { PhoneChrome } from "./phone/Chrome";
import { PrefsQuestion } from "./prefs-question";
import { useRailChoice } from "./rail";
import { Sidebar } from "./Sidebar";
import { StatusLine } from "./StatusLine";
import { WorkspaceSwitchProvider } from "./workspaces";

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
export function useAppTheme(): [Theme, (t: Theme) => void] {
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

/** "Checked 1,204 files, 3 changed": what a read of the workspace did. */
const checkedWords = (seen: number, parsed: number) => `Checked ${seen.toLocaleString()} ${seen === 1 ? "file" : "files"}, ${parsed.toLocaleString()} changed`;

export function Shell() {
  const [palette, setPalette] = useState(false);
  const [keysOpen, setKeysOpen] = useState(false);
  const [drawer, setDrawer] = useState(false);
  const [fact, setFact] = useState<string | null>(null);
  // The chat panel (SY-02, L1.3): docked on the right of every screen, scoped to what it shows.
  const [chat, setChat] = useState(false);
  const [theme, setTheme] = useAppTheme();
  // The sidebar collapsed to its rail (f-sidebar-collapse), remembered like any other preference.
  const rail = useRailChoice();
  const location = useRouterState({ select: (s) => s.location });
  const navigate = useNavigate();
  const overview = useQuery(overviewQuery);
  // The shell the window's width picks: the phone's chrome under 600 px and on a short screen.
  const picked = useAppFrame();
  const medium = picked.layout === "medium";

  // A place's fact belongs to that place: leaving it gives the line back to `Checked // 15:37`.
  useEffect(() => setFact(null), [location.pathname]);
  // The drawer lays over one place; going somewhere closes it.
  useEffect(() => setDrawer(false), [location.pathname, location.searchStr]);

  /**
   * Copy a link to what's on screen (D107; ⌘⇧C, and the command menu). The item on screen has its
   * own Copy link, which knows the web form too, so that one is pressed; otherwise the app link to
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
      toast("Link copied");
    } catch {
      toast.error(COPY_FAILED);
    }
  }, [location]);

  /**
   * The one Health scan (Y-01; "Refresh the index" until 2026-11): re-reads the workspace in place
   * and says what the read did, then runs the routing suite (D134, D276), whose gate failures join
   * the issues as decisions. The read answers first; the suite takes a few seconds more.
   */
  const refetch = overview.refetch;
  const checkAgain = useCallback(async () => {
    const r = await refetch();
    if (r.error) {
      toast.error(`Couldn't read the workspace: ${r.error instanceof Error ? r.error.message : String(r.error)}`);
      return;
    }
    if (r.data) toast(checkedWords(r.data.report.seen, r.data.report.parsed));
    try {
      const run = await api<RoutingRun>("routing_test");
      await refetch();
      const words = routingWords(run);
      if (words) toast(words);
    } catch (e) {
      toast.error(`Couldn't run the routing suite: ${e instanceof Error ? e.message : String(e)}`);
    }
  }, [refetch]);

  const { collapsed, setCollapsed } = rail;
  const actions = useMemo<ShellActions>(
    () => ({
      // At medium width the sidebar is always its rail: the same key opens and closes the drawer.
      collapse: () => (medium ? setDrawer((o) => !o) : setCollapsed(!collapsed)),
      openKeys: () => setKeysOpen(true),
      copyLink: () => void copyLink(),
      checkAgain: () => void checkAgain(),
    }),
    [medium, collapsed, setCollapsed, copyLink, checkAgain],
  );
  const parts = useMemo<ShellParts>(() => ({ collapsed, setCollapsed, drawer, setDrawer, fact, setFact }), [collapsed, setCollapsed, drawer, fact]);

  useShellKeys({
    palette: () => setPalette((o) => !o),
    search: () => void navigate({ to: "/search" }),
    keys: () => setKeysOpen(true),
    settings: () => void navigate({ to: "/settings" }),
    copyLink: () => void copyLink(),
    chat: () => setChat((o) => !o),
  });

  // The service itself is down and there is nothing read to show: no place can work, so no shell is drawn.
  const down = !overview.data && serviceDown(overview.error);
  // First run is a full screen outside the shell, opened once when it is due (Y-35).
  useFirstRun();
  const firstRun = location.pathname === "/welcome";
  // Starting a workspace (L6.6) is a full window of its own: there's no workspace yet to show places for.
  const starting = isStart(location.pathname);

  return (
    <ShellContext.Provider value={{ openPalette: () => setPalette(true), theme, setTheme }}>
      <ShellActionsContext.Provider value={actions}>
        <ShellPartsContext.Provider value={parts}>
          <WorkspaceSwitchProvider>
            <ChatProvider open={chat} setOpen={setChat}>
            <InPlaceProvider>
              {/* Focus (Y-03, rule 5): the list column steps aside while the address says `focus=1`. */}
              <AppFrame focus={!!flag((location.search as Record<string, unknown>).focus)}>
                {starting && !down ? (
                  <Outlet />
                ) : down || firstRun ? (
                  <AppFrameFocus lockup={<AppLockup name={brand.name} />}>
                    {down ? <Blocked error={overview.error} retrying={overview.isFetching} onRetry={() => void overview.refetch()} /> : <Outlet />}
                  </AppFrameFocus>
                ) : (
                  <>
                    {picked.phone ? <PhoneChrome /> : (
                      <>
                        <Sidebar />
                        <StatusLine />
                      </>
                    )}
                    <AppFrameMain>
                      <Outlet />
                      {/* What the address names as `peek=<kind>:<id>` lies over the content, and never moves it (Y-03, rule 4). */}
                      <PeekHost />
                      {/* The chat, the last column: scoped to what's on screen (SY-02, L1.3). */}
                      <ChatPanel />
                    </AppFrameMain>
                  </>
                )}
                {/* Inside the frame, so a toast stands where the frame says: the bottom left of the content. */}
                <Toaster theme={theme} />
              </AppFrame>
            </InPlaceProvider>
            </ChatProvider>
            <CommandPalette open={palette} onOpenChange={setPalette} onTheme={setTheme} onCopyLink={() => void copyLink()} onChat={() => setChat(true)} />
            <KeysList open={keysOpen} onOpenChange={setKeysOpen} />
            <QuitGuard />
            {/* New skill (drawn: Mobile / 07, Desktop / 05), one layer for every way in. */}
            {canCreateSkill && <NewSkill />}
            {/* "Ask first" (D199): the calls waiting for your answer, opened from the needs-you block, the phone's strip or a notification. */}
            <AskFirst />
            {/* SY-05 (L1.6): an agent's destructive tool waits here for your yes. */}
            <ConfirmDestructive />
            {/* SY-26 (L2.4): the adopt gate, opened over whatever started it. */}
            <AdoptGate />
            {/* Cut-off text anywhere shows in full on hover (f-hovercard). */}
            <CutTextHovercard />
            {/* A workspace that brought preferences this app lacks asks once which to use (D149). */}
            <PrefsQuestion />
          </WorkspaceSwitchProvider>
        </ShellPartsContext.Provider>
      </ShellActionsContext.Provider>
    </ShellContext.Provider>
  );
}

/**
 * A place's own fact for the end of the status line, in place of `Checked // 15:37` (Search's
 * `05 results`). It stays while the place is on show and goes when it leaves.
 */
export function usePlaceFact(text: string | null): void {
  const parts = useContext(ShellPartsContext);
  const setFact = parts?.setFact;
  useEffect(() => {
    setFact?.(text);
    return () => setFact?.(null);
  }, [setFact, text]);
}
