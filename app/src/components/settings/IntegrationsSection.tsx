import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Badge, Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Field, FieldLabel, Icon, Input, Item, ItemContent,
  ItemDescription, ItemGroup, ItemTitle, NativeSelect, NativeSelectOption, Spinner,
} from "@unicron/ui";
import { useState } from "react";
import { toast } from "@unicron/ui";
import { CopyBlock } from "@/components/CopyBlock";
import { Group, SettingsPage } from "@/components/settings/Controls";
import { policyMessage } from "@/lib/access-screens";
import { api } from "@/lib/engine";
import {
  changeProblem, externalsOf, pinWords, planLines, rowWhat,
  type Change, type External, type ExternalPlan, type Integrations, type IntegrationRow,
} from "@/lib/integrations";
import { classLabel } from "@/lib/workspace-class";

const STATUS: Record<IntegrationRow["status"], string> = { ok: "Working", problem: "Needs a fix", unchecked: "Not checked yet" };

/** One MCP server or CLI: what it is, the account it uses, its status and the gateway's tool policy. */
function Row({ r }: { r: IntegrationRow }) {
  return (
    <Item role="listitem" variant="outline" size="sm">
      <ItemContent>
        <ItemTitle>
          <span className="font-mono">{r.name}</span>
          <Badge variant="outline">{STATUS[r.status]}</Badge>
        </ItemTitle>
        <ItemDescription>
          {rowWhat(r)} · as {r.identity}{r.account ? ` (${r.account})` : ""}
        </ItemDescription>
        {r.status_detail && <p className="type-support text-message-warning-ink">{r.status_detail}</p>}
        {r.tool_policy.length > 0 && <p className="type-meta text-muted-foreground">{r.tool_policy.join(" · ")}</p>}
        {r.kind === "mcp" && (
          <p className="type-meta text-muted-foreground">
            {r.placed_in.length ? `In: ${r.placed_in.join(", ")}` : "Not placed in any agent app yet: Settings → Agent apps."}
          </p>
        )}
      </ItemContent>
    </Item>
  );
}

/** The review of one change: the manager's plan and pin, then Apply with exactly that plan. */
function Review({ change, plan, onDone, onCancel }: { change: Change; plan: ExternalPlan; onDone: () => void; onCancel: () => void }) {
  const apply = useMutation({
    mutationFn: () => api<ExternalPlan>("externals_apply", { ...change, plan_sha256: plan.plan_sha256 }),
    onSuccess: (r) => {
      if (r.ok) {
        toast.success(`${change.id}: done.`);
        onDone();
      } else toast.error(`Not applied: ${r.error ?? "the manager refused"}`);
    },
    onError: (e) => toast.error(`Not applied: ${String(e)}`),
  });
  const lines = planLines(plan);
  return (
    <div className="flex flex-col gap-2 rounded-md bg-accent/40 p-3">
      {plan.ok ? (
        <>
          <p className="type-body-strong">What {change.action} {change.id} would do</p>
          {plan.pin && <p className="type-support">Pin: <span className="font-mono">{pinWords(plan.pin)}</span></p>}
          {lines.length ? (
            <ul className="flex flex-col gap-0.5">{lines.map((l) => <li key={l} className="font-mono type-meta break-all">{l}</li>)}</ul>
          ) : (
            <p className="type-support text-muted-foreground">Nothing to change.</p>
          )}
          {(plan.warnings ?? []).map((w) => <p key={w} className="type-support text-message-warning-ink">{w}</p>)}
          <p className="type-meta text-muted-foreground">Apply makes exactly these changes, with this pin. If anything changed since this review, it's refused and you review again.</p>
        </>
      ) : (
        <p className="type-support text-message-warning-ink">Refused: {plan.error ?? "the manager said no"}</p>
      )}
      <div className="flex gap-2">
        <Button variant="outline" onClick={onCancel}>Cancel</Button>
        <Button disabled={!plan.ok || !plan.plan_sha256 || lines.length === 0 || apply.isPending} onClick={() => apply.mutate()}>
          {apply.isPending ? <Spinner /> : <Icon name="checkmark" />} Apply
        </Button>
      </div>
    </div>
  );
}

/** Add an external from an npm name or a git URL. */
function AddForm({ onPlan }: { onPlan: (c: Change) => void }) {
  const [source, setSource] = useState<"npm" | "git">("npm");
  const [id, setId] = useState("");
  const [what, setWhat] = useState("");
  const [purpose, setPurpose] = useState("");
  const change: Change = { action: "add", id: id.trim(), purpose: purpose.trim() || undefined, [source]: what.trim() };
  const problem = id || what ? changeProblem(change) : null;
  return (
    <div className="flex flex-col gap-3">
      <div className="grid grid-cols-[8rem_1fr] gap-3">
        <Field>
          <FieldLabel htmlFor="ext-source">From</FieldLabel>
          <NativeSelect id="ext-source" value={source} onChange={(e) => setSource(e.target.value as "npm" | "git")}>
            <NativeSelectOption value="npm">npm</NativeSelectOption>
            <NativeSelectOption value="git">git URL</NativeSelectOption>
          </NativeSelect>
        </Field>
        <Field>
          <FieldLabel htmlFor="ext-what">{source === "npm" ? "Package, optionally @version" : "https URL"}</FieldLabel>
          <Input id="ext-what" value={what} onChange={(e) => setWhat(e.target.value)} placeholder={source === "npm" ? "@scope/package@1.2.3" : "https://github.com/owner/repo"} />
        </Field>
      </div>
      <div className="grid grid-cols-[12rem_1fr] gap-3">
        <Field>
          <FieldLabel htmlFor="ext-id">Its id here</FieldLabel>
          <Input id="ext-id" value={id} onChange={(e) => setId(e.target.value)} placeholder="rea" />
        </Field>
        <Field>
          <FieldLabel htmlFor="ext-purpose">What it's for</FieldLabel>
          <Input id="ext-purpose" value={purpose} onChange={(e) => setPurpose(e.target.value)} />
        </Field>
      </div>
      {problem && <p className="type-support text-message-warning-ink">{problem}</p>}
      <div>
        <Button variant="outline" disabled={!id || !what || !!problem} onClick={() => onPlan(change)}>
          <Icon name="view" /> Review the change…
        </Button>
      </div>
    </div>
  );
}

/** One external, with update, roll back and remove (with a reason), each reviewed first. */
function ExternalRow({ e, onPlan }: { e: External; onPlan: (c: Change) => void }) {
  const [removing, setRemoving] = useState(false);
  const [reason, setReason] = useState("");
  const [to, setTo] = useState("");
  return (
    <Item role="listitem" variant="outline" size="sm">
      <ItemContent>
        <ItemTitle>
          <span className="font-mono">{e.id}</span>
          {e.kind && <Badge variant="outline">{e.kind}</Badge>}
          {e.state && e.state !== "ok" && <Badge variant="outline">{e.state === "missing" ? "Not on this device" : "Not the pinned version"}</Badge>}
        </ItemTitle>
        <ItemDescription>Pinned {pinWords(e.pinned)} · here {pinWords(e.installed)}</ItemDescription>
        <div className="flex flex-wrap items-end gap-2 pt-1">
          <div className="w-40">
            <Input aria-label={`Update ${e.id} to`} value={to} onChange={(x) => setTo(x.target.value)} placeholder="latest" />
          </div>
          <Button variant="outline" onClick={() => onPlan({ action: "update", id: e.id, to: to.trim() || undefined })}>Update…</Button>
          <Button variant="ghost" onClick={() => onPlan({ action: "rollback", id: e.id })}>Roll back…</Button>
          {e.state === "missing" && <Button variant="ghost" onClick={() => onPlan({ action: "install", id: e.id })}>Install here…</Button>}
          <Button variant="ghost" onClick={() => setRemoving(!removing)}>Remove…</Button>
        </div>
        {removing && (
          <div className="flex flex-wrap items-end gap-2 pt-1">
            <div className="min-w-64 flex-1">
              <Input aria-label={`Why ${e.id} is removed`} value={reason} onChange={(x) => setReason(x.target.value)} placeholder="Why it's removed (kept with it)" />
            </div>
            <Button variant="outline" disabled={!reason.trim()} onClick={() => onPlan({ action: "remove", id: e.id, reason: reason.trim() })}>Review removal…</Button>
          </div>
        )}
      </ItemContent>
    </Item>
  );
}

/** Externals (D108): run by the workspace's own manager, only while you trust it (D206). */
function Externals({ data }: { data: Integrations["externals"] }) {
  const queries = useQueryClient();
  const [review, setReview] = useState<{ change: Change; plan: ExternalPlan } | null>(null);
  const plan = useMutation({
    mutationFn: (c: Change) => api<ExternalPlan>("externals_plan", c).then((p) => ({ change: c, plan: p })),
    onSuccess: setReview,
    onError: (e) => toast.error(`Couldn't plan it: ${String(e)}`),
  });
  if (!data.present)
    return <p className="type-support text-muted-foreground">This workspace has no externals manager (09-tools/externals.py), so there's nothing to manage here.</p>;
  if (!data.trusted)
    return (
      <div className="flex flex-col gap-2">
        <p className="type-support">
          The workspace's externals manager runs only once you trust it at its current version, since it fetches and installs other people's code. Trust it in your own
          terminal:
        </p>
        <CopyBlock text={data.trust} className="px-3 py-2 pr-10 type-meta text-foreground" />
      </div>
    );
  const list = externalsOf(data);
  return (
    <div className="flex flex-col gap-3">
      {data.list?.error && <p className="type-support text-message-warning-ink">The manager said: {data.list.error}</p>}
      {list.length === 0 ? (
        <p className="type-support text-muted-foreground">No externals yet.</p>
      ) : (
        <ItemGroup>{list.map((e) => <ExternalRow key={e.id} e={e} onPlan={(c) => plan.mutate(c)} />)}</ItemGroup>
      )}
      {plan.isPending && <span className="flex items-center gap-2 type-support text-muted-foreground"><Spinner /> Asking the manager for its plan…</span>}
      {review && (
        <Review
          change={review.change}
          plan={review.plan}
          onCancel={() => setReview(null)}
          onDone={() => {
            setReview(null);
            void queries.invalidateQueries({ queryKey: ["integrations"] });
          }}
        />
      )}
      {!review && <AddForm onPlan={(c) => plan.mutate(c)} />}
    </div>
  );
}

/**
 * Integrations (Stage 4, item 16; D113): one list per class of every MCP server and CLI, the
 * account each uses, whether it's working and the gateway's tool policy; then the workspace's
 * externals. Employer connections show only on a device that allows them.
 */
export function IntegrationsSection() {
  const q = useQuery({ queryKey: ["integrations"], queryFn: () => api<Integrations>("integrations"), staleTime: 30_000 });
  const d = q.data;
  const missing = d && policyMessage(d.access.policy);
  return (
    <SettingsPage
      title="Integrations"
      description="Every MCP server and CLI your agents reach your accounts through, with the account each uses and what the gateway lets agents do. No token is ever shown here."
    >
      {q.isLoading && <span className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading…</span>}
      {q.error && <p className="text-sm text-danger-text">Couldn't read it: {String(q.error)}</p>}
      {d && missing && (
        <Empty>
          <EmptyHeader>
            <EmptyMedia variant="icon"><Icon name="plug" /></EmptyMedia>
            <EmptyTitle>{missing.title}</EmptyTitle>
            <EmptyDescription>{missing.body}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      )}
      {d?.access.personas.map((p) => (
        <Group key={p.class} title={`${classLabel(p.class)} workspaces`} description={`${p.rows.length} ${p.rows.length === 1 ? "connection" : "connections"}`}>
          <ItemGroup>{p.rows.map((r) => <Row key={`${r.kind}:${r.name}:${r.identity}`} r={r} />)}</ItemGroup>
        </Group>
      ))}
      {d && d.access.not_on_this_device.length > 0 && (
        <p className="type-support text-muted-foreground">
          {d.access.not_on_this_device.map(classLabel).join(", ")} connections aren't on this device: they show only where your policy allows them.
        </p>
      )}
      {d && (
        <Group title="Externals" description="Other people's MCP servers, CLIs and skill packs this workspace uses, pinned exactly. Each change is reviewed first, then applied as you saw it.">
          <Externals data={d.externals} />
        </Group>
      )}
    </SettingsPage>
  );
}
