import type { AccessOverview, Account, Identity } from "@/lib/access";

/**
 * The workspace as things a person manages (D150, D153): personas, the accounts each one uses,
 * the workspaces on this device, and the rule files agents read. Today the engine reports these
 * through `access` and `files`; the writes arrive with Stage 4's access process. A plain browser
 * answers every call from sample data, writes included, so the flows can be tried end to end.
 */

/** A source of repos, with as many accounts as you have (two GitHub logins is normal). */
export type Provider = "github" | "gitlab" | "bitbucket" | "azure" | "other";

export const PROVIDERS: Record<Provider, { label: string; host: string; icon: "code" | "cube" | "cloud" | "bare-metal-server"; scopes: string }> = {
  github: { label: "GitHub", host: "github.com", icon: "code", scopes: "Repos, pull requests, issues and Actions" },
  gitlab: { label: "GitLab", host: "gitlab.com", icon: "cube", scopes: "Projects, merge requests and pipelines" },
  bitbucket: { label: "Bitbucket", host: "bitbucket.org", icon: "cloud", scopes: "Repos and pull requests" },
  azure: { label: "Azure DevOps", host: "dev.azure.com", icon: "cloud", scopes: "Repos and pull requests" },
  other: { label: "Self-hosted Git", host: "", icon: "bare-metal-server", scopes: "Any Git server you reach over HTTPS or SSH" },
};

export function providerOf(host: string): Provider {
  if (host === "github.com" || host.startsWith("github.")) return "github";
  if (host === "gitlab.com" || host.startsWith("gitlab.")) return "gitlab";
  if (host === "bitbucket.org" || host.startsWith("bitbucket.")) return "bitbucket";
  if (host === "dev.azure.com" || host.endsWith(".visualstudio.com")) return "azure";
  return "other";
}

/** One signed-in account at one provider: an instance of that integration. */
export type GitAccount = {
  id: string;
  provider: Provider;
  host: string;
  login: string;
  /** The persona this account works for. An account serves one persona, so walls hold. */
  persona: string | null;
  /** Owners (orgs or users) whose repos this account reaches, as the workspace's rules route them. */
  owners: string[];
  state: "connected" | "signed-out" | "expired";
  /** Where the token is kept, in words. Never the token. */
  kept: string;
};

/** A persona: one side of your life, with the name and email it commits under and the accounts it uses. */
export type Persona = {
  id: string;
  label: string;
  kind: "personal" | "employer" | "client" | "other";
  name: string | null;
  email: string | null;
  /** How strict work under this persona is: direct commits, or branch and review. */
  conduct: "direct" | "reviewed";
  color: "blue" | "green" | "amber" | "violet" | "rose";
};

export const PERSONA_KINDS: Record<Persona["kind"], { label: string; icon: "user" | "portfolio" | "partnership" | "categories" }> = {
  personal: { label: "Personal", icon: "user" },
  employer: { label: "Employer", icon: "portfolio" },
  client: { label: "Client", icon: "partnership" },
  other: { label: "Other", icon: "categories" },
};

const kept = (a: Account) => (a.token === "keychain" ? "The system keychain" : a.token === "plain-file" ? "A plain file (move it to the keychain)" : "Not signed in here");

/** Personas from the workspace's identities: each identity is one persona until personas are their own table. */
export function personasFrom(access: AccessOverview): Persona[] {
  return access.identities.map((i: Identity, n) => {
    const owner = access.owners.find((o) => o.identities.includes(i.id));
    return {
      id: i.id,
      label: i.class === "employer" ? (owner?.owner ?? i.id) : "Personal",
      kind: i.class === "employer" ? "employer" : i.class === "personal" ? "personal" : "other",
      name: i.name,
      email: i.email,
      conduct: owner?.profile === "employer-reviewed" || i.class === "employer" ? "reviewed" : "direct",
      color: (["blue", "amber", "green", "violet", "rose"] as const)[n % 5],
    };
  });
}

/** Accounts from the identities' accounts, each tied to the persona that owns it. */
export function accountsFrom(access: AccessOverview): GitAccount[] {
  return access.identities.flatMap((i) =>
    i.accounts.map((a) => ({
      id: `${a.host}/${a.login}`,
      provider: providerOf(a.host),
      host: a.host,
      login: a.login,
      persona: i.id,
      owners: access.owners.filter((o) => o.host === a.host && o.identities.includes(i.id)).map((o) => o.owner),
      state: a.signed_in ? "connected" : "signed-out",
      kept: kept(a),
    })),
  );
}

/** A workspace on this device. */
export type WorkspaceInfo = { path: string; name: string; open: boolean; remote: string | null; persona: string | null; files: number | null };

export const workspaceName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? "Workspace";

/**
 * The rule files agents read, grouped the way a person thinks of them. Each is plain Markdown in
 * the workspace, so it opens in the editor like any other file.
 */
export type RuleGroup = { id: string; label: string; note: string; match: (path: string) => boolean };
export const RULE_GROUPS: RuleGroup[] = [
  { id: "contract", label: "Every agent", note: "Read first by Claude, Cursor, Codex and any other agent.", match: (p) => /(^|\/)(AGENTS\.md|llms\.txt)$/.test(p) },
  { id: "apps", label: "One app only", note: "What a single app adds on top: Claude, Cursor, Copilot, Gemini.", match: (p) => /(^|\/)(CLAUDE\.md|GEMINI\.md|\.cursorrules|copilot-instructions\.md)$|\.cursor\/rules\/.+\.mdc?$/.test(p) },
  { id: "you", label: "How you like to work", note: "Your preferences: tone, plain language, how to hand you commands.", match: (p) => /^04-preferences\/.+\.md$/.test(p) },
  { id: "facts", label: "Facts every session needs", note: "Short, always-loaded context.", match: (p) => /CRITICAL_FACTS\.md$/.test(p) },
];

export function ruleFiles(paths: string[]): { group: RuleGroup; paths: string[] }[] {
  return RULE_GROUPS.map((group) => ({ group, paths: paths.filter(group.match).sort() })).filter((g) => g.paths.length > 0);
}

/** What keeps the workspace in shape on this device (D151), in words a person uses. */
export type Upkeep = {
  /** Run upkeep on a schedule, with no window open. */
  automatic: boolean;
  schedule: "hourly" | "daily" | "weekly";
  /** Fix what's safe to fix without asking (each fix is backed up and can be undone). */
  fix_safe: boolean;
  last: { at: string; found: number; fixed: number; waiting: number } | null;
};

export const SCHEDULES: Record<Upkeep["schedule"], string> = { hourly: "Every hour", daily: "Once a day", weekly: "Once a week" };
