import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import {
  Badge, Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Field, FieldDescription, FieldLabel, Icon, Input,
  Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle, NativeSelect, NativeSelectOption, Spinner, Switch,
  useAppFrame,
} from "@unicron/ui";
import { useState } from "react";
import { toast } from "@unicron/ui";
import { DetailSheet, SheetSection } from "@/components/DetailSheet";
import { Diff } from "@/components/Diff";
import { api, parseDiff, toolJobsQuery } from "@/lib/engine";
import {
  orderRequests, parseDoctor, permissionHolds, pinState,
  type DoctorLine, type SetupPermission, type SetupPlan, type SetupRun, type SetupStatus, type SetupTarget,
} from "@/lib/setup";
import { busy, lastRun, type ToolJob } from "@/lib/tools";

const DOCTOR = { tool: "workspace-doctor", run: "check" } as const;
const LINE_ICON = { failed: "warning", missing: "warning", drift: "warning--alt", note: "information", repaired: "tools", info: "checkmark" } as const;
const when = (s: number) => new Date(s * 1000).toLocaleString();
const spec = (t: SetupTarget) => `${t.action === "uninstall" ? "Uninstall" : "Install"} ${t.name}${t.arg ? `=${t.arg}` : ""}`;

function Group({ title, note, children }: { title: string; note?: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="type-group-title">{title}</h2>
      {note && <p className="text-xs text-muted-foreground">{note}</p>}
      {children}
    </section>
  );
}

/**
 * One installer's preview, and your approval of exactly it (D147). The service previews it without
 * writing, you read the diff, and Apply writes a one-use approval for that diff and runs it.
 */
export function Preview({ target, permissions, fingerprint, onClose }: {
  target?: SetupTarget; permissions: SetupPermission[]; fingerprint: string | null; onClose: () => void;
}) {
  const queries = useQueryClient();
  const plan = useQuery({
    queryKey: ["setup_plan", target],
    queryFn: () => api<SetupPlan>("setup_plan", { name: target!.name, arg: target!.arg ?? null, action: target!.action ?? "install" }),
    enabled: !!target,
    staleTime: 0,
    gcTime: 0,
  });
  const refresh = () => void queries.invalidateQueries({ queryKey: ["setup"] });
  const apply = useMutation({
    mutationFn: (p: SetupPlan) =>
      api<SetupRun>("setup_apply", {
        name: target!.name, arg: target!.arg ?? null, action: target!.action ?? "install", plan_sha: p.plan_sha, request: target!.request ?? null,
      }),
    onSuccess: (run) => {
      refresh();
      if (run.ok) {
        toast.success(`${run.label} applied. Each change was backed up first.`);
        onClose();
      } else {
        toast.error(`${run.label} didn't apply: ${run.output.trim().split("\n").at(-1) ?? "see the run"}`);
        void plan.refetch();
      }
    },
    onError: (e) => toast.error(String(e)),
  });
  const permit = useMutation({
    mutationFn: (on: boolean) => api<SetupPermission[]>("setup_permit", { name: target!.name, on }),
    onSuccess: refresh,
    onError: (e) => toast.error(String(e)),
  });
  const p = plan.data;
  const standing = permissions.find((x) => x.installer === target?.name);
  return (
    <DetailSheet
      open={!!target}
      onClose={onClose}
      kind="Installer preview"
      title={target && spec(target)}
      description={p ? (p.changes ? "Nothing has changed yet. This is what Apply would do." : "Already in place: nothing to apply.") : undefined}
      badge={p && <Badge variant="outline">{p.risk === "backed-up" ? "Backed up, undoable" : "Asks every time"}</Badge>}
      wide
      actions={
        <Button disabled={!p?.changes || !p.plan_sha || apply.isPending} onClick={() => p && apply.mutate(p)}>
          {apply.isPending ? <Spinner /> : <Icon name="checkmark" />} Apply
        </Button>
      }
    >
      {plan.isPending && <div className="flex items-center gap-2 p-4 text-sm text-muted-foreground"><Spinner /> Previewing, without writing anything…</div>}
      {plan.isError && <p className="p-4 text-sm text-destructive">{String(plan.error)}</p>}
      {p?.changes && <SheetSection title="Changes" defaultOpen><Diff lines={parseDiff(p.text)} /></SheetSection>}
      {p && p.risk === "backed-up" && (
        <SheetSection title="When an agent asks" defaultOpen>
          <label className="flex items-start gap-3 p-4 text-sm">
            <Switch checked={!!standing && permissionHolds(standing, fingerprint)} disabled={permit.isPending} onCheckedChange={(on: boolean) => permit.mutate(on)} />
            <span>
              Let {target?.name} run on its own when an agent asks for it. {brand.name} still previews each run, applies only that preview, and
              asks again if the installer scripts change.
            </span>
          </label>
        </SheetSection>
      )}
      {p && p.risk === "walls" && (
        <p className="p-4 text-xs text-muted-foreground">This installer shapes identities, credentials, hooks or agent permissions, so it always waits for your click.</p>
      )}
    </DetailSheet>
  );
}

/**
 * Workspace setup (D147): the app is your trigger. Agents only ask; you approve each run here, or
 * let backed-up installers run on their own. Nothing is typed into a terminal.
 */
export function SetupSection() {
  const queries = useQueryClient();
  const setup = useQuery({ queryKey: ["setup"], queryFn: () => api<SetupStatus>("setup"), refetchInterval: 15_000 });
  const jobs = useQuery(toolJobsQuery);
  const [target, setTarget] = useState<SetupTarget>();
  const [name, setName] = useState("");
  const [arg, setArg] = useState("");
  // A phone's column is too narrow for a row's words beside its buttons: the buttons go under the words.
  const below = useAppFrame().phone;
  const refresh = () => void queries.invalidateQueries({ queryKey: ["setup"] });
  const check = useMutation({
    mutationFn: () => api<ToolJob>("tool_run", { ...DOCTOR }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: ["tool_jobs"] }),
    onError: (e) => toast.error(String(e)),
  });
  const dismiss = useMutation({
    mutationFn: (id: string) => api<boolean>("setup_dismiss", { id }),
    onSuccess: refresh,
    onError: (e) => toast.error(String(e)),
  });
  const revoke = useMutation({
    mutationFn: (installer: string) => api<SetupPermission[]>("setup_permit", { name: installer, on: false }),
    onSuccess: refresh,
    onError: (e) => toast.error(String(e)),
  });
  if (setup.isPending) return <div className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading this device's setup…</div>;
  if (setup.isError) return <p className="text-sm text-destructive">{String(setup.error)}</p>;
  const s = setup.data;
  if (!s.declared) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="icon"><Icon name="tools" /></EmptyMedia>
          <EmptyTitle>This workspace has no installers</EmptyTitle>
          <EmptyDescription>{brand.name} looks for its doctor and installers in 00-bootstrap/doctor.</EmptyDescription>
        </EmptyHeader>
      </Empty>
    );
  }
  const pin = pinState(s.pin);
  const last = jobs.data ? lastRun(jobs.data, DOCTOR.tool, DOCTOR.run) : undefined;
  const running = (jobs.data && busy(jobs.data, DOCTOR.tool)) || check.isPending;
  const lines: DoctorLine[] = last?.state === "done" ? parseDoctor(last.stdout) : [];
  const problems = lines.filter((l) => l.level !== "info");
  const requests = orderRequests(s.requests).slice(0, 12);
  const waiting = requests.filter((r) => r.state === "waiting");
  const chosen = name || s.installers[0] || "";
  const preview = (t: SetupTarget) => (s.approvals ? setTarget(t) : toast.error("This workspace's installers can't take approvals from the app yet."));
  const requestActions = (r: (typeof requests)[number]) => (
    <>
      <Button variant="outline" onClick={() => preview({ name: r.installer, arg: r.arg ?? undefined, action: r.action, request: r.id })}><Icon name="view" /> Preview</Button>
      <Button variant="ghost" disabled={dismiss.isPending} onClick={() => dismiss.mutate(r.id)}>Dismiss</Button>
    </>
  );
  const problemAction = (installer: NonNullable<DoctorLine["installer"]>) => (
    <Button variant="outline" onClick={() => preview(installer)}><Icon name="view" /> Preview {installer.name}</Button>
  );
  return (
    <>
      <Preview target={target} permissions={s.permissions} fingerprint={s.fingerprint} onClose={() => setTarget(undefined)} />
      <p className="text-sm text-muted-foreground">
        The workspace's installers set up hooks, rules and identities on this device. Agents can only ask for one. {brand.name} previews it,
        you approve exactly that preview here, and {brand.name} runs it. Installers you trust can also run on their own when an agent asks.
      </p>
      {!s.approvals && (
        <Item variant="outline" size="sm">
          <ItemMedia variant="icon"><Icon name="information" /></ItemMedia>
          <ItemContent>
            <ItemTitle>This workspace's installers don't take approvals from the app yet</ItemTitle>
            <ItemDescription>They need the workspace's app-approval change (D147). Until it merges, status and drift still show here.</ItemDescription>
          </ItemContent>
        </Item>
      )}

      <Group title={`Asked by agents${waiting.length ? ` (${waiting.length} waiting)` : ""}`} note="An agent asks with sy setup request. Nothing runs until you approve it, or a standing permission covers it.">
        {requests.length === 0 ? (
          <p className="text-sm text-muted-foreground">No requests.</p>
        ) : (
          <ItemGroup>
            {requests.map((r) => (
              <Item role="listitem" key={r.id} variant="outline" size="sm">
                <ItemMedia variant="icon"><Icon name={r.state === "waiting" ? "pending" : r.state === "refused" ? "warning" : "checkmark--outline"} tone={r.state === "refused" ? "destructive" : undefined} /></ItemMedia>
                <ItemContent>
                  <ItemTitle>{spec({ name: r.installer, arg: r.arg ?? undefined, action: r.action })} {r.state !== "waiting" && <Badge variant="outline">{r.state}</Badge>}</ItemTitle>
                  <p className="text-sm text-muted-foreground">{r.why}</p>
                  <p className="text-xs text-muted-foreground">{r.from}, {when(r.created)}{r.note && ` · ${r.note}`}</p>
                  {r.state === "waiting" && below && <div className="flex flex-wrap gap-2 pt-2">{requestActions(r)}</div>}
                </ItemContent>
                {r.state === "waiting" && !below && <ItemActions>{requestActions(r)}</ItemActions>}
              </Item>
            ))}
          </ItemGroup>
        )}
      </Group>

      <Group title="Pinned rules" note={s.last_scheduled ? `The scheduled doctor last ran ${new Date(s.last_scheduled).toLocaleString()}.` : undefined}>
        <Item variant="outline" size="sm">
          <ItemMedia variant="icon"><Icon name={pin.tone === "ok" ? "checkmark--outline" : pin.tone === "warn" ? "warning--alt" : "information"} /></ItemMedia>
          <ItemContent>
            <ItemTitle>{pin.text}</ItemTitle>
            <ItemDescription>
              <span className="font-mono">pinned {s.pin.pinned?.slice(0, 7) ?? "none"} · checkout {s.pin.checkout?.slice(0, 7) ?? "?"} · main {s.pin.main?.slice(0, 7) ?? "?"}</span>
            </ItemDescription>
          </ItemContent>
          {pin.tone !== "ok" && s.installers.includes("pin") && (
            <ItemActions><Button variant="outline" onClick={() => preview({ name: "pin" })}><Icon name="view" /> Preview pin</Button></ItemActions>
          )}
        </Item>
      </Group>

      <Group title="Drift" note="The doctor's check: read-only, it compares what's installed here with the workspace's copies.">
        <Item variant="outline" size="sm">
          <ItemMedia variant="icon">{running ? <Spinner /> : <Icon name="stethoscope" />}</ItemMedia>
          <ItemContent>
            <ItemTitle>
              {running ? "Checking…" : !last ? "Not checked yet" : problems.length === 0 ? "No drift found" : `${problems.length} ${problems.length === 1 ? "thing" : "things"} to look at`}
            </ItemTitle>
            {last?.state === "done" && <ItemDescription>Checked {new Date(last.started).toLocaleString()}{last.passed === false && problems.length === 0 ? ", and it failed without naming why: see Health's Tools." : ""}</ItemDescription>}
          </ItemContent>
          <ItemActions><Button variant="outline" disabled={!!running} onClick={() => check.mutate()}><Icon name="renew" /> Check now</Button></ItemActions>
        </Item>
        {problems.length > 0 && (
          <ItemGroup>
            {problems.map((l, n) => (
              <Item role="listitem" key={n} variant="outline" size="sm">
                <ItemMedia variant="icon"><Icon name={LINE_ICON[l.level]} tone={l.level === "failed" || l.level === "missing" ? "destructive" : undefined} /></ItemMedia>
                <ItemContent>
                  <p className="text-sm break-words">{l.text}</p>
                  {l.installer && s.installers.includes(l.installer.name) && below && <div className="flex pt-2">{problemAction(l.installer)}</div>}
                </ItemContent>
                {l.installer && s.installers.includes(l.installer.name) && !below && <ItemActions>{problemAction(l.installer)}</ItemActions>}
              </Item>
            ))}
          </ItemGroup>
        )}
      </Group>

      <Group title="Run an installer">
        <form
          className="flex flex-col gap-3 rounded-lg border bg-card p-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (chosen) preview({ name: chosen, arg: arg.trim() || undefined });
          }}
        >
          <div className="grid grid-cols-[12rem_minmax(0,1fr)] gap-3">
            <Field>
              <FieldLabel htmlFor="setup-installer">Installer</FieldLabel>
              <NativeSelect id="setup-installer" value={chosen} onChange={(e) => setName(e.target.value)}>
                {s.installers.map((n) => <NativeSelectOption key={n} value={n}>{n}</NativeSelectOption>)}
              </NativeSelect>
            </Field>
            <Field>
              <FieldLabel htmlFor="setup-arg">Argument</FieldLabel>
              <Input id="setup-arg" value={arg} onChange={(e) => setArg(e.target.value)} placeholder="Optional, such as codex for shims" />
            </Field>
          </div>
          <div className="flex items-center gap-3">
            <Button type="submit" disabled={!chosen || !s.approvals}><Icon name="view" /> Preview</Button>
            <FieldDescription>A preview writes nothing. You apply it from there.</FieldDescription>
          </div>
        </form>
      </Group>

      <Group title="Running on their own" note="Installers you let run when an agent asks. Each holds only while the installer scripts are the ones you trusted.">
        {s.permissions.length === 0 ? (
          <p className="text-sm text-muted-foreground">None. Turn one on from an installer's preview.</p>
        ) : (
          <ItemGroup>
            {s.permissions.map((p) => (
              <Item role="listitem" key={p.installer} variant="outline" size="sm">
                <ItemMedia variant="icon"><Icon name={permissionHolds(p, s.fingerprint) ? "flash" : "pause--outline"} /></ItemMedia>
                <ItemContent>
                  <ItemTitle>{p.installer} {!permissionHolds(p, s.fingerprint) && <Badge variant="outline">Paused: the scripts changed</Badge>}</ItemTitle>
                  <ItemDescription>Given {when(p.granted)}</ItemDescription>
                </ItemContent>
                <ItemActions><Button variant="ghost" disabled={revoke.isPending} onClick={() => revoke.mutate(p.installer)}>Turn off</Button></ItemActions>
              </Item>
            ))}
          </ItemGroup>
        )}
      </Group>

      {s.runs.length > 0 && (
        <Group title="Recent runs">
          <ItemGroup>
            {s.runs.slice(0, 8).map((r) => (
              <Item role="listitem" key={`${r.at}-${r.label}`} variant="outline" size="sm">
                <ItemMedia variant="icon"><Icon name={r.ok ? "checkmark--outline" : "warning"} tone={r.ok ? undefined : "destructive"} /></ItemMedia>
                <ItemContent>
                  <ItemTitle><span className="font-mono">{r.label}</span></ItemTitle>
                  <ItemDescription>{when(r.at)} · {r.by === "standing" ? "on its own, by your standing permission" : "approved by you"}{!r.ok && ` · exit ${r.exit_code}`}</ItemDescription>
                </ItemContent>
              </Item>
            ))}
          </ItemGroup>
        </Group>
      )}
    </>
  );
}
