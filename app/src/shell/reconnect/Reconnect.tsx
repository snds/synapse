// Reconnect: a service an agent needs is signed out (see lib/reconnect.ts). The dialog asks once;
// Reconnect starts the sign-in, which opens the service's page in the default browser, and the
// dialog follows it until it's done. "Not now" puts it off; the tray and Settings → Access still
// offer it, and its notification opens it again.
import { useEffect, useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Icon, Spinner, toast } from "@unicron/ui";
import { approvalsQuery, RECONNECT_OPEN_EVENT } from "@/lib/approvals";
import { identities, identitiesStateQuery } from "@/lib/identities";
import { needKey, nextNeed, reconnectWords } from "@/lib/reconnect";

const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export function Reconnect() {
  const qc = useQueryClient();
  const view = useQuery(approvalsQuery);
  const [putOff, setPutOff] = useState<ReadonlySet<string>>(new Set());
  const need = useMemo(() => nextNeed(view.data?.signins, putOff), [view.data, putOff]);
  // A click on the notification brings back a need put off.
  useEffect(() => {
    if (!IN_APP) return;
    const off = listen(RECONNECT_OPEN_EVENT, () => setPutOff(new Set()));
    return () => void off.then((f) => f());
  }, []);
  const state = useQuery({ ...identitiesStateQuery, enabled: !!need });
  const attempt = state.data?.identities.find((i) => i.id === need?.identity)?.attempt ?? null;
  const connect = useMutation({
    mutationFn: (id: string) => identities.connect(id),
    onSettled: () => qc.invalidateQueries({ queryKey: identitiesStateQuery.queryKey }),
  });
  const waiting = connect.isPending || attempt?.state === "browser" || attempt?.state === "code";
  // Done: the access process takes the need off its list; say so once.
  useEffect(() => {
    if (need && attempt?.state === "done") toast.success(`${reconnectWords(need).title.replace("Reconnect ", "")} is connected again`);
  }, [attempt?.state, need]);
  if (!need) return null;
  const words = reconnectWords(need);
  const notNow = () => setPutOff((s) => new Set(s).add(needKey(need)));
  return (
    <Dialog open onOpenChange={(open) => !open && notNow()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{words.title}</DialogTitle>
          <DialogDescription>{words.body}</DialogDescription>
        </DialogHeader>
        {attempt?.state === "browser" && (
          <p role="status" className="flex items-center gap-1.5 text-sm text-muted-foreground">
            <Spinner /> Finish signing in in your browser. If it didn't open, <a className="underline" href={attempt.url} target="_blank" rel="noreferrer">open the sign-in page</a>.
          </p>
        )}
        {attempt?.state === "code" && (
          <p role="status" className="flex flex-wrap items-center gap-1.5 text-sm">
            Type <span className="rounded bg-accent px-1.5 py-0.5 font-mono tracking-wider">{attempt.code}</span> at
            <a className="font-mono underline" href={attempt.page} target="_blank" rel="noreferrer">{attempt.page}</a>
          </p>
        )}
        {attempt?.state === "failed" && (
          <p role="alert" className="flex items-start gap-1.5 text-sm text-message-warning-ink"><Icon name="warning" /> Not connected: {attempt.reason}</p>
        )}
        <DialogFooter>
          <Button variant="ghost" onClick={notNow}>Not now</Button>
          <Button autoFocus disabled={waiting} onClick={() => connect.mutate(need.identity)}>
            {waiting ? <Spinner /> : <Icon name="launch" />} {attempt?.state === "failed" ? "Try again" : "Reconnect"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
