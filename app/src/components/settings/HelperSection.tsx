import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Badge, Button, ConfirmDialog, Switch, toast } from "@unicron/ui";
import { useState } from "react";
import { Group, Row, ScopeMenu, SettingsPage } from "@/components/settings/Controls";
import { usePref } from "@/components/settings/store";
import { api } from "@/lib/engine";
import { helperWords, type HelperView } from "@/lib/helper";
import { ANY_SCOPE } from "@/lib/prefs";

/** The other app that shares the helper (D2). A product name, not this app's brand. */
const OTHER = "Warpcore";

/**
 * Settings › Helper model (tray design G6, approved 2026-11-28). The small model on this computer
 * that background jobs use when wording or judgment makes a result better. It stays until it's
 * removed here. Who does each job is fixed: mechanical first, the helper next, an agent last.
 */
export function HelperSection() {
  const queries = useQueryClient();
  const q = useQuery({
    queryKey: ["helper"],
    queryFn: () => api<HelperView>("helper"),
    // While it downloads, the bar moves; otherwise a minute is plenty.
    refetchInterval: (query) => (query.state.data?.status === "downloading" ? 2_000 : 60_000),
  });
  const set = (v: HelperView) => queries.setQueryData(["helper"], v);
  const fail = (e: unknown) => toast(e instanceof Error ? e.message : "That didn't work");
  const download = useMutation({ mutationFn: () => api<HelperView>("helper_download"), onSuccess: set, onError: fail });
  const remove = useMutation({ mutationFn: () => api<HelperView>("helper_remove"), onSuccess: (v) => { set(v); toast("Helper removed"); }, onError: fail });
  // Repair: a fresh copy. Removing then downloading checks the file again from the start.
  const repair = useMutation({ mutationFn: async () => { await api("helper_remove"); return api<HelperView>("helper_download"); }, onSuccess: set, onError: fail });
  const [removing, setRemoving] = useState(false);
  const h = q.data;
  const w = helperWords(h, OTHER);
  const action = w.action && (
    <Button variant="secondary" disabled={download.isPending} onClick={() => download.mutate()}>
      {w.action === "retry" ? "Try again" : "Download"}
    </Button>
  );
  return (
    <SettingsPage title="Helper model" description="A small model on this computer for background jobs. It never leaves this computer.">
      <Group>
        <Row label="Helper model" description={w.detail} control={w.state ? <Badge variant="outline">{w.state}</Badge> : action} />
      </Group>
      <Group title="Who does each job">
        <Row label="Mechanical first" description="Checks, layout fixes, sign-in dates, file leases" />
        <Row label="Then the helper" description="When wording or judgment makes the result better" />
        <Row label="Then an agent" description="Only with an estimate and your OK" />
      </Group>
      <Group title="When it's unavailable">
        <Fallback prefKey="helper.borrow" on label="Borrow another device's helper" description="When this one isn't running" />
        <Fallback prefKey="helper.cloud" on={false} label="Use a cloud model as a last resort" description="Off unless you turn it on" />
      </Group>
      {h?.down && (
        <Group title="The one notice it ever shows">
          <Row label="The helper hasn't run since yesterday" description="Jobs keep working with plain wording"
            control={<Button disabled={repair.isPending} onClick={() => repair.mutate()}>Repair</Button>} />
        </Group>
      )}
      {h?.status === "ready" && (
        <Group>
          <Row label="Remove the helper" description="Jobs use plain wording until it's downloaded again."
            control={<Button variant="ghost" onClick={() => setRemoving(true)}>Remove</Button>} />
        </Group>
      )}
      <ConfirmDialog
        open={removing}
        onOpenChange={(o) => !o && setRemoving(false)}
        title="Remove the helper?"
        description={h?.shared ? `${OTHER} uses it too. Both fall back to plain wording.` : "Jobs fall back to plain wording."}
        confirmLabel="Remove"
        onConfirm={() => {
          setRemoving(false);
          remove.mutate();
        }}
      />
    </SettingsPage>
  );
}

function Fallback({ prefKey, on, label, description }: { prefKey: string; on: boolean; label: string; description: string }) {
  const pref = usePref<boolean>(prefKey, on, ANY_SCOPE);
  return (
    <Row label={label} description={description}
      control={<Switch aria-label={label} checked={pref.value} onCheckedChange={(v: boolean) => pref.set(v === on ? undefined : v)} />}
      scope={<ScopeMenu label={label} pref={pref as never} format={(v) => (v ? "On" : "Off")} />} />
  );
}
