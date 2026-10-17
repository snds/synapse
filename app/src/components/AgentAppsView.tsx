import { useQuery } from "@tanstack/react-query";
import { Badge, Button, Icon, cn } from "@unicron/ui";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { useState } from "react";
import { Page, SampleTag } from "@/components/Page";
import type { AgentApp } from "@/generated/AgentApp";
import { api, SOURCE } from "@/lib/engine";

function size(l: AgentApp["locations"][number]): string {
  if (!l.exists) return "Not here";
  if (l.dir) return `Folder, ${l.entries ?? 0} ${l.entries === 1 ? "entry" : "entries"}`;
  return `${(l.bytes ?? 0).toLocaleString()} bytes`;
}

function AppDetail({ app }: { app: AgentApp }) {
  const version = app.detect.find((d) => d.version)?.version;
  return (
    <div className="flex flex-col gap-5 p-4">
      <div>
        <p className="text-base font-semibold">{app.label}</p>
        <p className="text-xs text-muted-foreground">{app.detected ? `Found here${version ? `, version ${version}` : ""}` : "Not found here"}</p>
      </div>
      <section className="flex flex-col gap-1.5">
        <p className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">How it's found</p>
        <ul className="flex flex-col gap-1 text-sm">
          {app.detect.map((d, i) => (
            <li key={i} className="flex items-center gap-2">
              <span className={d.found ? "text-success-text" : "text-muted-foreground"}>
                <Icon name={d.found ? "check_circle" : d.found === null ? "do_not_disturb_on" : "cancel"} />
              </span>
              <span className="text-muted-foreground">{d.kind}</span>
              <span className="truncate font-mono text-xs">{d.value}</span>
              <span className="sr-only">{d.found ? "found" : d.found === null ? "not checked" : "not found"}</span>
            </li>
          ))}
        </ul>
      </section>
      <section className="flex flex-col gap-1.5">
        <p className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">What it reads</p>
        <ul className="flex flex-col gap-2 text-sm">
          {app.locations.map((l) => (
            <li key={l.path} className="flex flex-col">
              <span className="font-mono text-xs break-all">{l.path}</span>
              <span className={cn("text-xs", l.over_limit ? "text-warning-text" : "text-muted-foreground")}>
                {l.level} · {l.accepts.join(", ") || "settings"} · {size(l)}
                {l.over_limit && " · over its size limit"}
              </span>
            </li>
          ))}
        </ul>
      </section>
      <p className="text-xs text-muted-foreground">Read-only: nothing here is changed. Placing rules and skills comes with the Surface installer in Stage 3.</p>
    </div>
  );
}

/** Agent apps (item 13): what's installed here and what each one reads, from the surface catalog. */
export function AgentAppsView() {
  const { app } = useSearch({ from: "/apps" });
  const navigate = useNavigate({ from: "/apps" });
  const [endpoints, setEndpoints] = useState(false);
  const apps = useQuery({ queryKey: ["agent_apps", endpoints], queryFn: () => api<AgentApp[]>("agent_apps", { endpoints }), staleTime: 60_000 });
  const list = apps.data ?? [];
  const found = list.filter((a) => a.detected);
  const missing = list.filter((a) => !a.detected);
  const selected = list.find((a) => a.id === app) ?? found[0];
  const row = (a: AgentApp) => (
    <li key={a.id} role="option" aria-selected={selected?.id === a.id}>
      <button
        type="button"
        onClick={() => navigate({ search: { app: a.id }, replace: true })}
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
    <Page place="apps" inspectorLabel="Agent app" inspector={selected && <AppDetail app={selected} />}>
      <div className="flex items-center gap-2 border-b px-6 py-2.5 text-xs text-muted-foreground">
        <span className="tabular-nums">{found.length}</span> of <span className="tabular-nums">{list.length}</span> apps found here
        <div className="flex-1" />
        {SOURCE === "sample" && <SampleTag />}
        <Button size="sm" variant="outline" disabled={endpoints || apps.isFetching} onClick={() => setEndpoints(true)}>
          <Icon name="lan" /> Check local model ports
        </Button>
      </div>
      <div className="flex flex-col gap-5 p-6">
        <section aria-label="Found here">
          <h2 className="pb-1.5 text-[13px] font-semibold">Found here</h2>
          <ul className="divide-y rounded-lg border bg-card" role="listbox" aria-label="Apps found here">{found.map(row)}</ul>
        </section>
        <section aria-label="Not found here">
          <h2 className="flex items-center gap-2 pb-1.5 text-[13px] font-semibold">
            Not found here <Badge variant="outline">{missing.length}</Badge>
          </h2>
          <ul className="divide-y rounded-lg border bg-card" role="listbox" aria-label="Apps not found here">{missing.map(row)}</ul>
        </section>
      </div>
    </Page>
  );
}
