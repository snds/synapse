import type { PrefEntry, Scope } from "@/lib/prefs";
import { applyChoice, differences, putEntry, type BackupChoice, type BackupStatus, type Place } from "@/lib/prefs";
import type { Upkeep } from "@/generated/Upkeep";
import { accountsFrom, type Conduct, type GitAccount, type WorkspaceInfo } from "@/lib/connections";
import { sampleAccess } from "@/mock/access";
import brand from "@brand/brand.json";

/**
 * Settings in a plain browser (D149–D153): every write lands in memory, so each flow can be tried
 * end to end. A reload starts over.
 */
let prefs: PrefEntry[] = [
  { key: "region.language", scope: { kind: "everywhere" }, value: "en-US", device: "laptop", at: 1793000000 },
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

let accounts: GitAccount[] = [
  ...accountsFrom(sampleAccess),
  { id: "gitlab.com/pat-oss", provider: "gitlab", host: "gitlab.com", login: "pat-oss", class: "personal", owners: ["pat-oss"], state: "connected", kept: "The system keychain" },
];
let workspaces: WorkspaceInfo[] = [
  { path: "~/Projects/workspace", name: "workspace", open: true, remote: "github.com/pat/workspace", class: "personal", conduct: "direct-commit", files: 1900 },
  { path: "~/Projects/acme-notes", name: "acme-notes", open: false, remote: "github.com/acme-corp/notes", class: "employer", conduct: "branch-pr-review", files: 214 },
];
/** A workspace Create wrote joins the list, as the service remembers it (X16 fixes). */
export function rememberWorkspace(path: string): void {
  if (workspaces.some((w) => w.path === path)) return;
  const name = path.split(/[\\/]/).filter(Boolean).pop() ?? path;
  workspaces = [...workspaces, { path, name, open: false, remote: null, class: "personal", conduct: "direct-commit", files: 30 }];
}
let upkeep: Upkeep = {
  automatic: true, at: "03:30", network: { github: true, trackers: true }, running: false, starts: true, stopped: null, tools: "ready", refused: null, fix_safe: true,
  last: { at: Date.parse("2026-10-26T03:41:50-07:00") / 1000, notices: ["The full workspace check failed: one link in 08-knowledge points nowhere."] },
  held: [{
    id: "repair-remote-jobs", does: "Reruns GitHub jobs that failed for lack of a machine.", changed: false, network: "github", safety: "writes-remote",
    runs: ["09-tools/job_runs.py --repair"],
  }],
  helper: { on: true, refused: null, outdated: false, problem: null, added: [
    { skill: "slow-sql", on: "2026-10-26", phrases: ["slow database query", "speed up sql"] },
    { skill: "meeting-notes", on: "2026-10-24", phrases: ["write up a call"] },
  ] },
};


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
      // As the service: a new class brings its usual way to publish, unless one is named.
      workspaces = workspaces.map((w) => {
        if (w.path !== p.path) return w;
        const cls = (p.class as string | undefined) ?? w.class ?? "personal";
        const usual: Conduct = cls === "employer" ? "branch-pr-review" : "direct-commit";
        return { ...w, class: cls, conduct: (p.conduct as Conduct | undefined) ?? (cls === w.class && w.conduct ? w.conduct : usual) };
      });
      return workspaces;
    case "workspace_forget":
      workspaces = workspaces.filter((w) => w.path !== p.path || w.open);
      return workspaces;
    case "upkeep":
      return upkeep;
    case "upkeep_set": {
      const { helper, ...patch } = p.patch as Partial<Omit<Upkeep, "helper">> & { helper?: boolean };
      upkeep = { ...upkeep, ...patch, helper: upkeep.helper && { ...upkeep.helper, on: helper ?? upkeep.helper.on } };
      return upkeep;
    }
    case "upkeep_undo":
      upkeep = { ...upkeep, helper: upkeep.helper && { ...upkeep.helper, added: upkeep.helper.added.filter((a) => a.skill !== p.skill) } };
      return upkeep;
    case "upkeep_run":
      upkeep = { ...upkeep, running: true };
      setTimeout(() => { upkeep = { ...upkeep, running: false, last: { at: Date.now() / 1000, notices: [] } }; }, 4_000);
      return upkeep;
  }
  return undefined;
}
