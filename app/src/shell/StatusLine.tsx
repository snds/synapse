// The desktop's top line (the briefs' Y-01 and Y-04): where you are at its start, and at its end
// what is running now, then the place's own fact. Never yellow: what waits on you is the
// needs-you block's (cross-app decisions 1).
import { useMemo } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useRouterState } from "@tanstack/react-router";
import { AppFrameStatusLine, Badge, StatusItem, Tooltip, TooltipContent, TooltipTrigger, toast } from "@unicron/ui";
import { useTitleBar } from "@/components/TitleBar";
import { agentFixJobsQuery, api, overviewQuery, SOURCE } from "@/lib/engine";
import { SETTINGS_SECTIONS, settingsSection } from "@/lib/settings";
import { HEALTH_TOOLS } from "@/lib/tools";
import { worstCase } from "@/mock/worst";
import { useLive, useNavCounts } from "@/shared/hooks";
import { useShellActions, useShellParts } from "./actions";
import { ChatButton } from "./chat/ChatPanel";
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
  const { fact } = useShellParts();
  const { checkAgain } = useShellActions();
  const ownTitleBar = useTitleBar();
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

  return (
    <AppFrameStatusLine
      crumbs={trail}
      badge={
        SOURCE === "sample" ? (
          <Tooltip>
            {/* In the tab order, so the tooltip's sentence can be reached without a pointer. */}
            <TooltipTrigger render={<Badge tabIndex={0} />}>{worstCase() ? "Worst-case sample" : "Sample"}</TooltipTrigger>
            <TooltipContent>Sample data: the engine doesn't provide this yet</TooltipContent>
          </Tooltip>
        ) : undefined
      }
      // On macOS this row is the window's title bar: press anywhere on it that isn't a control to move the window.
      data-tauri-drag-region={ownTitleBar ? "deep" : undefined}
    >
      {words.map((w) =>
        w.kind === "live" ? (
          <StatusItem
            key="live"
            tone="live"
            mark="square"
            text={w.text}
            progress={w.progress}
            action={w.stop ? { label: "Stop", onClick: () => stop(w.stop!) } : undefined}
            announce={w.announce}
          />
        ) : fact ? (
          <StatusItem key="fact" text={fact} />
        ) : w.again ? (
          // The fact, and beside it the plain action that makes it new: its words are what it does.
          <StatusItem key="fact" text={w.text} action={{ label: "Check again", onClick: checkAgain }} />
        ) : (
          <StatusItem key="fact" text={w.text} />
        ),
      )}
      {/* A place's own fact shows even before the workspace has been read once. */}
      {fact && !words.some((w) => w.kind === "fact") && <StatusItem key="fact" text={fact} />}
      {/* The chat's way in, last on the line, as the design's top bar draws it: the panel takes no column while it is closed. */}
      <ChatButton />
    </AppFrameStatusLine>
  );
}
