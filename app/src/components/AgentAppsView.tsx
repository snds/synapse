import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CopyBlock } from "@/components/CopyBlock";
import { toast } from "@unicron/ui";
import { Button, Icon, Switch, cn } from "@unicron/ui";
import { useState } from "react";
import type { AgentApp } from "@/generated/AgentApp";
import { api } from "@/lib/engine";
import { counted } from "@/lib/remedy";

export function placeSize(l: AgentApp["locations"][number]): string {
  if (!l.exists) return "Not here";
  if (l.dir) return `Folder, ${l.entries ?? 0} ${l.entries === 1 ? "entry" : "entries"}`;
  return `${(l.bytes ?? 0).toLocaleString()} bytes`;
}

/** Synapse's entries in each app's MCP config (item 13): the gateway's and sy-health (D194). */
export type AgentEntries = {
  files: { path: string; apps: string[]; entries: { name: string; state: "in place" | "missing" | "edited" | "old-sy" | "rebuilt-sy" }[]; written_at: string }[];
  health_placed: boolean;
  /** D197: the switch that keeps these entries in every agent app. */
  keep: boolean;
  command: string;
};
export const agentEntriesQuery = { queryKey: ["agent_entries"], queryFn: () => api<AgentEntries>("agent_entries"), staleTime: 30_000 };

export const ENTRY_STATE: Record<AgentEntries["files"][number]["entries"][number]["state"], string> = {
  "in place": "in place",
  missing: "gone from the file",
  edited: "edited since it was placed",
  "old-sy": "runs a sy that isn't there any more",
  "rebuilt-sy": "runs a sy rebuilt since you registered it, so it is refused",
};

/** What each entry does, in a few words. */
export const entryDoes = (name: string) => (name === "sy-health" ? "hands Health's issues to the agent, and its fixes back to be checked" : `${name.replace(/-sy$/, "")}, through the gateway`);

/**
 * Synapse's entries across the agent apps (item 13): each app's MCP config, the entries Synapse
 * placed there and whether they're still as placed. Placing them changes an app's config, so it's
 * a command a person runs in their own terminal, shown whole and ready to copy.
 */
export function EntriesPanel({ labels }: { labels: Map<string, string> }) {
  const q = useQuery(agentEntriesQuery);
  const queries = useQueryClient();
  const d = q.data;
  const keep = useMutation({
    mutationFn: (on: boolean) => api<{ keep: boolean; placed: string[] }>("agent_tools_keep", { on }),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["agent_entries"] });
      if (r.keep) toast.success(r.placed.length ? `Placed in ${counted(r.placed.length, "app config")}; kept from now on.` : "Kept from now on. Everything was already in place.");
    },
    onError: (e) => toast.error(`Not changed: ${String(e)}`),
  });
  const [confirm, setConfirm] = useState(false);
  const remove = useMutation({
    mutationFn: () => api<{ restored: string[]; entries_removed: string[]; deleted: string[]; kept: { path: string; why: string }[] }>("agent_tools_remove"),
    onSuccess: (r) => {
      setConfirm(false);
      void queries.invalidateQueries({ queryKey: ["agent_entries"] });
      const back = r.restored.length + r.entries_removed.length + r.deleted.length;
      toast(`Disconnected: ${counted(back, "file")} put back${r.kept.length ? `; ${r.kept.length} left as they are` : ""}.`);
    },
    onError: (e) => toast.error(`Not disconnected: ${String(e)}`),
  });
  if (!d) return null;
  const drifted = d.files.flatMap((f) => f.entries.filter((e) => e.state !== "in place"));
  return (
    <section aria-label="Entries placed in agent apps" className="flex flex-col gap-2 rounded-lg border bg-card p-4">
      <h2 className="type-group-title">Entries placed in agent apps</h2>
      {/* D197: one switch, once; then new apps and removed entries are taken care of. */}
      <label className="flex items-start gap-3 rounded-md bg-accent/40 p-3">
        <Switch checked={d.keep} disabled={keep.isPending} onCheckedChange={(on: boolean) => keep.mutate(on)} />
        <span className="flex flex-col">
          <span className="type-body-strong">Keep these tools in every agent app</span>
          <span className="type-support text-muted-foreground">
            The gateway's entries and sy-health go into each agent app found here, and back in when an app is new or an entry goes missing. Only these entries change, each
            file is backed up first, and Disconnect all puts every file back.
          </span>
        </span>
      </label>
      {d.files.length === 0 ? (
        <p className="type-support text-muted-foreground">None placed yet. Agent apps reach your accounts through the gateway, and Health through sy-health, once these are in their configs.</p>
      ) : (
        <ul className="flex flex-col gap-2" aria-label="Configs with placed entries">
          {d.files.map((f) => (
            <li key={f.path} className="flex flex-col gap-0.5">
              <span className="type-body-strong">{[...new Set(f.apps.map((a) => labels.get(a) ?? a))].join(", ")}</span>
              <span className="font-mono type-meta break-all text-muted-foreground">{f.path}</span>
              <ul className="flex flex-wrap gap-x-4 gap-y-1">
                {f.entries.map((e) => (
                  <li key={e.name} className={cn("type-support", e.state === "in place" ? "" : "text-message-warning-ink")}>
                    <span className="font-mono">{e.name}</span> · {ENTRY_STATE[e.state]}
                  </li>
                ))}
              </ul>
            </li>
          ))}
        </ul>
      )}
      {!d.keep && (!d.health_placed || drifted.length > 0) && (
        <>
          <p className="type-support">
            {drifted.length > 0
              ? `${drifted.length === 1 ? "One entry has changed since it was placed" : `${drifted.length} entries have changed since they were placed`}. Run this in your own terminal to put ${drifted.length === 1 ? "it" : "them"} back:`
              : "To let agent apps take Health's issues and hand their fixes back to be checked, run this in your own terminal:"}
          </p>
          <CopyBlock text={d.command} className="px-3 py-2 pr-10 type-meta text-foreground" />
          <p className="type-meta text-muted-foreground">It changes only these entries, backs up each file first, and lists what it changed. The same command with --uninstall in place of --apply takes them out again.</p>
        </>
      )}
      {d.files.length > 0 && (
        <div>
          {confirm ? (
            <span className="flex flex-wrap items-center gap-2">
              <span className="type-support">Take every entry out, and turn keeping off?</span>
              <Button variant="destructive" disabled={remove.isPending} onClick={() => remove.mutate()}>Disconnect all</Button>
              <Button variant="ghost" onClick={() => setConfirm(false)}>Cancel</Button>
            </span>
          ) : (
            <Button variant="outline" onClick={() => setConfirm(true)}><Icon name="unlink" /> Disconnect all</Button>
          )}
        </div>
      )}
    </section>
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
export function Connect({ app }: { app: AgentApp }) {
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
              <span className={cn("text-xs", r.state === "in place" ? "text-muted-foreground" : "text-message-warning-ink")}>{r.state}</span>
            </li>
          ))}
        </ul>
        <div>
          <Button variant="outline" disabled={remove.isPending} onClick={() => remove.mutate()}>
            <Icon name="unlink" /> Disconnect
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
            <Icon name="view" /> Review the change…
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
              <CopyBlock text={w.shown} className="px-3 py-2 pr-10 type-meta text-foreground" />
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
