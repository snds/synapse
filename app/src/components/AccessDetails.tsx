import { useMutation, useQuery } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import {
  Badge, Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Field, FieldDescription, FieldLabel, Icon, Input,
  Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemMedia, ItemTitle, NativeSelect, NativeSelectOption, Spinner,
} from "@unicron/ui";
import { useState } from "react";
import { toast } from "@unicron/ui";
import {
  bySeverity, FAMILIES, ruleExtras, ruleSentence, tokenPlace, verdictText,
  type AccessOverview, type Finding, type Resolution,
} from "@/lib/access";
import { api } from "@/lib/engine";

function Group({ title, note, children }: { title: string; note?: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="type-group-title">{title}</h2>
      {note && <p className="text-xs text-muted-foreground">{note}</p>}
      {children}
    </section>
  );
}

const FINDING_ICON = { high: "warning", warn: "warning--alt", info: "information" } as const;

/** A command to run in your own terminal: shown whole, wrapped, with a copy button. The app never runs it. */
function Fix({ command }: { command: string }) {
  const copy = () =>
    navigator.clipboard.writeText(command).then(
      () => toast.success("Copied. Run it in your own terminal."),
      () => toast.error("Couldn't copy; select the text instead."),
    );
  return (
    <div className="mt-1 flex items-start gap-2">
      <code className="min-w-0 flex-1 rounded-md bg-accent px-2 py-1.5 font-mono text-xs break-words whitespace-pre-wrap">{command}</code>
      <Button variant="outline" onClick={copy}><Icon name="copy" /> Copy</Button>
    </div>
  );
}

function FindingRow({ f }: { f: Finding }) {
  return (
    <Item role="listitem" variant="outline" size="sm">
      <ItemMedia variant="icon"><Icon name={FINDING_ICON[f.severity]} tone={f.severity === "high" ? "destructive" : undefined} /></ItemMedia>
      <ItemContent>
        <ItemTitle>{f.title}</ItemTitle>
        <p className="text-sm text-muted-foreground">{f.detail}</p>
        {f.fix && <Fix command={f.fix} />}
      </ItemContent>
    </Item>
  );
}

const classIcon = (c: string) => (c === "employer" ? "portfolio" : c === "personal" ? "user" : "help");

/** The handoff hook's question, asked by hand: what would an agent get for this repo? */
function TryRepo() {
  const [repo, setRepo] = useState("");
  const [family, setFamily] = useState<string>("*");
  const ask = useMutation({
    mutationFn: () => api<Resolution>("access_resolve", { repo: repo.trim(), family }),
    onError: (e) => toast.error(String(e)),
  });
  const r = ask.data;
  return (
    <Group
      title="Ask for a connection"
      note="What an agent gets when work on a repo is handed to it. Agents ask the same way from any app's shell: sy access resolve <workspace> --repo <path> --family <app>."
    >
      <form
        className="flex flex-col gap-3 rounded-lg border bg-card p-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (repo.trim()) ask.mutate();
        }}
      >
        <div className="grid grid-cols-[minmax(0,1fr)_11rem] gap-3">
          <Field>
            <FieldLabel htmlFor="access-repo">Repo</FieldLabel>
            <Input id="access-repo" value={repo} onChange={(e) => setRepo(e.target.value)} placeholder="A folder, or owner/name" />
          </Field>
          <Field>
            <FieldLabel htmlFor="access-family">Handed to</FieldLabel>
            <NativeSelect id="access-family" value={family} onChange={(e) => setFamily(e.target.value)}>
              {FAMILIES.map((f) => <NativeSelectOption key={f.id} value={f.id}>{f.label}</NativeSelectOption>)}
            </NativeSelect>
          </Field>
        </div>
        <div className="flex items-center gap-3">
          <Button type="submit" disabled={!repo.trim() || ask.isPending}>{ask.isPending ? <Spinner /> : <Icon name="password" />} Ask</Button>
          <FieldDescription>Read-only: it names the connection and hands out no token.</FieldDescription>
        </div>
      </form>
      {r && (
        <Item variant="outline" aria-live="polite">
          <ItemMedia variant="icon">
            <Icon name={r.verdict === "ready" ? "checkmark--outline" : r.verdict === "refused" ? "error" : "help"} tone={r.verdict === "refused" ? "destructive" : undefined} />
          </ItemMedia>
          <ItemContent>
            <ItemTitle>{verdictText(r)}</ItemTitle>
            <dl className="mt-1 grid grid-cols-[8rem_minmax(0,1fr)] gap-x-3 gap-y-1 text-xs">
              <dt className="text-muted-foreground">Repo</dt><dd className="font-mono break-all">{r.repo}</dd>
              {r.repo_class && <><dt className="text-muted-foreground">Owner class</dt><dd>{r.repo_class}{r.profile && ` · conduct ${r.profile}`}</dd></>}
              {r.rule && <><dt className="text-muted-foreground">Rule</dt><dd>{r.rule}{r.device && ` on ${r.device}`}</dd></>}
              {r.author?.email && <><dt className="text-muted-foreground">Commits as</dt><dd className="break-all">{r.author.name} &lt;{r.author.email}&gt;</dd></>}
              {r.credential && <><dt className="text-muted-foreground">Credential route</dt><dd>{r.credential}</dd></>}
              {r.reasons.length > 0 && <><dt className="text-muted-foreground">Why</dt><dd>{r.reasons.join("; ")}</dd></>}
              {r.notice && <><dt className="text-muted-foreground">Note</dt><dd>{r.notice}</dd></>}
            </dl>
          </ItemContent>
          <ItemActions><Badge variant={r.verdict === "ready" ? "secondary" : "outline"}>{r.verdict}</Badge></ItemActions>
        </Item>
      )}
    </Group>
  );
}

/**
 * Identities and access (D146), read-only: the workspace's identities and owner rules as its tables
 * declare them, what this device holds, and the handoff hook's question. Signing in and switching
 * stay in your own terminal until Stage 4's Broker.
 */
/**
 * What the workspace's rules and this device's logins say (D146), for troubleshooting: Accounts &
 * repos shows the same accounts as things to manage, and this is the detail behind them.
 */
export function AccessDetails() {
  const q = useQuery({ queryKey: ["access"], queryFn: () => api<AccessOverview>("access"), staleTime: 30_000 });
  if (q.isPending) return <div className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading the rules and this device's logins…</div>;
  if (q.isError) return <p className="text-sm text-destructive">{String(q.error)}</p>;
  const o = q.data;
  if (!o.declared) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="icon"><Icon name="group--security" /></EmptyMedia>
          <EmptyTitle>This workspace declares no identities</EmptyTitle>
          <EmptyDescription>
            {o.problem ?? `Add devices.json and context-remotes.json to its shared references, and ${brand.name} reads who gets which connection from them.`}
          </EmptyDescription>
        </EmptyHeader>
      </Empty>
    );
  }
  const findings = bySeverity(o.findings);
  return (
    <>
      <div className="flex items-start gap-3">
        <p className="flex-1 text-sm text-muted-foreground">
          Which account an agent may use for each repo, decided by your workspace's rules, not by the agent. {brand.name} reads the rules and this
          device's logins; it stores no secret and never shows a token. Sign in and switch in your own terminal.
        </p>
        <Badge variant="outline">Read-only</Badge>
      </div>

      {findings.length > 0 && (
        <Group title={`Needs attention (${findings.length})`}>
          <ItemGroup>{findings.map((f) => <FindingRow key={f.id} f={f} />)}</ItemGroup>
        </Group>
      )}

      <Group title="This device">
        <Item variant="outline" size="sm">
          <ItemMedia variant="icon"><Icon name="laptop" /></ItemMedia>
          <ItemContent>
            <ItemTitle>{o.device?.label ?? "Not in the device table"}</ItemTitle>
            <ItemDescription>
              {o.device?.id ? <><span className="font-mono">{o.device.id}</span>, default identity {o.device.default_identity ?? "none"}</> : o.device?.notice ?? "The workspace has no resolver to name it."}
            </ItemDescription>
          </ItemContent>
        </Item>
      </Group>

      <Group title="Identities" note="From the workspace's device table. Each identity commits under its own name and uses its own account.">
        <ItemGroup>
          {o.identities.map((i) => (
            <Item role="listitem" key={i.id} variant="outline">
              <ItemMedia variant="icon"><Icon name={classIcon(i.class)} /></ItemMedia>
              <ItemContent>
                <ItemTitle>{i.id} <Badge variant="outline">{i.class}</Badge></ItemTitle>
                <p className="text-sm break-all text-muted-foreground">{i.name} &lt;{i.email}&gt;{i.push && ` · pushes ${i.push}`}</p>
                <ul className="mt-1 flex flex-col gap-1 text-xs">
                  {i.accounts.map((a) => (
                    <li key={a.login} className="flex flex-wrap items-center gap-x-2">
                      <Icon name={a.signed_in ? "checkmark--outline" : "radio-button"} tone={a.signed_in ? undefined : "muted"} />
                      <span className="font-mono">{a.login}</span> on {a.host}
                      <span className="text-muted-foreground">· {tokenPlace(a)}{a.active && " · gh's active account"}</span>
                    </li>
                  ))}
                </ul>
              </ItemContent>
            </Item>
          ))}
        </ItemGroup>
      </Group>

      <Group
        title="Which identity each owner gets"
        note={`A repo is classed by its owner; a repo with any employer remote counts as employer.${o.unknown_owner ? ` An owner no row names falls under ${o.unknown_owner} and gets no identity.` : ""}`}
      >
        <ItemGroup>
          {o.owners.map((w) => (
            <Item role="listitem" key={`${w.host}/${w.owner}`} variant="outline" size="sm">
              <ItemMedia variant="icon"><Icon name={classIcon(w.class)} /></ItemMedia>
              <ItemContent>
                <ItemTitle><span className="font-mono">{w.host}/{w.owner}</span></ItemTitle>
                <ItemDescription>{w.class}{w.profile && ` · conduct ${w.profile}`}</ItemDescription>
              </ItemContent>
              <ItemActions><span className="text-sm">→ {w.identities.join(", ") || "no identity"}</span></ItemActions>
            </Item>
          ))}
        </ItemGroup>
      </Group>

      <Group title="Rules and walls" note="As the workspace writes them. A wall is never overridden.">
        <ItemGroup>
          {o.rules.map((r, n) => (
            <Item role="listitem" key={String(r.id ?? n)} variant="outline" size="sm">
              <ItemMedia><Badge variant="outline">{String(r.id ?? "rule")}</Badge></ItemMedia>
              <ItemContent>
                <p className="text-sm">{ruleSentence(r)}</p>
                {ruleExtras(r).length > 0 && <ItemDescription>{ruleExtras(r).map(([k, v]) => `${k}: ${v}`).join(" · ")}</ItemDescription>}
              </ItemContent>
            </Item>
          ))}
          {o.invariants.map((i) => (
            <Item role="listitem" key={i.id} variant="outline" size="sm">
              <ItemMedia><Badge variant="secondary">{i.id}</Badge></ItemMedia>
              <ItemContent><p className="text-sm">{i.text}</p></ItemContent>
            </Item>
          ))}
        </ItemGroup>
      </Group>

      <Group title="Held on this device" note="Read from gh's config files and git's global settings: account names only, never a token.">
        <ItemGroup>
          {o.gh.map((c) => (
            <Item role="listitem" key={c.dir} variant="outline" size="sm">
              <ItemMedia variant="icon"><Icon name="terminal" /></ItemMedia>
              <ItemContent>
                <ItemTitle>GitHub CLI logins {c.source === "GH_CONFIG_DIR" && <Badge variant="outline">this process's GH_CONFIG_DIR</Badge>}</ItemTitle>
                <p className="font-mono text-xs break-all text-muted-foreground">{c.dir}</p>
                <p className="text-xs">
                  {!c.found
                    ? "No logins: gh has no hosts file here."
                    : c.hosts.map((h) => `${h.host}: ${h.users.map((u) => u.login + (u.login === h.active ? " (active)" : "")).join(", ") || "none"}`).join(" · ")}
                </p>
              </ItemContent>
            </Item>
          ))}
          <Item role="listitem" variant="outline" size="sm">
            <ItemMedia variant="icon"><Icon name="commit" /></ItemMedia>
            <ItemContent>
              <ItemTitle>git's own identity</ItemTitle>
              <p className="text-sm break-all text-muted-foreground">
                {o.git.problem ?? <>{o.git.name ?? "No name"} &lt;{o.git.email ?? "no email"}&gt;{o.git.email_class && ` · ${o.git.email_class}`}. Used where no rule sets one.</>}
              </p>
              {o.git.helpers.length > 0 && (
                <ul className="mt-1 flex flex-col gap-0.5 text-xs">
                  {o.git.helpers.map((h) => (
                    <li key={h.scope + h.command} className="break-all">
                      Credentials for {h.scope === "all" ? "every host" : <span className="font-mono">{h.scope}</span>}: <span className="font-mono">{h.command}</span>
                    </li>
                  ))}
                </ul>
              )}
            </ItemContent>
          </Item>
        </ItemGroup>
      </Group>

      <TryRepo />
    </>
  );
}
