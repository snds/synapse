import type { AccessOverview, Account } from "@/lib/access";

/**
 * The workspace as things a person manages (D150, D153, D278): the workspaces on this device and
 * what each is used for, the accounts each kind uses, and the rule files agents read. The service
 * takes a workspace's changes; an account's arrive with Stage 4's access process. A plain browser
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
  /** The class of workspace this account works in. An account serves one class, so walls hold. */
  class: string;
  /** Owners (orgs or users) whose repos this account reaches, as the workspace's rules route them. */
  owners: string[];
  state: "connected" | "signed-out" | "expired";
  /** Where the token is kept, in words. Never the token. */
  kept: string;
};

const kept = (a: Account) => (a.token === "keychain" ? "The system keychain" : a.token === "plain-file" ? "A plain file (move it to the keychain)" : "Not signed in here");

/** Accounts from the identities' accounts, each in its identity's class. */
export function accountsFrom(access: AccessOverview): GitAccount[] {
  return access.identities.flatMap((i) =>
    i.accounts.map((a) => ({
      id: `${a.host}/${a.login}`,
      provider: providerOf(a.host),
      host: a.host,
      login: a.login,
      class: i.class,
      owners: access.owners.filter((o) => o.host === a.host && o.identities.includes(i.id)).map((o) => o.owner),
      state: a.signed_in ? "connected" : "signed-out",
      kept: kept(a),
    })),
  );
}

/** How changes land in a workspace: straight to the branch, or a pull request someone reviews. */
export type Conduct = "direct-commit" | "branch-pr-review";
export const CONDUCT_WORDS: Record<Conduct, string> = { "direct-commit": "Commit directly", "branch-pr-review": "Open a pull request" };

/**
 * A workspace on this device. `class` says what it is used for (`personal` or `employer`, D278);
 * accounts, commit names and what may leave this computer follow it. Null until it is recorded.
 */
export type WorkspaceInfo = { path: string; name: string; open: boolean; remote: string | null; class: string | null; conduct: Conduct | null; files: number | null };

/** The names and emails commits carry in a workspace of this class: each identity's of the class. */
export const commitsAs = (access: AccessOverview, cls: string): string[] => [
  ...new Set(access.identities.filter((i) => i.class === cls && (i.name || i.email)).map((i) => [i.name, i.email && `<${i.email}>`].filter(Boolean).join(" "))),
];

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

/** The two kinds of network use a nightly step may have. */
export type UpkeepNetwork = "github" | "trackers";

/** What keeps the workspace in shape on this device (D151), in words a person uses. */
export type Upkeep = {
  /** Run upkeep every night, with no window open. */
  automatic: boolean;
  /**
   * When, as "03:30" on this device's clock. Nightly is the only rhythm: the workspace's fallback
   * timer steps in when upkeep hasn't finished in 36 hours, so a weekly one would always lose to it.
   */
  at: string;
  /** What the nightly steps may reach. One saved value on the device, shared with the fallback. */
  network: Record<UpkeepNetwork, boolean>;
  /** Fix what's safe to fix without asking (each fix is backed up and can be undone). */
  fix_safe: boolean;
  last: { at: string; found: number; fixed: number; waiting: number } | null;
};

export const UPKEEP_NETWORK: Record<UpkeepNetwork, string> = { github: "GitHub", trackers: "Issue trackers" };
