// First run (the briefs' Y-35): "Connect your agents.", the one step the service allows today, in
// the focus frame (no sidebar, no tab bar, the lockup at the top of the 432 column, one primary).
// It shows once per device, after the first good read of a workspace, when agent apps are found
// and none has this app's entries; the device remembers the answer (`onboarding.agents`). While
// first run has one step it shows no folio. "Connect" shows every change first, in one review.
import { useState } from "react";
import { useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import { AdaptiveDialog, AppFramePageHead, Button, CodeBlock, EmptyState, ListRow, SectionHeader, Skeleton, ToggleRow, toast } from "@unicron/ui";
import { usePrefs } from "@/components/settings/store";
import { ConnectAgentDialog } from "@/components/ConnectAgentDialog";
import type { AgentApp } from "@/generated/AgentApp";
import type { BridgeKind } from "@/generated/BridgeKind";
import { api } from "@/lib/engine";
import { counted } from "@/lib/remedy";
import { signsIn } from "@/lib/signin";
import { ONBOARDING_KEY } from "./first-run";

type Planned = { path: string; mode: string; exists: boolean; shown: string };
type InstallPlan = { surface: string; label: string; writes: Planned[]; skipped: { path: string; why: string }[] };

const appsQuery = { queryKey: ["agent_apps", false], queryFn: () => api<AgentApp[]>("agent_apps", { endpoints: false }), staleTime: 60_000 };

export function FirstRunView() {
  const navigate = useNavigate();
  const queries = useQueryClient();
  const apps = useQuery(appsQuery);
  const { ctx, setPref } = usePrefs();
  const [keep, setKeep] = useState(false);
  const [reviewing, setReviewing] = useState(false);
  // Sign in to one app, so it can write suggestions with its own model (D274, SY-96 to SY-99, SY-105).
  const [signingIn, setSigningIn] = useState<BridgeKind | null>(null);
  const found = (apps.data ?? []).filter((a) => a.detected);
  /** Remembered on this device, whichever way the step ends; then the app opens on Overview. */
  const finish = () => {
    setPref({ key: ONBOARDING_KEY, scope: { kind: "device", id: ctx.device }, value: "done" });
    void navigate({ to: "/" });
  };
  const connect = useMutation({
    mutationFn: async (plans: InstallPlan[]) => {
      for (const p of plans) if (p.writes.length) await api("surface_install", { surface: p.surface, reviewed: p.writes.map((w) => w.path) });
      if (keep) await api("agent_tools_keep", { on: true });
      return plans.filter((p) => p.writes.length).length;
    },
    onSuccess: (n) => {
      void queries.invalidateQueries({ queryKey: ["agent_entries"] });
      setReviewing(false);
      toast(`Connected ${counted(n, "app")}`);
      finish();
    },
  });

  return (
    <div className="flex flex-col gap-8">
      <AppFramePageHead title="Connect your agents." />
      {apps.isPending ? (
        <Skeleton variant="row" />
      ) : apps.isError ? (
        <EmptyState tone="critical" overline="Agents // not read" title="Couldn't look for agent apps." body={String(apps.error)} actionLabel="Try again" onAction={() => void apps.refetch()} />
      ) : found.length === 0 ? (
        <EmptyState overline="Agents // 000" title="No agent apps on this computer." body="Agents holds the same step for when you install one." actionLabel="Continue" onAction={finish} />
      ) : (
        <>
          <p className="type-body text-text-secondary">{brand.name} found these on this computer. Connecting lets each one read this workspace's rules and skills.</p>
          <ul aria-label="Agent apps found" className="flex flex-col">
            {found.map((a) => {
              const reads = a.locations.filter((l) => l.accepts.includes("rules")).length;
              const kind = signsIn(a.id);
              return (
                <ListRow
                  key={a.id}
                  render={<li />}
                  title={a.label}
                  meta={`A block in ${counted(reads, "rules file")}`}
                  metaStyle="label"
                  action={kind ? <Button variant="secondary" onClick={() => setSigningIn(kind)}>Sign in</Button> : undefined}
                />
              );
            })}
          </ul>
          <ToggleRow
            label="Keep them connected"
            description={`${brand.name} then writes its entries into new apps by itself, every 5 minutes. Turn it off any time in Settings › Agent tools and costs.`}
            checked={keep}
            onCheckedChange={setKeep}
          />
          <div className="flex flex-col gap-3">
            <Button block onClick={() => setReviewing(true)}>Connect {counted(found.length, "app")}</Button>
            <Button block variant="ghost" onClick={finish}>Not now</Button>
          </div>
          {signingIn && <ConnectAgentDialog kind={signingIn} open onOpenChange={(o) => !o && setSigningIn(null)} />}
          <ConnectReview open={reviewing} onOpenChange={setReviewing} apps={found} busy={connect.isPending} failed={connect.error ? String(connect.error) : ""} onConnect={(plans) => connect.mutate(plans)} />
        </>
      )}
    </div>
  );
}

/** Every change Connect makes, per app, before anything is written (Y-28's review, for all of them). */
function ConnectReview({ open, onOpenChange, apps, busy, failed, onConnect }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  apps: AgentApp[];
  busy: boolean;
  failed: string;
  onConnect: (plans: InstallPlan[]) => void;
}) {
  const plans = useQueries({
    queries: apps.map((a) => ({ queryKey: ["surface_plan", a.id], queryFn: () => api<InstallPlan>("surface_plan", { surface: a.id }), enabled: open, staleTime: 0 })),
  });
  const ready = plans.every((p) => p.data);
  const writes = plans.reduce((n, p) => n + (p.data?.writes.length ?? 0), 0);
  return (
    <AdaptiveDialog
      open={open}
      onOpenChange={onOpenChange}
      size="viewer"
      height="full"
      overline={`Connect // ${counted(apps.length, "app")}`}
      title="What connecting changes"
      description="A short block goes at the end of each file the app reads its rules from, pointing to this workspace. Your own lines are never edited, and Disconnect puts every file back."
      footer={
        <>
          <Button variant="secondary" onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button loading={busy} disabled={!ready || writes === 0} disabledReason={ready && writes === 0 ? "Nothing to write: it's all in place." : undefined} onClick={() => onConnect(plans.map((p) => p.data!))}>
            Connect
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-8">
        {plans.map((p, n) => (
          <section key={apps[n].id} aria-label={apps[n].label} className="flex flex-col gap-3">
            <SectionHeader title={apps[n].label} count={p.data?.writes.length} />
            {p.isPending ? (
              <Skeleton variant="row" />
            ) : p.isError ? (
              <p role="alert" className="type-caption text-critical-text">Couldn't plan it: {String(p.error)}</p>
            ) : p.data!.writes.length === 0 ? (
              <p className="type-body text-text-label">Nothing to write: it's all in place.</p>
            ) : (
              p.data!.writes.map((w) => <CodeBlock key={w.path} label={w.path} code={w.shown} wrap />)
            )}
          </section>
        ))}
        {failed && <p role="alert" className="type-caption text-critical-text">Nothing more was written: {failed}</p>}
      </div>
    </AdaptiveDialog>
  );
}
