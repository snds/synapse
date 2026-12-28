import brand from "@brand/brand.json";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Badge, Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DropdownMenu, DropdownMenuContent,
  DropdownMenuItem, DropdownMenuTrigger, Field, FieldDescription, FieldLabel, Icon, IconButton, Input, NativeSelect, NativeSelectOption, Switch,
} from "@unicron/ui";
import { useState } from "react";
import { toast } from "@unicron/ui";
import { AccessDetails } from "@/components/AccessDetails";
import { Group, More, PersonaDot, Row, SettingsPage } from "@/components/settings/Controls";
import { Later } from "@/components/settings/Later";
import { laterWhy, useAccounts, usePersonas, useWrite } from "@/components/settings/store";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { accessLock, accessLockQuery, LOCK_CHOICES, lockNote, type LockWhen } from "@/lib/access-lock";
import { reachMessage } from "@/lib/approvals";
import { PROVIDERS, type GitAccount, type Provider } from "@/lib/connections";
import { api } from "@/lib/engine";
import { counted } from "@/lib/remedy";

const STATE: Record<GitAccount["state"], { label: string; tone: string; icon: "checkmark--outline" | "warning" | "time" }> = {
  connected: { label: "Connected", tone: "text-positive-text", icon: "checkmark--outline" },
  "signed-out": { label: "Signed out on this device", tone: "text-warning-text", icon: "warning" },
  expired: { label: "Sign-in expired", tone: "text-warning-text", icon: "time" },
};

/**
 * Add an account (D153). Each provider is an integration with as many instances as you have
 * accounts: two GitHub logins, a GitLab, a company's own GitHub Enterprise. Signing in happens in
 * the provider's own page, in the browser; Synapse keeps the token in the system keychain and never
 * shows it.
 */
function AddAccount({ provider, open, onOpenChange }: { provider: Provider; open: boolean; onOpenChange: (o: boolean) => void }) {
  const personas = usePersonas();
  const add = useWrite<GitAccount[]>("accounts", "account_add", "Adding an account");
  const p = PROVIDERS[provider];
  const [host, setHost] = useState(p.host);
  const [login, setLogin] = useState("");
  const [persona, setPersona] = useState("");
  const [owners, setOwners] = useState("");
  const [enterprise, setEnterprise] = useState(false);
  const needsHost = provider === "other" || enterprise;
  const valid = login.trim() && (needsHost ? host.trim() : true);
  return (
    <Dialog open={open} onOpenChange={onOpenChange} closeOnOutsideClick={false}>
      <DialogContent beforeContent={<TitleBarDragStrip />}>
        <DialogHeader>
          <DialogTitle>Add a {p.label} account</DialogTitle>
          <DialogDescription>
            You'll sign in on {p.label}'s own page, in your browser. {brand.name} keeps what it hands back in the system keychain and never shows it to you or to an agent.
          </DialogDescription>
        </DialogHeader>
        <form className="flex flex-col gap-4" onSubmit={(e) => {
          e.preventDefault();
          if (!valid) return;
          const account: Partial<GitAccount> = {
            provider, host: needsHost ? host.trim() : p.host, login: login.trim(), persona: persona || null,
            owners: owners.split(/[,\s]+/).filter(Boolean),
          };
          add.mutate({ account }, { onSuccess: (r) => { if (r) { toast.success(`${account.login} on ${account.host} connected`); onOpenChange(false); } } });
        }}>
          {provider !== "other" && (
            <label className="flex items-center gap-3 text-sm">
              <Switch checked={enterprise} onCheckedChange={(on: boolean) => { setEnterprise(on); setHost(on ? "" : p.host); }} />
              My company runs its own {p.label}
            </label>
          )}
          {needsHost && (
            <Field>
              <FieldLabel htmlFor="acct-host">Server address</FieldLabel>
              <Input id="acct-host" value={host} placeholder={provider === "other" ? "git.example.com" : `${p.label.toLowerCase()}.yourcompany.com`} onChange={(e) => setHost(e.target.value)} />
            </Field>
          )}
          <Field>
            <FieldLabel htmlFor="acct-login">Username</FieldLabel>
            <Input id="acct-login" value={login} autoFocus onChange={(e) => setLogin(e.target.value)} />
            <FieldDescription>So {brand.name} can tell your accounts apart before you sign in.</FieldDescription>
          </Field>
          <Field>
            <FieldLabel htmlFor="acct-persona">Works for</FieldLabel>
            <NativeSelect id="acct-persona" value={persona} onChange={(e) => setPersona(e.target.value)}>
              <NativeSelectOption value="">Choose a persona…</NativeSelectOption>
              {personas.data?.map((x) => <NativeSelectOption key={x.id} value={x.id}>{x.label}</NativeSelectOption>)}
            </NativeSelect>
            <FieldDescription>An account works for one persona, so an agent on one side never reaches the other's repos.</FieldDescription>
          </Field>
          <Field>
            <FieldLabel htmlFor="acct-owners">Organizations and users it reaches</FieldLabel>
            <Input id="acct-owners" value={owners} placeholder="acme-corp, acme-labs" onChange={(e) => setOwners(e.target.value)} />
            <FieldDescription>Repos under these owners use this account. Leave empty to fill in after you sign in.</FieldDescription>
          </Field>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>Cancel</Button>
            <Button type="submit" disabled={!valid || add.isPending}><Icon name="launch" /> Sign in with {p.label}</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function AccountRow({ a }: { a: GitAccount }) {
  const personas = usePersonas();
  const update = useWrite<GitAccount[]>("accounts", "account_update", "Changing an account");
  const remove = useWrite<GitAccount[]>("accounts", "account_remove", "Removing an account");
  const persona = personas.data?.find((p) => p.id === a.persona);
  const s = STATE[a.state];
  return (
    <div className="flex items-center gap-4 p-4">
      <span className="flex size-9 shrink-0 items-center justify-center rounded-md bg-accent"><Icon name={PROVIDERS[a.provider].icon} /></span>
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="flex items-center gap-2 font-medium">
          {a.login}
          <span className="font-normal text-muted-foreground">on {a.host}</span>
        </span>
        <span className={`flex items-center gap-1 text-xs ${s.tone}`}><Icon name={s.icon} /> {s.label}</span>
        {a.owners.length > 0 && <span className="truncate text-xs text-muted-foreground">Reaches {a.owners.join(", ")}</span>}
      </div>
      {persona && <PersonaDot color={persona.color} />}
      <Later why={update.why}>
        <NativeSelect aria-label={`Persona for ${a.login}`} value={a.persona ?? ""} disabled={!!update.why}
          onChange={(e) => update.mutate({ id: a.id, patch: { persona: e.target.value || null } }, { onSuccess: (r) => r && toast.success(`${a.login} now works for ${personas.data?.find((p) => p.id === e.target.value)?.label ?? "no persona"}`) })}>
          <NativeSelectOption value="">No persona</NativeSelectOption>
          {personas.data?.map((p) => <NativeSelectOption key={p.id} value={p.id}>{p.label}</NativeSelectOption>)}
        </NativeSelect>
      </Later>
      {a.state !== "connected" && (
        <Later why={update.why}>
          <Button variant="outline" disabled={!!update.why} onClick={() => update.mutate({ id: a.id, patch: { state: "connected", kept: "The system keychain" } }, { onSuccess: (r) => r && toast.success(`${a.login} signed in`) })}>
            Sign in
          </Button>
        </Later>
      )}
      <DropdownMenu>
        <DropdownMenuTrigger render={<IconButton label={`More for ${a.login}`} icon="overflow-menu--horizontal" />} />
        <DropdownMenuContent align="end" width="auto">
          <DropdownMenuItem disabled><Icon name="password" /> Kept in: {a.kept}</DropdownMenuItem>
          {a.state === "connected" && !update.why && (
            <DropdownMenuItem onClick={() => update.mutate({ id: a.id, patch: { state: "signed-out", kept: "Not signed in here" } })}><Icon name="logout" /> Sign out on this device</DropdownMenuItem>
          )}
          {!remove.why && <DropdownMenuItem onClick={() => remove.mutate({ id: a.id }, { onSuccess: (r) => r && toast.success(`${a.login} removed`) })}><Icon name="trash-can" /> Remove account</DropdownMenuItem>}
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}

/** Accounts and repos (D153): every Git account you use, by provider, each tied to a persona. */
export function AccountsSection() {
  const accounts = useAccounts();
  const [adding, setAdding] = useState<Provider | null>(null);
  const byProvider = (Object.keys(PROVIDERS) as Provider[]).map((p) => ({ p, list: accounts.data?.filter((a) => a.provider === p) ?? [] }));
  const unassigned = accounts.data?.filter((a) => !a.persona) ?? [];
  const addWhy = laterWhy("Adding an account");
  return (
    <SettingsPage
      title="Accounts and repos"
      description="The accounts agents use to reach your repos. Add as many as you have, on any provider; each works for one persona, and the repo's owner decides which one an agent gets."
      actions={
        <Later why={addWhy}>
          <DropdownMenu>
            <DropdownMenuTrigger render={<Button />} disabled={!!addWhy}><Icon name="add" /> Add account</DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              {(Object.keys(PROVIDERS) as Provider[]).map((p) => (
                <DropdownMenuItem key={p} onClick={() => setAdding(p)}><Icon name={PROVIDERS[p].icon} /> {PROVIDERS[p].label}</DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        </Later>
      }
    >
      {unassigned.length > 0 && (
        <p className="flex items-center gap-2 rounded-lg border bg-warning-surface p-3 text-sm text-warning-text">
          <Icon name="warning--alt" /> {unassigned.length === 1 ? "One account works" : `${unassigned.length} accounts work`} for no persona, so no agent will use {unassigned.length === 1 ? "it" : "them"}.
        </p>
      )}
      {byProvider.filter((g) => g.list.length > 0).map(({ p, list }) => (
        <Group key={p} title={PROVIDERS[p].label} description={PROVIDERS[p].scopes}
          actions={<Later why={addWhy}><Button variant="ghost" size="sm" disabled={!!addWhy} onClick={() => setAdding(p)}><Icon name="add" /> Another {PROVIDERS[p].label} account</Button></Later>}>
          {list.map((a) => <AccountRow key={a.id} a={a} />)}
        </Group>
      ))}
      <Group title="Connect another provider">
        <div className="grid grid-cols-2 gap-px bg-border md:grid-cols-3">
          {byProvider.filter((g) => g.list.length === 0).map(({ p }) => (
            <Later key={p} why={addWhy} className="flex bg-card">
              <button type="button" disabled={!!addWhy} onClick={() => setAdding(p)}
                className="flex w-full items-center gap-3 bg-card p-4 text-left outline-none hover:bg-state-hover focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset disabled:pointer-events-none disabled:opacity-50">
                <Icon name={PROVIDERS[p].icon} />
                <span className="flex flex-col">
                  <span className="font-medium">{PROVIDERS[p].label}</span>
                  <span className="text-xs text-muted-foreground">{PROVIDERS[p].scopes}</span>
                </span>
              </button>
            </Later>
          ))}
        </div>
      </Group>
      <More label="Check a repo, and what this device holds">
        <AccessDetails />
      </More>
      {adding && <AddAccount key={adding} provider={adding} open={!!adding} onOpenChange={(o) => !o && setAdding(null)} />}
    </SettingsPage>
  );
}

/** When sign-ins stop being handed out (D289). They come back when you unlock the computer. */
function AccessLockRow() {
  const queries = useQueryClient();
  const q = useQuery(accessLockQuery);
  const set = useMutation({
    mutationFn: (when: LockWhen) => accessLock.set(when),
    onSettled: () => queries.invalidateQueries({ queryKey: accessLockQuery.queryKey }),
    onError: (e) => toast.error(String(e)),
  });
  if (!q.data?.supported) return null;
  const when = set.isPending ? set.variables : q.data.when;
  return (
    <Row label={`Lock ${brand.name}'s access`} htmlFor="access-lock" description={reachMessage(q.data)?.body ?? lockNote(when)}
      control={
        <NativeSelect id="access-lock" value={when ?? ""} disabled={!q.data.when || set.isPending} onChange={(e) => set.mutate(e.target.value as LockWhen)}>
          {!when && <NativeSelectOption value="">Not available</NativeSelectOption>}
          {LOCK_CHOICES.map((c) => <NativeSelectOption key={c.value} value={c.value}>{c.label}</NativeSelectOption>)}
        </NativeSelect>
      } />
  );
}

type DeviceSettings = { autostart: boolean; lock: { available: boolean; locked: boolean; method: string | null; idle_s: number } };

/** This device: what only it can decide, such as starting at login and how it locks. */
export function DeviceSection() {
  const queries = useQueryClient();
  const settings = useQuery({ queryKey: ["settings"], queryFn: () => api<DeviceSettings>("settings") });
  const profile = useQuery({ queryKey: ["profile"], queryFn: () => api<{ device: string; system: string; user: string }>("profile") });
  const autostart = useMutation({
    mutationFn: (on: boolean) => api<boolean>("autostart", { on }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: ["settings"] }),
    onError: (e) => toast.error(String(e)),
  });
  const s = settings.data;
  const system = profile.data?.system === "macos" ? "Mac" : profile.data?.system === "windows" ? "Windows PC" : "computer";
  return (
    <SettingsPage title="Device and security" description={`Settings only this ${system} can decide. Everything else syncs with your profile.`}>
      <Group title="This device">
        <Row label="Name" description="As the system names it. Your other devices see it by this name." control={<span className="text-sm">{profile.data?.device}</span>} />
        <Row label="This app" description="Settings set only for the desktop app apply here and not in the menu bar or the command line." control={<Badge variant="outline"><Icon name="screen" data-icon="inline-start" /> Desktop app</Badge>} />
        <Row label="Start when you sign in" description="Keeps the workspace checked and upkeep running with no window open. It runs as you, never as an administrator."
          control={<Switch aria-label="Start when you sign in" checked={s?.autostart ?? false} disabled={!s || autostart.isPending} onCheckedChange={(on: boolean) => autostart.mutate(on)} />} />
      </Group>
      <Group title="Security">
        <AccessLockRow />
        {s?.lock.available ? (
          <Row label="Lock" description={`Unlocks with ${s.lock.method}. Locks after ${counted(Math.round(s.lock.idle_s / 60), "minute")} idle.`}
            control={<Badge variant="outline">{s.lock.locked ? "Locked" : "Unlocked"}</Badge>} />
        ) : (
          <Row label="Lock with Touch ID or Windows Hello"
            description="Arrives once the app is signed: the system only guards the key for a signed app. Until then nothing is locked, and saved fixes aren't encrypted."
            control={<Switch aria-label="Lock with Touch ID or Windows Hello" checked={false} disabled />} />
        )}
      </Group>
    </SettingsPage>
  );
}
