import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  Badge, Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Empty, EmptyDescription, EmptyHeader,
  EmptyMedia, EmptyTitle, Field, FieldDescription, FieldLabel, Icon, Input, Item, ItemActions, ItemContent, ItemDescription, ItemGroup,
  ItemMedia, ItemTitle, NativeSelect, NativeSelectOption, Spinner, Tabs, TabsList, TabsTrigger, ToggleGroup, ToggleGroupItem, cn,
} from "@unicron/ui";
import { useEffect, useRef, useState } from "react";
import { toast } from "@unicron/ui";
import { Group, SettingsPage } from "@/components/settings/Controls";
import {
  policyMessage, programName, providerLabel, STEP_LABEL, WALL_LABEL,
  type ActivityView, type AuditEntry, type Decision, type IdentitiesView, type IdentityRow, type PolicyState, type RulesView, type TestKind,
} from "@/lib/access-screens";
import { api } from "@/lib/engine";
import { approvalsQuery, openApprovals, reachMessage, waitingCount } from "@/lib/approvals";
import {
  connectLabel, identities, identitiesStateQuery, removable, removeText, sshWords, tokenWords, type Attempt, type IdentityState,
} from "@/lib/identities";
import { counted } from "@/lib/remedy";
import { ClockTime } from "@/shared/ClockTime";

type Tab = "identities" | "rules" | "activity";
const TABS: { id: Tab; label: string }[] = [
  { id: "identities", label: "Identities" },
  { id: "rules", label: "Rules" },
  { id: "activity", label: "Activity" },
];

/**
 * Identities and access (Stage 4, item 10): who may act for which repo, the rules that decide it
 * with a tester, and every decision the access process made. Identities can be connected,
 * reconnected and removed on this device (D210); the access process runs each sign-in, so no
 * secret ever reaches this page. The policy is still edited as text and checked with
 * `sy access check`.
 */
export function AccessSection() {
  const { tab: chosen } = useSearch({ from: "/settings" });
  const navigate = useNavigate({ from: "/settings" });
  const tab: Tab = chosen === "rules" || chosen === "activity" ? chosen : "identities";
  return (
    <SettingsPage
      title="Identities and access"
      description="Which account may act for each repo is decided by your rules, never by the agent asking. Connect an identity here and the access process keeps its token; no token is ever shown. Rules are edited as text."
    >
      <Tabs value={tab} onValueChange={(v) => navigate({ search: (prev) => ({ ...prev, tab: v === "identities" ? undefined : String(v) }), replace: true })}>
        <TabsList variant="line">
          {TABS.map((t) => <TabsTrigger key={t.id} value={t.id}>{t.label}</TabsTrigger>)}
        </TabsList>
      </Tabs>
      {tab === "identities" && <IdentitiesTab />}
      {tab === "rules" && <RulesTab />}
      {tab === "activity" && <ActivityTab />}
    </SettingsPage>
  );
}

function Loading({ what }: { what: string }) {
  return <div className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> {what}</div>;
}

function Failed({ error }: { error: unknown }) {
  return <p className="text-sm text-danger-text">Couldn't read it: {String(error)}</p>;
}

/** No policy yet, or one that doesn't read: said plainly, with where to start. */
function NoPolicy({ policy }: { policy: PolicyState }) {
  const m = policyMessage(policy);
  if (!m) return null;
  return (
    <Empty>
      <EmptyHeader>
        <EmptyMedia variant="icon"><Icon name="rule" /></EmptyMedia>
        <EmptyTitle>{m.title}</EmptyTitle>
        <EmptyDescription>{m.body}</EmptyDescription>
      </EmptyHeader>
    </Empty>
  );
}

function classIcon(c: string) {
  return c === "personal" ? "user" : c === "employer" ? "portfolio" : "user--identification";
}

function StatusLine({ i }: { i: IdentityRow }) {
  if (i.status === "problem") {
    return <span className="flex items-start gap-1.5 text-message-warning-ink"><Icon name="warning" /> {i.status_detail}</span>;
  }
  if (i.status === "ok") {
    return <span className="flex items-center gap-1.5 text-positive-text"><Icon name="checkmark--outline" /> Signs in</span>;
  }
  return <span className="flex items-center gap-1.5 text-muted-foreground"><Icon name="radio-button" /> Not checked yet</span>;
}

function IdentitiesTab() {
  const q = useQuery({ queryKey: ["access_identities"], queryFn: () => api<IdentitiesView>("access_identities"), staleTime: 30_000 });
  const here = useQuery(identitiesStateQuery);
  const [removing, setRemoving] = useState<IdentityState | null>(null);
  const byId = new Map((here.data?.identities ?? []).map((s) => [s.id, s]));
  const hereProblem = reachMessage(here.data);
  if (q.isPending) return <Loading what="Reading the policy and the activity log…" />;
  if (q.isError) return <Failed error={q.error} />;
  const v = q.data;
  if (v.policy.state !== "ok") return <NoPolicy policy={v.policy} />;
  return (
    <>
      <p className="text-sm text-muted-foreground">
        {v.device ? <>This device is <span className="font-mono">{v.device}</span> in the policy.</> : "This device's hostname isn't in the policy, so nothing is released here."}{" "}
        Sign-in status comes from Watch; last use from the activity log.
      </p>
      <AskFirstStatus />
      {hereProblem && (
        <p className="flex items-start gap-1.5 text-sm text-muted-foreground">
          <Icon name="unlink" /> <span><span className="font-medium text-foreground">Connecting needs the access process.</span> {hereProblem.body}</span>
        </p>
      )}
      <ItemGroup>
        {v.identities.map((i) => (
          <Item role="listitem" key={i.id} variant="outline">
            <ItemMedia variant="icon"><Icon name={classIcon(i.class)} /></ItemMedia>
            <ItemContent>
              <ItemTitle>
                <span className="font-mono">{i.id}</span>
                <Badge variant="outline">{i.class}</Badge>
                {!i.allowed_here && <Badge variant="secondary">Not on this device</Badge>}
                {i.allowed_here && !i.brokered && <Badge variant="secondary">Waits for signed builds</Badge>}
              </ItemTitle>
              <ItemDescription>
                {providerLabel(i.provider)}{i.account ? <> · <span className="font-mono">{i.account}</span></> : " · no account pinned"}
              </ItemDescription>
              <div className="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-xs">
                <StatusLine i={i} />
                <span className="text-muted-foreground">
                  {i.last_used ? <><ClockTime at={i.last_used} prefix="Last used" /> for <span className="break-all font-mono">{i.last_target}</span></> : "Not used yet"}
                </span>
                {byId.get(i.id) && <HereLine s={byId.get(i.id)!} />}
              </div>
              {byId.get(i.id)?.attempt && <AttemptPanel id={i.id} a={byId.get(i.id)!.attempt!} />}
            </ItemContent>
            {byId.get(i.id) && <IdentityActions s={byId.get(i.id)!} onRemove={setRemoving} />}
          </Item>
        ))}
      </ItemGroup>
      <RemoveDialog s={removing} onClose={() => setRemoving(null)} />
      <p className="text-xs text-muted-foreground">
        “Waits for signed builds”: until the app is signed for distribution, only personal identities are handed out (D110).
      </p>
    </>
  );
}

/** Whether a token and an SSH key are on this device for the identity. */
function HereLine({ s }: { s: IdentityState }) {
  const ssh = sshWords(s.ssh);
  return (
    <span className="flex items-center gap-1.5 text-muted-foreground">
      <Icon name={s.token === "none" ? "unlink" : "link"} />
      {tokenWords(s)}{ssh ? ` · ${ssh}` : ""}
    </span>
  );
}

/** Connect or Reconnect, and Remove. An identity the app can't connect says why instead. */
function IdentityActions({ s, onRemove }: { s: IdentityState; onRemove: (s: IdentityState) => void }) {
  const qc = useQueryClient();
  const connect = useMutation({
    mutationFn: () => identities.connect(s.id),
    onSettled: () => qc.invalidateQueries({ queryKey: identitiesStateQuery.queryKey }),
  });
  const waiting = s.attempt?.state === "code" || s.attempt?.state === "browser";
  return (
    <ItemActions>
      <div className="flex flex-col items-end gap-1">
        <div className="flex gap-2">
          <Button
            size="sm"
            variant={s.token === "none" ? "default" : "outline"}
            disabled={!s.connect_by || waiting || connect.isPending}
            aria-label={`${connectLabel(s)} ${s.id}`}
            onClick={() => connect.mutate()}
          >
            {connect.isPending ? <Spinner /> : <Icon name="login" />} {connectLabel(s)}
          </Button>
          <Button size="sm" variant="ghost" disabled={!removable(s)} aria-label={`Remove ${s.id} from this device`} onClick={() => onRemove(s)}>
            <Icon name="unlink" /> Remove
          </Button>
        </div>
        {s.cannot_connect && <p className="max-w-64 text-right text-xs text-muted-foreground">To connect it here: {s.cannot_connect}.</p>}
      </div>
    </ItemActions>
  );
}

/** Where a sign-in stands: the code to type, the browser to finish in, or how it ended. */
function AttemptPanel({ id, a }: { id: string; a: Attempt }) {
  const said = useRef<string | null>(null);
  useEffect(() => {
    const key = `${a.state}:${"account" in a ? a.account : "reason" in a ? a.reason : ""}`;
    if (said.current === key) return;
    said.current = key;
    if (a.state === "done") toast.success(`${id} is connected`, { description: `Signed in as ${a.account}. The access process keeps it.` });
  }, [a, id]);
  if (a.state === "code") {
    return (
      <div role="status" className="mt-2 flex flex-wrap items-center gap-2 rounded-md border border-border p-2 text-sm">
        <span>Go to</span>
        <a className="font-mono underline" href={a.page} target="_blank" rel="noreferrer">{a.page}</a>
        <span>and type</span>
        <span className="rounded bg-accent px-1.5 py-0.5 font-mono text-base tracking-wider">{a.code}</span>
        <span className="flex items-center gap-1.5 text-muted-foreground"><Spinner /> Waiting for GitHub</span>
      </div>
    );
  }
  if (a.state === "browser") {
    return (
      <p role="status" className="mt-2 flex items-center gap-1.5 text-sm text-muted-foreground">
        <Spinner /> Finish signing in in your browser. If it didn't open, <a className="underline" href={a.url} target="_blank" rel="noreferrer">open the sign-in page</a>.
      </p>
    );
  }
  if (a.state === "failed") {
    return <p role="alert" className="mt-2 flex items-start gap-1.5 text-sm text-message-warning-ink"><Icon name="warning" /> Not connected: {a.reason}</p>;
  }
  return <p className="mt-2 flex items-center gap-1.5 text-sm text-positive-text"><Icon name="checkmark--outline" /> Connected as {a.account}</p>;
}

/** Remove, confirmed: what goes, and that the rules stay. */
function RemoveDialog({ s, onClose }: { s: IdentityState | null; onClose: () => void }) {
  const qc = useQueryClient();
  const forget = useMutation({
    mutationFn: (id: string) => identities.forget(id),
    onSuccess: (r) => toast.success(`${r.identity} is removed from this device`),
    onError: (e) => toast.error("Couldn't remove it", { description: String(e) }),
    onSettled: () => qc.invalidateQueries({ queryKey: identitiesStateQuery.queryKey }),
  });
  return (
    <Dialog open={!!s} onOpenChange={(open) => !open && onClose()} closeOnOutsideClick={false}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Remove {s?.id} from this device?</DialogTitle>
          <DialogDescription>{s ? removeText(s) : ""}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button
            variant="destructive"
            onClick={() => {
              if (s) forget.mutate(s.id);
              onClose();
            }}
          >
            <Icon name="unlink" /> Remove
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/**
 * "Ask first" (D199): whether this app can answer the gateway's waiting calls, and how to let it.
 * The app answers as the access process's `ui` role; an agent's tools can't.
 */
function AskFirstStatus() {
  const q = useQuery(approvalsQuery);
  const problem = reachMessage(q.data);
  const n = waitingCount(q.data);
  if (!q.data) return null;
  return (
    <Group title="Ask first" description="A tool that may change something, for an identity whose rules say ask first, waits for your answer here.">
      <div className="flex items-start gap-3 p-4">
        {problem ? (
          <>
            <span className="flex text-message-warning-ink"><Icon name="warning" /></span>
            <div className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="font-medium">{problem.title}</span>
              <span className="text-xs break-words text-muted-foreground">{problem.body}</span>
            </div>
            {/* Tried by hand: the app tries on its own only hourly, as each refusal is logged. */}
            <Button variant="outline" size="sm" disabled={q.isFetching} onClick={() => void q.refetch()}>Check again</Button>
          </>
        ) : (
          <>
            <span className="flex text-positive-text"><Icon name="checkmark--outline" /></span>
            <span className="min-w-0 flex-1">
              {n === 0 ? "This app answers them. Nothing is waiting." : `${counted(n, "call")} waiting for your answer.`}
            </span>
            {n > 0 && <Button variant="outline" size="sm" onClick={openApprovals}>Review</Button>}
          </>
        )}
      </div>
    </Group>
  );
}

function RulesTab() {
  const q = useQuery({ queryKey: ["access_rules"], queryFn: () => api<RulesView>("access_rules"), staleTime: 30_000 });
  if (q.isPending) return <Loading what="Reading the policy…" />;
  if (q.isError) return <Failed error={q.error} />;
  const v = q.data;
  const errors = v.problems.filter((p) => p.severity === "error");
  return (
    <>
      {v.policy.state !== "ok" ? <NoPolicy policy={v.policy} /> : (
        <>
          {v.problems.length > 0 && (
            <Group title={`Problems (${v.problems.length})`} description={errors.length > 0 ? "With an error, the access process refuses every request until it's fixed." : undefined}>
              {v.problems.map((p) => (
                <p key={p.message} className={cn("flex items-start gap-2 px-4 py-3", p.severity === "error" ? "text-danger-text" : "text-message-warning-ink")}>
                  <Icon name={p.severity === "error" ? "warning" : "warning--alt"} /> {p.message}
                </p>
              ))}
            </Group>
          )}
          <Group title="Rules" description="The most specific rule wins: a repo, then an owner, then a host.">
            {v.rules.map((r) => (
              <div key={r.sentence} className="flex items-center gap-3 px-4 py-3">
                <Icon name={r.kind === "repo" ? "git--repo" : "plug"} tone="muted" />
                <span className="flex-1">{r.sentence}</span>
                {r.class && <Badge variant="outline">{r.class}</Badge>}
              </div>
            ))}
          </Group>
        </>
      )}
      <Group title="Walls" description="Always on. No rule and no override can cross them.">
        {v.walls.map((w) => <p key={w} className="flex items-start gap-2 px-4 py-3"><Icon name="error" tone="muted" /> {w}</p>)}
      </Group>
      {v.devices.length > 0 && (
        <Group title="Devices" description="Which classes of identity each device may hold.">
          {v.devices.map((d) => (
            <div key={d.id} className="flex flex-wrap items-center gap-2 px-4 py-3">
              <span className="font-mono">{d.id}</span>
              {d.this_device && <Badge variant="secondary">This device</Badge>}
              <span className="text-muted-foreground">holds {d.classes.join(", ")}{d.default && <>; outside a repo, <span className="font-mono">{d.default}</span></>}</span>
            </div>
          ))}
        </Group>
      )}
      {v.policy.state === "ok" && <Tester devices={v.devices.map((d) => d.id)} />}
    </>
  );
}

/** The rule tester: the same decision the access process would make, step by step. Hands out nothing. */
function Tester({ devices }: { devices: string[] }) {
  const [kind, setKind] = useState<TestKind>("repo");
  const [value, setValue] = useState("");
  const [folder, setFolder] = useState("");
  const [device, setDevice] = useState("");
  const run = useMutation({
    mutationFn: () => api<Decision>("access_explain", { kind, value: value.trim(), folder: folder.trim() || undefined, device: device || undefined }),
  });
  const ready = kind === "default" || value.trim() !== "";
  return (
    <Group title="Try a request" description="What the rules decide, and why. Nothing is handed out and nothing is logged.">
      <form className="flex flex-col gap-3 p-4" onSubmit={(e) => { e.preventDefault(); if (ready) run.mutate(); }}>
        <ToggleGroup spacing={0} variant="outline" aria-label="What's asked for" value={[kind]} onValueChange={(v: string[]) => v[0] && setKind(v[0] as TestKind)}>
          <ToggleGroupItem value="repo"><Icon name="git--repo" /> A repo</ToggleGroupItem>
          <ToggleGroupItem value="service"><Icon name="plug" /> A service</ToggleGroupItem>
          <ToggleGroupItem value="default"><Icon name="terminal" /> Outside a repo</ToggleGroupItem>
        </ToggleGroup>
        {kind !== "default" && (
          <Field>
            <FieldLabel htmlFor="tester-value">{kind === "repo" ? "Repo URL" : "Service"}</FieldLabel>
            <Input id="tester-value" value={value} onChange={(e) => setValue(e.target.value)}
              placeholder={kind === "repo" ? "https://github.com/owner/repo.git" : "linear"} />
          </Field>
        )}
        <Field>
          <FieldLabel htmlFor="tester-folder">From the folder</FieldLabel>
          <Input id="tester-folder" value={folder} onChange={(e) => setFolder(e.target.value)} placeholder="/Users/you/Projects/app (optional)" />
          <FieldDescription>Its remotes decide the repo's class, as they would for git or an agent working there.</FieldDescription>
        </Field>
        <Field>
          <FieldLabel htmlFor="tester-device">On</FieldLabel>
          <NativeSelect id="tester-device" value={device} onChange={(e) => setDevice(e.target.value)}>
            <NativeSelectOption value="">This device</NativeSelectOption>
            {devices.map((d) => <NativeSelectOption key={d} value={d}>{d}</NativeSelectOption>)}
          </NativeSelect>
        </Field>
        <div><Button type="submit" disabled={!ready || run.isPending}><Icon name="play" /> Decide</Button></div>
      </form>
      {run.isError && <div className="p-4"><Failed error={run.error} /></div>}
      {run.data && <DecisionView d={run.data} />}
    </Group>
  );
}

const sentenceCase = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);

function DecisionView({ d }: { d: Decision }) {
  const o = d.outcome;
  return (
    <div className="flex flex-col gap-2 p-4" aria-live="polite">
      <p className={cn("flex items-start gap-2 text-sm font-medium", o.outcome === "release" ? "text-positive-text" : "text-danger-text")}>
        <Icon name={o.outcome === "release" ? "checkmark--outline" : "error"} />
        {o.outcome === "release"
          ? <>Released: <span className="font-mono">{o.identity}</span>{o.presence && ", after Touch ID or Hello"}</>
          : <>Refused{o.wall && <> by a wall ({WALL_LABEL[o.wall]})</>}: {o.reason}</>}
      </p>
      {o.outcome === "refuse" && o.fix && <p className="text-sm text-muted-foreground">{sentenceCase(o.fix)}.</p>}
      <ol className="flex flex-col gap-1 text-xs">
        {d.steps.map((s, n) => (
          <li key={n} className="grid grid-cols-[6rem_minmax(0,1fr)] gap-2">
            <span className="text-muted-foreground">{STEP_LABEL[s.step] ?? s.step}</span>
            <span className="break-all">{s.detail}</span>
          </li>
        ))}
      </ol>
    </div>
  );
}

type Show = "all" | "refused" | "granted";

function ActivityTab() {
  const q = useQuery({ queryKey: ["access_activity"], queryFn: () => api<ActivityView>("access_activity", { limit: 500 }), staleTime: 15_000 });
  const [show, setShow] = useState<Show>("all");
  const [who, setWho] = useState("");
  if (q.isPending) return <Loading what="Reading the activity log…" />;
  if (q.isError) return <Failed error={q.error} />;
  const v = q.data;
  const identities = [...new Set(v.entries.map((e) => e.identity).filter((x): x is string => !!x))].sort();
  const shown = v.entries.filter((e) => (show === "all" || e.outcome === show) && (!who || e.identity === who));
  return (
    <>
      <p className={cn("flex items-start gap-2 rounded-md px-3 py-2 text-sm", v.chain_ok ? "bg-accent/50" : "bg-message-warning text-message-warning-ink")}>
        <Icon name={v.chain_ok ? "checkmark--outline" : "rule--cancelled"} />
        <span>{v.chain_ok ? v.chain : <>The log has been tampered with: {v.chain}</>}</span>
      </p>
      <div className="flex flex-wrap items-center gap-3">
        <ToggleGroup spacing={0} variant="outline" aria-label="Show" value={[show]} onValueChange={(x: string[]) => x[0] && setShow(x[0] as Show)}>
          <ToggleGroupItem value="all">All</ToggleGroupItem>
          <ToggleGroupItem value="refused">Refused</ToggleGroupItem>
          <ToggleGroupItem value="granted">Granted</ToggleGroupItem>
        </ToggleGroup>
        {identities.length > 0 && (
          <NativeSelect aria-label="Identity" value={who} onChange={(e) => setWho(e.target.value)}>
            <NativeSelectOption value="">Every identity</NativeSelectOption>
            {identities.map((i) => <NativeSelectOption key={i} value={i}>{i}</NativeSelectOption>)}
          </NativeSelect>
        )}
      </div>
      {v.entries.length === 0 ? (
        <Empty>
          <EmptyHeader>
            <EmptyMedia variant="icon"><Icon name="receipt" /></EmptyMedia>
            <EmptyTitle>No decisions yet</EmptyTitle>
            <EmptyDescription>Each time git, gh or an agent asks the access process for a credential, the decision is recorded here, refusals first.</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : shown.length === 0 ? (
        <p className="text-sm text-muted-foreground">Nothing matches.</p>
      ) : (
        <ul className="flex flex-col divide-y rounded-lg border">{shown.map((e) => <EntryRow key={e.n} e={e} />)}</ul>
      )}
    </>
  );
}

function EntryRow({ e }: { e: AuditEntry }) {
  const refused = e.outcome === "refused";
  return (
    <li className="flex items-start gap-3 px-3 py-2 text-sm">
      <span className={refused ? "text-danger-text" : "text-positive-text"}><Icon name={refused ? "error" : "checkmark--outline"} /></span>
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="flex flex-wrap items-center gap-x-2">
          <span className="font-medium">{refused ? "Refused" : "Granted"}</span>
          {e.identity && <span className="font-mono">{e.identity}</span>}
          <span className="text-muted-foreground">for</span>
          <span className="break-all font-mono text-xs">{e.target === "-" ? "a connection" : e.target}</span>
          {e.wall && <Badge variant="outline">{WALL_LABEL[e.wall] ?? e.wall}</Badge>}
          {e.overridden && <Badge variant="secondary">Override</Badge>}
        </span>
        <span className="text-xs text-muted-foreground">{e.why}</span>
      </div>
      <span className="shrink-0 text-right text-xs text-muted-foreground">
        {programName(e.caller)}{e.surface && ` · ${e.surface}`}<br /><ClockTime at={e.at * 1000} /> · #{e.n}
      </span>
    </li>
  );
}
