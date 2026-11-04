/**
 * Identities & access (Stage 4, item 10), read-only: the shapes the service's `access_identities`,
 * `access_rules`, `access_explain` and `access_activity` return (crates/sy-access/src/screens.rs),
 * and the words the screens show for them. No secret is ever in any of them.
 */

export type PolicyState =
  | { state: "ok" }
  | { state: "missing" }
  | { state: "unreadable"; detail: string };

export type IdentityRow = {
  id: string;
  provider: string;
  class: string;
  account: string | null;
  allowed_here: boolean;
  brokered: boolean;
  status: "ok" | "problem" | "unchecked";
  status_detail: string | null;
  last_used: number | null;
  last_target: string | null;
};
export type IdentitiesView = { policy: PolicyState; device: string | null; identities: IdentityRow[] };

export type RuleRow = { kind: "repo" | "service"; sentence: string; identity: string; class: string | null; specificity: number };
export type PolicyProblem = { severity: "error" | "warning"; message: string };
export type DeviceRow = { id: string; classes: string[]; default: string | null; this_device: boolean };
export type RulesView = { policy: PolicyState; problems: PolicyProblem[]; rules: RuleRow[]; walls: string[]; devices: DeviceRow[] };

export type Step = { step: string; detail: string };
export type Outcome =
  | { outcome: "release"; identity: string; presence: boolean; presence_window_minutes: number | null; override: boolean }
  | { outcome: "refuse"; reason: string; fix: string; wall?: "cross-class" | "off-device" };
export type Decision = { outcome: Outcome; steps: Step[] };

export type AuditEntry = {
  n: number;
  at: number;
  kind: "decide" | "credential" | "connect";
  caller: string;
  role: string;
  surface?: string;
  target: string;
  outcome: "granted" | "refused";
  identity?: string;
  why: string;
  wall?: string;
  overridden: boolean;
};
export type ActivityView = { entries: AuditEntry[]; chain_ok: boolean; chain: string };

/** The tester's question: a repo URL, a service, or a request from outside any repo. */
export type TestKind = "repo" | "service" | "default";

export const PROVIDER_LABEL: Record<string, string> = { github: "GitHub", linear: "Linear", atlassian: "Jira", gitlab: "GitLab" };
export const providerLabel = (p: string) => PROVIDER_LABEL[p] ?? p;

export const STEP_LABEL: Record<string, string> = {
  device: "Device",
  context: "Where",
  classify: "Repo is",
  rule: "Rule",
  walls: "Walls",
  limits: "Limits",
  release: "Released",
  refuse: "Refused",
};

export const WALL_LABEL: Record<string, string> = {
  "cross-class": "Never across classes",
  "off-device": "Never off its devices",
};

/** "3 min ago", "yesterday", or a date: when an identity was last used. */
export function ago(at: number, now = Date.now() / 1000): string {
  const s = Math.max(0, now - at);
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86_400) return `${Math.round(s / 3600)} h ago`;
  if (s < 2 * 86_400) return "yesterday";
  return new Date(at * 1000).toLocaleDateString();
}

/** The program's own name, from the path the caller check recorded. */
export const programName = (path: string) => path.split(/[\\/]/).pop() || path || "unknown program";

export function policyMessage(p: PolicyState): { title: string; body: string } | null {
  if (p.state === "ok") return null;
  if (p.state === "missing") {
    return {
      title: "No access policy on this device yet",
      body: "The rules live in policy.toml in the access process's folder, never in the workspace. Start from docs/stage-4/policy.example.toml, and check it with `sy access check`.",
    };
  }
  return { title: "The access policy doesn't read", body: p.detail };
}
