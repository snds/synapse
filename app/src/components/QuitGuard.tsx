import { useEffect, useRef, useState } from "react";
import { counted } from "@/lib/remedy";
import { useQueryClient } from "@tanstack/react-query";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@unicron/ui";
import { agentFixJobsQuery, api, IN_APP, type AgentFixJob } from "@/lib/engine";
import { runningJob } from "@/components/Remedies";

/**
 * Closing the window while Claude is fixing (D192). The run lives in the background service, so
 * closing never cuts it off; this only makes sure you know: keep it going and close, stop it after
 * the files being fixed now, or stay. Each finished file is kept either way.
 */
export function QuitGuard() {
  const queries = useQueryClient();
  const [asking, setAsking] = useState<AgentFixJob | null>(null);
  const allow = useRef(false);
  useEffect(() => {
    if (!IN_APP) return;
    let unlisten: (() => void) | undefined;
    void getCurrentWindow()
      .onCloseRequested(async (e) => {
        if (allow.current) return;
        const jobs = await queries.fetchQuery(agentFixJobsQuery).catch(() => [] as AgentFixJob[]);
        const job = runningJob(jobs);
        if (!job) return;
        e.preventDefault();
        setAsking(job);
      })
      .then((u) => (unlisten = u));
    return () => unlisten?.();
  }, [queries]);
  if (!asking) return null;
  const close = async (stop: boolean) => {
    if (stop) await api("agent_fix_stop", { id: asking.id }).catch(() => {});
    allow.current = true;
    await getCurrentWindow().destroy();
  };
  const done = asking.results.length;
  return (
    <Dialog open onOpenChange={(next) => !next && setAsking(null)}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Claude is still fixing</DialogTitle>
          <DialogDescription>
            {done} of {counted(asking.files, "file")} done. Closing doesn't lose anything: the fixes keep going in the background, and every finished file is kept.
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={() => setAsking(null)}>Cancel</Button>
          <Button variant="outline" onClick={() => void close(true)}>Stop after these files</Button>
          <Button onClick={() => void close(false)}>Keep fixing and close</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
