import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import {
  Badge, Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Field, FieldDescription, FieldLabel, Icon, Input,
  Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle, NativeSelect, NativeSelectOption, Spinner,
} from "@unicron/ui";
import { useState } from "react";
import { toast } from "sonner";
import { api, toolJobsQuery } from "@/lib/engine";
import { parseDoctor, pinState, type DoctorLine, type SetupStatus } from "@/lib/setup";
import { busy, lastRun, type ToolJob } from "@/lib/tools";

const DOCTOR = { tool: "workspace-doctor", run: "check" } as const;
const LINE_ICON = { failed: "error", missing: "error", drift: "warning", note: "info", repaired: "build", info: "check" } as const;

function Group({ title, note, children }: { title: string; note?: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="type-group-title">{title}</h2>
      {note && <p className="text-xs text-muted-foreground">{note}</p>}
      {children}
    </section>
  );
}

type Open = { name: string; action?: "install" | "uninstall"; arg?: string };

/**
 * Workspace setup (D146): the installers, live and on their own. Status is read without running
 * anything; the doctor's read-only check runs through Health's tool runner; an installer runs in
 * a terminal window you read and approve, never from here and never from an agent's shell.
 */
export function SetupSection() {
  const queries = useQueryClient();
  const setup = useQuery({ queryKey: ["setup"], queryFn: () => api<SetupStatus>("setup"), refetchInterval: 60_000 });
  const jobs = useQuery(toolJobsQuery);
  const [name, setName] = useState("");
  const [arg, setArg] = useState("");
  const check = useMutation({
    mutationFn: () => api<ToolJob>("tool_run", { ...DOCTOR }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: ["tool_jobs"] }),
    onError: (e) => toast.error(String(e)),
  });
  const open = useMutation({
    mutationFn: (o: Open) => api<string>("setup_open", { name: o.name, action: o.action ?? "install", arg: o.arg ?? null }),
    onSuccess: (command) => toast.success(`Opened a terminal for ${command}. Read each change there before you answer.`),
    onError: (e) => toast.error(String(e)),
  });
  if (setup.isPending) return <div className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading this device's setup…</div>;
  if (setup.isError) return <p className="text-sm text-destructive">{String(setup.error)}</p>;
  const s = setup.data;
  if (!s.declared) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="icon"><Icon name="build" /></EmptyMedia>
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
  const chosen = name || s.installers[0] || "";
  return (
    <>
      <p className="text-sm text-muted-foreground">
        The workspace's installers set up hooks, rules and identities on this device. {brand.name} shows where they stand and opens each one in a
        terminal window, where it shows every change and asks you first. It never answers for you.
      </p>

      <Group title="Pinned rules" note={s.last_scheduled ? `The scheduled doctor last ran ${new Date(s.last_scheduled).toLocaleString()}.` : undefined}>
        <Item variant="outline" size="sm">
          <ItemMedia variant="icon"><Icon name={pin.tone === "ok" ? "check_circle" : pin.tone === "warn" ? "warning" : "info"} /></ItemMedia>
          <ItemContent>
            <ItemTitle>{pin.text}</ItemTitle>
            <ItemDescription>
              <span className="font-mono">pinned {s.pin.pinned?.slice(0, 7) ?? "none"} · checkout {s.pin.checkout?.slice(0, 7) ?? "?"} · main {s.pin.main?.slice(0, 7) ?? "?"}</span>
            </ItemDescription>
          </ItemContent>
          {pin.tone !== "ok" && s.installers.includes("pin") && (
            <ItemActions><Button variant="outline" disabled={open.isPending} onClick={() => open.mutate({ name: "pin" })}><Icon name="terminal" /> Pin in Terminal</Button></ItemActions>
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
          <ItemActions><Button variant="outline" disabled={!!running} onClick={() => check.mutate()}><Icon name="refresh" /> Check now</Button></ItemActions>
        </Item>
        {problems.length > 0 && (
          <ItemGroup>
            {problems.map((l, n) => (
              <Item role="listitem" key={n} variant="outline" size="sm">
                <ItemMedia variant="icon"><Icon name={LINE_ICON[l.level]} tone={l.level === "failed" || l.level === "missing" ? "destructive" : undefined} /></ItemMedia>
                <ItemContent><p className="text-sm break-words">{l.text}</p></ItemContent>
                {l.installer && s.installers.includes(l.installer.name) && (
                  <ItemActions>
                    <Button variant="outline" disabled={open.isPending} onClick={() => open.mutate(l.installer!)}>
                      <Icon name="terminal" /> {l.installer.action === "uninstall" ? "Uninstall" : "Install"} {l.installer.name}
                    </Button>
                  </ItemActions>
                )}
              </Item>
            ))}
          </ItemGroup>
        )}
      </Group>

      <Group title="Run an installer" note="Each runs on its own, in a new Terminal window, outside any agent's session.">
        <form
          className="flex flex-col gap-3 rounded-lg border bg-card p-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (chosen) open.mutate({ name: chosen, arg: arg.trim() || undefined });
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
            <Button type="submit" disabled={!chosen || open.isPending}><Icon name="terminal" /> Open in Terminal</Button>
            <FieldDescription>
              <Badge variant="outline">{`--install-${chosen}${arg.trim() ? `=${arg.trim()}` : ""}`}</Badge>
            </FieldDescription>
          </div>
        </form>
      </Group>
    </>
  );
}
