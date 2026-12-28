/**
 * Identities and access, read-only (D146): the shapes the service's `access` and `access_resolve`
 * methods return, and the words the section shows for them. The rules come from the workspace's
 * own tables; this file only says them in plain words.
 */

export type Account = { login: string; host: string; signed_in: boolean; active: boolean; token: "keychain" | "plain-file" | "none" };
export type Identity = { id: string; name: string | null; email: string | null; class: string; accounts: Account[]; push: string | null };
export type Owner = { host: string; owner: string; class: string; profile: string | null; identities: string[] };
export type GhUser = { login: string; plain_token: boolean };
export type GhConfig = { dir: string; source: "default" | "GH_CONFIG_DIR"; found: boolean; hosts: { host: string; active: string | null; users: GhUser[] }[] };
export type Finding = { id: string; severity: "high" | "warn" | "info"; title: string; detail: string; fix: string | null };
export type AccessOverview = {
  declared: boolean;
  problem: string | null;
  resolver: string | null;
  device: { id: string | null; label: string | null; default_identity: string | null; known: boolean; notice: string | null } | null;
  identities: Identity[];
  owners: Owner[];
  unknown_owner: string | null;
  rules: Record<string, unknown>[];
  invariants: { id: string; text: string }[];
  gh: GhConfig[];
  git: { name: string | null; email: string | null; email_class: string | null; helpers: { scope: string; command: string }[]; problem: string | null };
  findings: Finding[];
};

export type Verdict = "ready" | "refused" | "undetermined" | "not-signed-in";
export type Resolution = {
  repo: string;
  family: string;
  verdict: Verdict;
  reasons: string[];
  device: string | null;
  repo_class: string | null;
  profile: string | null;
  rule: string | null;
  identity: string | null;
  account: string | null;
  host: string | null;
  author: { name: string | null; email: string | null } | null;
  credential: string | null;
  signed_in: boolean;
  invariants_hit: string[];
  notice: string | null;
  grant: "none";
};

/** The app families an agent hands work from; `*` lets the resolver detect it. */
export const FAMILIES = [
  { id: "*", label: "Any app" },
  { id: "claude", label: "Claude" },
  { id: "cursor", label: "Cursor" },
  { id: "codex", label: "Codex" },
  { id: "human", label: "You, in a terminal" },
] as const;

const field = (r: Record<string, unknown>, k: string): string | undefined => {
  const v = r[k];
  return typeof v === "string" && v !== "" ? v : typeof v === "boolean" ? String(v) : undefined;
};

/** One identity rule as a sentence: "On personal-mbp, any app → snds; a mismatch is flagged." */
export function ruleSentence(r: Record<string, unknown>): string {
  const device = field(r, "device");
  const family = field(r, "family");
  const repoClass = field(r, "repo_class");
  const where = !device || device === "*" ? "On any device" : `On ${device}`;
  const who = !family || family === "*" ? "any app" : family;
  const repos = repoClass ? `, in ${repoClass} repos` : "";
  const parts = [`${where}, ${who}${repos} → ${field(r, "identity") ?? "no identity"}`];
  if (field(r, "overridable") === "false") parts.push("never overridden");
  if (field(r, "mismatch") === "flag") parts.push("a mismatch is flagged");
  const suppress = field(r, "override_suppresses");
  if (suppress) parts.push(`an override applies to ${suppress.replace(/-/g, " ")}`);
  return parts.join("; ") + ".";
}

/** The fields a rule has that its sentence doesn't say, for the curious. */
export function ruleExtras(r: Record<string, unknown>): [string, string][] {
  const said = new Set(["id", "device", "family", "repo_class", "identity", "overridable", "mismatch", "override_suppresses"]);
  return Object.entries(r)
    .filter(([k]) => !said.has(k))
    .map(([k, v]) => [k, typeof v === "string" ? v : JSON.stringify(v)]);
}

/** A resolution's headline, in the words a person reads first. */
export function verdictText(r: Resolution): string {
  switch (r.verdict) {
    case "ready":
      return `${r.identity} as ${r.account} on ${r.host}`;
    case "not-signed-in":
      return `${r.identity}, but ${r.account} isn't signed in here`;
    case "refused":
      return `Refused by a wall (${r.invariants_hit.join(", ")})`;
    default:
      return "No connection: the rules don't decide this repo";
  }
}

/** Where an account's token lives, never the token. */
export function tokenPlace(a: Account): string {
  if (a.token === "keychain") return "Token in the system keychain";
  if (a.token === "plain-file") return "Token in a plain file";
  return "Not signed in here";
}

/** Findings, most severe first, keeping the service's order within a severity. */
export function bySeverity(findings: Finding[]): Finding[] {
  const rank = { high: 0, warn: 1, info: 2 } as const;
  return findings.map((f, i) => [f, i] as const).sort((a, b) => rank[a[0].severity] - rank[b[0].severity] || a[1] - b[1]).map(([f]) => f);
}
