import type { PrefEntry, Scope } from "@/lib/prefs";
import { applyChoice, differences, putEntry, type BackupChoice, type BackupStatus, type Place } from "@/lib/prefs";
import { personasFrom, accountsFrom, type GitAccount, type Persona, type Upkeep, type WorkspaceInfo } from "@/lib/connections";
import { sampleAccess } from "@/mock/access";
import brand from "@brand/brand.json";

/**
 * Settings in a plain browser (D149–D153): every write lands in memory, so each flow can be tried
 * end to end. A reload starts over.
 */
let prefs: PrefEntry[] = [
  { key: "region.language", scope: { kind: "everywhere" }, value: "en-US", device: "laptop", at: 1793000000 },
  { key: "persona.focus", scope: { kind: "device", id: "Sample Mac" }, value: "pat", device: "Sample Mac", at: 1793000000 },
];
/**
 * A backup this sample workspace brought from an older account (D149): dark, German, a notice on.
 * The app lacks these, so it asks which source to use, once per page load.
 */
let backup: PrefEntry[] | null = [
  { key: "appearance.theme", scope: { kind: "everywhere" }, value: "dark", device: "Old Mac", at: 1760000000 },
  { key: "region.language", scope: { kind: "everywhere" }, value: "de-DE", device: "Old Mac", at: 1760000000 },
  { key: "notify.sync", scope: { kind: "everywhere" }, value: true, device: "Old Mac", at: 1760000000 },
];
let choice: BackupChoice | null = null;
const canonical = (list: PrefEntry[]) => JSON.stringify([...list].sort((a, b) => (a.key + a.scope.kind).localeCompare(b.key + b.scope.kind)));
const backupOn = () => prefs.some((e) => e.key === "backup.workspace" && e.value === true);
function backupStatus(): BackupStatus {
  const d = backup ? differences(prefs, backup) : { missing: [], changed: [] };
  return {
    path: ".sy/preferences.json", on: backupOn(), exists: !!backup, count: backup?.length ?? 0,
    current: !!backup && canonical(backup) === canonical(prefs), ...d, choice,
    ask: !!backup && !choice && d.missing.length + d.changed.length > 0,
  };
}
/** Idempotent, as the service's: an unchanged list writes nothing. */
function writeBackup(): boolean {
  if (backup && canonical(backup) === canonical(prefs)) return false;
  backup = prefs.map((e) => ({ ...e }));
  return true;
}

let personas: Persona[] = personasFrom(sampleAccess);
let accounts: GitAccount[] = [
  ...accountsFrom(sampleAccess),
  { id: "gitlab.com/pat-oss", provider: "gitlab", host: "gitlab.com", login: "pat-oss", persona: "pat", owners: ["pat-oss"], state: "connected", kept: "The system keychain" },
];
let workspaces: WorkspaceInfo[] = [
  { path: "~/Projects/workspace", name: "workspace", open: true, remote: "github.com/pat/workspace", persona: null, files: 1900 },
  { path: "~/Projects/acme-notes", name: "acme-notes", open: false, remote: "github.com/acme-corp/notes", persona: "acme", files: 214 },
];
/** A workspace Create wrote joins the list, as the service remembers it (X16 fixes). */
export function rememberWorkspace(path: string): void {
  if (workspaces.some((w) => w.path === path)) return;
  const name = path.split(/[\\/]/).filter(Boolean).pop() ?? path;
  workspaces = [...workspaces, { path, name, open: false, remote: null, persona: null, files: 30 }];
}
let upkeep: Upkeep = { automatic: true, schedule: "daily", fix_safe: true, last: { at: "2026-10-26T08:53:50-07:00", found: 3, fixed: 2, waiting: 1 } };

let n = 0;
const id = (p: string) => `${p}-${++n}`;

export function settingsApi(method: string, p: Record<string, unknown>): unknown {
  switch (method) {
    case "prefs":
      return { entries: prefs, device: "Sample Mac" };
    case "set_pref":
      prefs = putEntry(prefs, String(p.key), p.scope as Scope, p.value ?? undefined, "Sample Mac");
      if (backupOn()) writeBackup();
      return { entries: prefs, device: "Sample Mac" };
    case "prefs_backup_status":
      return backupStatus();
    case "prefs_backup_now":
      return { ...backupStatus(), written: writeBackup() };
    case "prefs_choose":
      choice = p.choice as BackupChoice;
      prefs = applyChoice(prefs, backup ?? [], choice, (p.take as Place[] | undefined) ?? []);
      if (backupOn()) writeBackup();
      return backupStatus();
    case "personas":
      return personas;
    case "persona_save": {
      const next = p.persona as Persona;
      const exists = personas.some((x) => x.id === next.id);
      personas = exists ? personas.map((x) => (x.id === next.id ? next : x)) : [...personas, { ...next, id: next.id || id("persona") }];
      return personas;
    }
    case "persona_remove":
      personas = personas.filter((x) => x.id !== p.id);
      accounts = accounts.map((a) => (a.persona === p.id ? { ...a, persona: null } : a));
      return personas;
    case "accounts":
      return accounts;
    case "account_add": {
      const a = p.account as GitAccount;
      accounts = [...accounts, { ...a, id: `${a.host}/${a.login}`, state: "connected", kept: "The system keychain" }];
      return accounts;
    }
    case "account_update":
      accounts = accounts.map((a) => (a.id === p.id ? { ...a, ...(p.patch as Partial<GitAccount>) } : a));
      return accounts;
    case "account_remove":
      accounts = accounts.filter((a) => a.id !== p.id);
      return accounts;
    case "workspaces":
      return workspaces;
    case "create_dest":
    {
      // The first free folder named for the app in the sample's home folder.
      const first = `/Users/pat/${brand.name}`;
      return { home: "/Users/pat", dest: workspaces.some((w) => w.path === first) ? `${first}-2` : first };
    }
    case "workspace_open":
      workspaces = workspaces.map((w) => ({ ...w, open: w.path === p.path }));
      return workspaces;
    case "workspace_update":
      workspaces = workspaces.map((w) => (w.path === p.path ? { ...w, ...(p.patch as Partial<WorkspaceInfo>) } : w));
      return workspaces;
    case "workspace_forget":
      workspaces = workspaces.filter((w) => w.path !== p.path || w.open);
      return workspaces;
    case "upkeep":
      return upkeep;
    case "upkeep_set":
      upkeep = { ...upkeep, ...(p.patch as Partial<Upkeep>) };
      return upkeep;
    case "upkeep_scan":
      upkeep = { ...upkeep, last: { at: new Date().toISOString(), found: 2, fixed: 1, waiting: 1 } };
      return upkeep;
  }
  return undefined;
}
