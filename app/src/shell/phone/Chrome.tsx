// The phone's floating chrome (the briefs' Y-02), and the short screen's (a phone on its side),
// from Unicron's frame parts. The frame places every part and runs the scrolled form, the scroll
// edges and the short screen's trailing column; this file says what the rows hold:
//
//   a tab's root, Search    the lockup and Settings; search, the tab bar, create
//   Checks, Projects,       a back button; search, the tab bar with Overview active, create
//   History
//   any other screen        a back button and the screen's own actions (shared/phone-actions.ts);
//                           the bottom row holds only those, and is left out when there are none
//
// The status strip shows on every one of them.
import { useCallback, useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { AppFrameBottomRow, AppFrameTopRow, AppLockup, FloatButton, TabBar, TabBarItem, TopBar } from "@unicron/ui";
import brand from "@brand/brand.json";
import { approvalsQuery } from "@/lib/approvals";
import { useNavCounts } from "@/shared/hooks";
import { useShownPhoneActions } from "@/shared/phone-actions";
import { hrefTo } from "../nav";
import { QuickCreate } from "./QuickCreate";
import { Strip } from "./Strip";
import { nextTrail, phoneScreen, TABS, type ScreenParams, type Tab } from "./tabs";

/** The columns the frame scrolls on a phone: the one on show is the page's scroller. */
const SCROLLERS = "main [data-slot=app-frame-column], main [data-slot=app-frame-list], main [data-slot=app-frame-detail]";

/** The addresses this page has shown, oldest first: kept here so it outlives the chrome (a turn of the phone redraws it). */
let trail: string[] = [];

/** Whether a screen is behind the one on show, so Back can return to it as it was. */
function useSomethingBehind(): boolean {
  const href = useRouterState({ select: (s) => s.location.href });
  const [behind, setBehind] = useState(false);
  useEffect(() => {
    trail = nextTrail(trail, href);
    setBehind(trail.length > 1);
  }, [href]);
  return behind;
}

export function PhoneChrome() {
  const path = useRouterState({ select: (s) => s.location.pathname });
  const params = useRouterState({ select: (s) => s.location.search as ScreenParams });
  const screen = phoneScreen(path, params);
  const actions = useShownPhoneActions();
  const nav = useNavCounts();
  const navigate = useNavigate();
  const behind = useSomethingBehind();
  const queries = useQueryClient();

  // Back returns to where the screen was pushed from, with that list's place and filters as they
  // were; a screen the app was opened on has nothing behind it, so it goes to its parent.
  const back = () => (behind ? window.history.back() : void navigate({ to: screen.back as never }));

  /** A second tap on the active tab (cross-app decisions 8): its root, the top, and a fresh read. */
  const reselect = useCallback(
    (tab: string) => {
      const root = TABS.find((t) => t.id === (tab as Tab))?.root ?? "/";
      void navigate({ to: root as never, search: {} as never });
      for (const el of document.querySelectorAll<HTMLElement>(SCROLLERS)) el.scrollTo({ top: 0 });
      // Everything on show is read again; what waits for your answer is pushed, never re-read.
      void queries.invalidateQueries({ refetchType: "active", predicate: (q) => q.queryKey[0] !== approvalsQuery.queryKey[0] });
    },
    [navigate, queries],
  );

  const pushed = screen.kind === "pushed";
  return (
    <>
      {screen.kind === "root" || screen.kind === "search" ? (
        <AppFrameTopRow
          lockup={<AppLockup name={brand.name} />}
          actions={
            <FloatButton
              label="Settings"
              icon="user--avatar"
              size="l"
              // With a build ready, the way into Settings carries the mark and lands on About (decisions 3).
              mark={nav.update ? { square: true, label: "a new build is ready" } : undefined}
              onClick={() => void navigate(nav.update ? { to: "/settings", search: { section: "about" } } : { to: "/settings" })}
            />
          }
        />
      ) : (
        <AppFrameTopRow>
          <TopBar onBack={back} actions={actions?.top} />
        </AppFrameTopRow>
      )}

      <Strip />

      {pushed ? (
        (actions?.start || actions?.end) && <AppFrameBottomRow variant="detail" start={actions.start} end={actions.end} />
      ) : (
        <AppFrameBottomRow
          start={
            <FloatButton
              label="Search"
              icon="search"
              size="l"
              current={screen.kind === "search" ? "page" : undefined}
              onClick={() => void navigate({ to: "/search" })}
            />
          }
          tabs={
            <TabBar label="Sections" navigation="links" value={screen.tab ?? undefined} onReselect={reselect}>
              {TABS.map((t) => (
                <TabBarItem key={t.id} value={t.id} icon={t.icon} label={t.label} href={hrefTo(t.root)} />
              ))}
            </TabBar>
          }
          end={<QuickCreate tab={screen.tab} />}
        />
      )}
    </>
  );
}
