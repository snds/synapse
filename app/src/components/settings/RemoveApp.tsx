// Settings › About › Remove (tray design G14): no terminal. The dialog lists what goes in plain
// words, from the service; Remove and quit undoes it all, quits, and the app moves itself to the
// Trash. The workspace's files are never touched, and its history is kept unless unticked.
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { Button, Checkbox, Dialog, DialogBody, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Icon } from "@unicron/ui";
import brand from "@brand/brand.json";
import { Group } from "@/components/settings/Controls";
import { api, IN_APP } from "@/lib/engine";

type Line = { title: string; detail: string };

const words = (e: unknown) => (e instanceof Error ? e.message : String(e));

function RemoveDialog({ close }: { close: () => void }) {
  const plan = useQuery({ queryKey: ["remove_plan"], queryFn: () => api<{ lines: Line[] }>("remove_plan"), retry: false });
  const [keep, setKeep] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const remove = () => {
    setBusy(true);
    setError(null);
    invoke("remove_and_quit", { keepData: keep }).catch((e) => {
      setError(words(e));
      setBusy(false);
    });
  };
  return (
    <Dialog open onOpenChange={(open) => !open && !busy && close()} closeOnOutsideClick={false}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Remove {brand.name}?</DialogTitle>
          <DialogDescription>Your workspace files are never deleted.</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {plan.error ? (
            <p role="alert" className="text-sm text-danger-text">Couldn't read what it added: {words(plan.error)}</p>
          ) : (
            <ul className="flex flex-col gap-2.5 text-sm" aria-label="What goes">
              {(plan.data?.lines ?? []).map((l) => (
                <li key={l.title} className="flex items-start gap-2.5">
                  <Icon name="subtract--alt" tone="muted" />
                  <span className="flex flex-col">
                    {l.title}
                    {l.detail && <span className="text-xs text-muted-foreground">{l.detail}</span>}
                  </span>
                </li>
              ))}
            </ul>
          )}
          <label className="flex items-center gap-2.5 text-sm text-muted-foreground">
            <Checkbox checked={keep} onCheckedChange={(on) => setKeep(on === true)} disabled={busy} />
            Keep my workspace’s history and findings
          </label>
          {error && <p role="alert" className="text-sm text-danger-text">{error}</p>}
        </DialogBody>
        <DialogFooter>
          <Button variant="outline" onClick={close} disabled={busy}>Cancel</Button>
          <Button variant="destructive" onClick={remove} loading={busy} disabled={!plan.data}>Remove and quit</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** The last card on About: only in the app, which can remove itself. */
export function RemoveApp() {
  const [open, setOpen] = useState(false);
  if (!IN_APP) return null;
  return (
    <Group>
      <div className="flex items-center gap-3 p-4">
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="text-sm font-medium text-danger-text">Remove {brand.name}</span>
          <span className="text-xs text-muted-foreground">Takes out everything it added, then removes itself</span>
        </span>
        <Button variant="outline" onClick={() => setOpen(true)}>Remove…</Button>
      </div>
      {open && <RemoveDialog close={() => setOpen(false)} />}
    </Group>
  );
}
