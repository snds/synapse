// Which workspace is open, the others on this device, and switching between them (the briefs'
// Y-01, "Workspace menu"). The sidebar's switcher, its menu, the page head's popover and the
// status line all read this one state, so "Opening // {name}" and a failed switch say the same
// thing wherever they show.
import { createContext, useCallback, useContext, useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { formatNavCount } from "@unicron/ui";
import { laterWhy, useWorkspaces } from "@/components/settings/store";
import { workspaceName, type WorkspaceInfo } from "@/lib/connections";
import { overviewQuery, sampleOnly } from "@/lib/engine";
import { useNavCounts } from "@/shared/hooks";

export type WorkspaceSwitch = {
  /** The workspace being opened, by name, while the service works. */
  opening: string | null;
  /** The last switch that failed: which workspace, and the service's words. Cleared by the next try. */
  failed: { path: string; name: string; words: string } | null;
  /** Why switching can't be asked for here yet, or nothing when it can. */
  why: string | undefined;
  open: (w: WorkspaceInfo) => Promise<boolean>;
};

const SwitchContext = createContext<WorkspaceSwitch | null>(null);

/** Holds the switch for the shell's parts. One per Shell. */
export function WorkspaceSwitchProvider({ children }: { children: React.ReactNode }) {
  const queries = useQueryClient();
  const [opening, setOpening] = useState<string | null>(null);
  const [failed, setFailed] = useState<WorkspaceSwitch["failed"]>(null);
  const why = laterWhy("Switching workspaces");
  const open = useCallback(
    async (w: WorkspaceInfo) => {
      // A disabled row never calls this; a stray call changes nothing.
      if (why || w.open) return false;
      setFailed(null);
      setOpening(w.name);
      try {
        // The service can't open another workspace yet (`why` above), so only the browser's sample answers this.
        await sampleOnly<WorkspaceInfo[]>("workspace_open", { path: w.path });
        await Promise.all([
          queries.invalidateQueries({ queryKey: ["workspaces"] }),
          queries.invalidateQueries({ queryKey: overviewQuery.queryKey }),
        ]);
        return true;
      } catch (e) {
        // Nothing was opened: the workspace on screen is still the open one.
        setFailed({ path: w.path, name: w.name, words: e instanceof Error ? e.message : String(e) });
        return false;
      } finally {
        setOpening(null);
      }
    },
    [queries, why],
  );
  const value = useMemo(() => ({ opening, failed, why, open }), [opening, failed, why, open]);
  return <SwitchContext.Provider value={value}>{children}</SwitchContext.Provider>;
}

export function useWorkspaceSwitch(): WorkspaceSwitch {
  const s = useContext(SwitchContext);
  if (!s) throw new Error("useWorkspaceSwitch is only for parts inside the Shell");
  return s;
}

/** The workspaces as the switcher and its menu show them. */
export function useWorkspaceList() {
  const list = useWorkspaces();
  const overview = useQuery(overviewQuery);
  const { counts } = useNavCounts();
  const all = list.data ?? [];
  const at = all.findIndex((w) => w.open);
  const path = all[at]?.path ?? overview.data?.workspace ?? "";
  /** The open workspace's name: the list's, else the folder's, else nothing while it is first read. */
  const name = all[at]?.name ?? (path ? workspaceName(path) : "");
  // "Workspace // 01 of 03" from the list; with one workspace, or before the list is read, the word alone.
  const overline = all.length > 1 && at >= 0 ? `Workspace // ${formatNavCount(at + 1)} of ${formatNavCount(all.length)}` : "Workspace";
  return { all, name, path, overline, imports: counts.imports };
}
