// The desktop's title row (the briefs' Y-01 and Y-04; Unicron 2.0's TitleRow): where you are at its
// start, what is running now beside it, and at its end the place's own fact. Never the needs-you look: what waits on you is the
// needs-you block's (cross-app decisions 1).
import { useMemo } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRouterState } from "@tanstack/react-router";
import { Badge, Button, StatusItem, TitleRow, useAppFrame, Tooltip, TooltipContent, TooltipTrigger, toast } from "@unicron/ui";
import { useTitleBar } from "@/components/TitleBar";
import { agentFixJobsQuery, api, overviewQuery, SOURCE } from "@/lib/engine";
import { SETTINGS_SECTIONS, settingsSection } from "@/lib/settings";
import { HEALTH_TOOLS } from "@/lib/tools";
import { worstCase } from "@/mock/worst";
import { useLive, useNavCounts } from "@/shared/hooks";
import { useShellActions, useShellParts } from "./actions";
import { crumbs, placeOf } from "./nav";
import { statusWords } from "./status";
import { useWorkspaceList, useWorkspaceSwitch } from "./workspaces";

const toolLabel = (tool: string, run: string) => HEALTH_TOOLS.find((t) => t.tool === tool && t.run === run)?.label;

/** A moment as the status line writes it: the clock, to the minute (`15:37`). */
const clock = (at: number) => new Date(at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

export function StatusLine() {
  const queries = useQueryClient();
  const location = useRouterState({ select: (s) => s.location });
  const overview = useQuery(overviewQuery);
  const live = useLive();
  const nav = useNavCounts();
  const sw = useWorkspaceSwitch();
  const { name } = useWorkspaceList();
  const { fact, collapsed, setCollapsed } = useShellParts();
  const { checkAgain } = useShellActions();
  const ownTitleBar = useTitleBar();
  // At medium width the sidebar is always its rail, which carries its own way to open the drawer.
  const frame = useAppFrame();
  const search = location.search as Record<string, unknown>;
  const place = placeOf(location.pathname);

  const trail = useMemo(() => {
    const section = settingsSection(search.section, search.details);
    return crumbs(location.pathname, search, {
      workspace: name || undefined,
      section: SETTINGS_SECTIONS.flatMap((g) => g.items).find((i) => i.id === section)?.label,
      agent: nav.agents.find((a) => a.id === search.app)?.label,
    });
    // The search object is rebuilt on every navigation; its values are what matter.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [location.pathname, JSON.stringify(search), name, nav.agents]);

  const words = statusWords({
    opening: sw.opening,
    live,
    place,
    checked: overview.dataUpdatedAt ? clock(overview.dataUpdatedAt) : undefined,
    toolLabel,
  });
  const stop = (id: string) =>
    void api("agent_fix_stop", { id })
      .then(() => queries.invalidateQueries({ queryKey: agentFixJobsQuery.queryKey }))
      .catch((e) => toast.error(`Couldn't stop it: ${e instanceof Error ? e.message : String(e)}`));

  // The 2.0 title row shows two steps (the approved redesign: "Personal / Checks"): where you are, under its parent.
  const here = trail[trail.length - 1];
  const parent = trail.length > 1 ? trail[trail.length - 2] : undefined;
  const running = words.find((w) => w.kind === "live");
  const shown = fact ?? words.find((w) => w.kind !== "live")?.text;
  const again = !fact && words.some((w) => w.kind === "fact" && w.again);

  return (
    <TitleRow
      current={here?.label ?? ""}
      parent={parent ? { label: parent.label, href: parent.href } : undefined}
      // The web and Windows draw no window buttons over the sidebar, so its toggle lives here.
      sidebarToggle={ownTitleBar || frame.layout !== "expanded" ? undefined : { label: collapsed ? "Show sidebar" : "Hide sidebar", onClick: () => setCollapsed(!collapsed), pressed: !collapsed }}
      status={
        <>
          {running?.kind === "live" && (
            <StatusItem
              tone="live"
              mark="square"
              text={running.text}
              progress={running.progress}
              action={running.stop ? { label: "Stop", onClick: () => stop(running.stop!) } : undefined}
              announce={running.announce}
            />
          )}
          {SOURCE === "sample" && (
            <Tooltip>
              {/* In the tab order, so the tooltip's sentence can be reached without a pointer. */}
              <TooltipTrigger render={<Badge tabIndex={0} />}>{worstCase() ? "Worst-case sample" : "Sample"}</TooltipTrigger>
              <TooltipContent>Sample data: the engine doesn't provide this yet</TooltipContent>
            </Tooltip>
          )}
        </>
      }
      actions={
        shown ? (
          <span className="flex items-center gap-3">
            <span className="type-caption text-text-secondary">{shown}</span>
            {again && (
              <Button variant="secondary" onClick={checkAgain}>
                Check again
              </Button>
            )}
          </span>
        ) : undefined
      }
      // On macOS this row is the window's title bar: press anywhere on it that isn't a control to move the window.
      data-tauri-drag-region={ownTitleBar ? "deep" : undefined}
    />
  );
}
