import { useQuery } from "@tanstack/react-query";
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
          <SheetSection title="What changes here">
            <p className="text-sm text-muted-foreground">Nothing: this is read-only. Placing rules and skills in each app comes with the Surface installer in Stage 3.</p>
          </SheetSection>
        </>
      )}
    </DetailSheet>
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
