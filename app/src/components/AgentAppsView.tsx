import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import { Badge, Button, Icon, cn } from "@unicron/ui";
import { useState } from "react";
import { DetailSheet, MoreList, SheetSection } from "@/components/DetailSheet";
import { SampleTag } from "@/components/Page";
import type { AgentApp } from "@/generated/AgentApp";
import { api, SOURCE } from "@/lib/engine";

function size(l: AgentApp["locations"][number]): string {
  if (!l.exists) return "Not here";
  if (l.dir) return `Folder, ${l.entries ?? 0} ${l.entries === 1 ? "entry" : "entries"}`;
  return `${(l.bytes ?? 0).toLocaleString()} bytes`;
}

/** One agent app (F2): whether it's here, how it's found, and every place it reads. */
function AppDetails({ app, onClose }: { app?: AgentApp; onClose: () => void }) {
  const version = app?.detect.find((d) => d.version)?.version;
  const here = app?.locations.filter((l) => l.exists) ?? [];
  const over = app?.locations.filter((l) => l.over_limit) ?? [];
  return (
    <DetailSheet
      open={!!app}
      onClose={onClose}
      kind="Agent app"
      title={app?.label}
      description={app && (app.detected ? `Found here${version ? `, version ${version}` : ""}` : "Not found here")}
    >
      {app && (
        <>
          <SheetSection title="What it reads" count={app.locations.length} defaultOpen>
            {over.length > 0 && (
              <p className="flex items-start gap-2 rounded-md bg-warning-surface px-3 py-2 text-sm text-warning-text">
                <Icon name="warning" /> {over.length} {over.length === 1 ? "place is" : "places are"} over the app's size limit, so it may not read all of it.
              </p>
            )}
            <MoreList
              items={app.locations}
              render={(l) => (
                <div className="flex flex-col">
                  <span className="font-mono text-xs break-all">{l.path}</span>
                  <span className={cn("text-xs", l.over_limit ? "text-warning-text" : "text-muted-foreground")}>
                    {l.level} · {l.accepts.join(", ") || "settings"} · {size(l)}
                    {l.over_limit && " · over its size limit"}
                  </span>
                </div>
              )}
            />
            <p className="text-xs text-muted-foreground">
              <span className="tabular-nums">{here.length}</span> of <span className="tabular-nums">{app.locations.length}</span> exist on this device.
            </p>
          </SheetSection>
          <SheetSection title="How it's found" count={app.detect.length}>
            <ul className="flex flex-col gap-1.5 text-sm">
              {app.detect.map((d, i) => (
                <li key={i} className="flex items-start gap-2">
                  <span className={d.found ? "text-success-text" : "text-muted-foreground"}>
                    <Icon name={d.found ? "check_circle" : d.found === null ? "do_not_disturb_on" : "cancel"} />
                  </span>
                  <span className="text-muted-foreground">{d.kind}</span>
                  <span className="min-w-0 flex-1 font-mono text-xs break-all">{d.value}</span>
                  <span className="sr-only">{d.found ? "found" : d.found === null ? "not checked" : "not found"}</span>
                </li>
              ))}
            </ul>
          </SheetSection>
          <SheetSection title="Connect this workspace" defaultOpen>
            <Connect app={app} />
          </SheetSection>
        </>
      )}
    </DetailSheet>
  );
}

type Planned = { path: string; mode: "marked-block" | "generated-file"; content: string[]; shown: string; exists: boolean };
type InstallPlan = { surface: string; label: string; writes: Planned[]; skipped: { path: string; why: string }[] };
type Reach = { path: string; state: "in place" | "changed" | "missing" };
type Records = Record<string, { records: { path: string; mode: string; written_at: string }[]; reach: Reach[] }>;

/**
 * The Surface installer (Stage 3 item 12): the workspace pointed to from where this app reads.
 * You see every change first; your own lines are never edited, and Disconnect puts each file back.
 */
function Connect({ app }: { app: AgentApp }) {
  const queries = useQueryClient();
  const records = useQuery({ queryKey: ["surface_records", app.id], queryFn: () => api<Records>("surface_records", { surface: app.id }) });
  const [plan, setPlan] = useState<InstallPlan | null>(null);
  const review = useMutation({
    mutationFn: () => api<InstallPlan>("surface_plan", { surface: app.id }),
    onSuccess: setPlan,
    onError: (e) => toast.error(`Couldn't plan it: ${String(e)}`),
  });
  const install = useMutation({
    mutationFn: () => api("surface_install", { surface: app.id, reviewed: plan?.writes.map((w) => w.path) ?? [] }),
    onSuccess: () => {
      setPlan(null);
      void queries.invalidateQueries({ queryKey: ["surface_records", app.id] });
      toast(`${app.label} now points to this workspace.`);
    },
    onError: (e) => toast.error(`Nothing written: ${String(e)}`),
  });
  const remove = useMutation({
    mutationFn: () => api<{ restored: string[]; unblocked: string[]; deleted: string[]; kept: { path: string; why: string }[] }>("surface_uninstall", { surface: app.id }),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["surface_records", app.id] });
      const back = r.restored.length + r.unblocked.length + r.deleted.length;
      toast(`Disconnected: ${back} ${back === 1 ? "file" : "files"} put back${r.kept.length ? `; ${r.kept.length} left, changed since` : ""}.`);
    },
    onError: (e) => toast.error(`Not disconnected: ${String(e)}`),
  });
  const mine = records.data?.[app.id];
  if (mine && mine.records.length > 0)
    return (
      <>
        <p className="text-sm">Connected: {mine.records.length} {mine.records.length === 1 ? "place points" : "places point"} here.</p>
        <ul className="flex flex-col gap-1">
          {mine.reach.map((r) => (
            <li key={r.path} className="flex flex-col">
              <span className="font-mono text-xs break-all">{r.path}</span>
              <span className={cn("text-xs", r.state === "in place" ? "text-muted-foreground" : "text-warning-text")}>{r.state}</span>
            </li>
          ))}
        </ul>
        <div>
          <Button variant="outline" disabled={remove.isPending} onClick={() => remove.mutate()}>
            <Icon name="link_off" /> Disconnect
          </Button>
        </div>
      </>
    );
  if (!plan)
    return (
      <>
        <p className="text-sm text-muted-foreground">
          Adds a short block to the end of each file {app.label} reads its rules from, pointing to this workspace. Your own lines are never edited, and Disconnect puts
          every file back as it was.
        </p>
        <div>
          <Button variant="outline" disabled={!app.detected || review.isPending} onClick={() => review.mutate()}>
            <Icon name="visibility" /> Review the change…
          </Button>
        </div>
      </>
    );
  return (
    <>
      {plan.writes.length === 0 ? (
        <p className="text-sm">Nothing to write: it's all in place, or this app has nowhere it can be written.</p>
      ) : (
        <ul className="flex flex-col gap-3">
          {plan.writes.map((w) => (
            <li key={w.path} className="flex flex-col gap-1">
              <span className="font-mono text-xs break-all">{w.path}</span>
              <span className="text-xs text-muted-foreground">
                {w.mode === "marked-block" ? (w.exists ? "This block goes at the end of your file:" : "A new file with this block:") : "A new file:"}
              </span>
              <pre className="selectable overflow-x-auto rounded-md bg-muted px-3 py-2 font-mono text-[11px] whitespace-pre-wrap">{w.shown}</pre>
            </li>
          ))}
        </ul>
      )}
      {plan.skipped.length > 0 && (
        <details className="text-xs">
          <summary className="cursor-pointer text-muted-foreground">Not written ({plan.skipped.length})</summary>
          <ul className="mt-1 flex flex-col gap-1">
            {plan.skipped.map((k) => (
              <li key={k.path}>
                <span className="font-mono break-all">{k.path}</span> <span className="text-muted-foreground">· {k.why}</span>
              </li>
            ))}
          </ul>
        </details>
      )}
      <div className="flex gap-2">
        <Button variant="outline" onClick={() => setPlan(null)}>Cancel</Button>
        <Button disabled={plan.writes.length === 0 || install.isPending} onClick={() => install.mutate()}>
          <Icon name="link" /> Connect
        </Button>
      </div>
    </>
  );
}

/**
 * Agent apps (item 13), a section of Settings (F4): what's installed here and what each one
 * reads, from the surface catalog.
 */
export function AgentAppsSection({ app, onApp }: { app?: string; onApp: (id?: string) => void }) {
  const [endpoints, setEndpoints] = useState(false);
  const apps = useQuery({ queryKey: ["agent_apps", endpoints], queryFn: () => api<AgentApp[]>("agent_apps", { endpoints }), staleTime: 60_000 });
  const list = apps.data ?? [];
  const found = list.filter((a) => a.detected);
  const missing = list.filter((a) => !a.detected);
  const selected = list.find((a) => a.id === app);
  const row = (a: AgentApp) => (
    <li key={a.id}>
      <button
        type="button"
        aria-current={selected?.id === a.id ? "true" : undefined}
        onClick={() => onApp(a.id)}
        className={cn(
          "grid w-full grid-cols-[1fr_auto] items-center gap-3 px-4 py-2 text-left outline-none focus-visible:bg-accent",
          selected?.id === a.id ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
        )}
      >
        <span className="truncate text-sm">{a.label}</span>
        <span className="text-xs text-muted-foreground tabular-nums">
          {a.locations.filter((l) => l.exists).length} of {a.locations.length} places
        </span>
      </button>
    </li>
  );
  return (
    <>
      <AppDetails app={selected} onClose={() => onApp(undefined)} />
      <div className="flex items-center gap-2 text-xs text-muted-foreground">
        <span className="tabular-nums">{found.length}</span> of <span className="tabular-nums">{list.length}</span> apps found here
        <div className="flex-1" />
        {SOURCE === "sample" && <SampleTag />}
        <Button variant="outline" disabled={endpoints || apps.isFetching} onClick={() => setEndpoints(true)}>
          <Icon name="lan" /> Check local model ports
        </Button>
      </div>
      <div className="flex flex-col gap-5">
        <section aria-label="Found here">
          <h2 className="pb-1.5 text-[13px] font-semibold">Found here</h2>
          <ul className="divide-y rounded-lg border bg-card" aria-label="Apps found here">{found.map(row)}</ul>
        </section>
        <section aria-label="Not found here">
          <h2 className="flex items-center gap-2 pb-1.5 text-[13px] font-semibold">
            Not found here <Badge variant="outline">{missing.length}</Badge>
          </h2>
          <ul className="divide-y rounded-lg border bg-card" aria-label="Apps not found here">{missing.map(row)}</ul>
        </section>
      </div>
    </>
  );
}
