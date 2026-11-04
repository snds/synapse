import type { AccessOverview, Resolution } from "@/lib/access";
import type { ActivityView, Decision, IdentitiesView, RulesView } from "@/lib/access-screens";
import type { SetupPlan, SetupStatus } from "@/lib/setup";

/** Personas & access in a plain browser (D146): a made-up person with a personal and an employer identity. */
export const sampleAccess: AccessOverview = {
  declared: true,
  problem: null,
  resolver: "09-tools/profile_resolve.py",
  device: { id: "laptop", label: "Personal laptop", default_identity: "pat", known: true, notice: null },
  identities: [
    {
      id: "pat", name: "Pat Example", email: "pat@example.com", class: "personal", push: "https · gh-route",
      accounts: [{ login: "pat", host: "github.com", signed_in: true, active: true, token: "keychain" }],
    },
    {
      id: "acme", name: "Pat Example", email: "pat@acme.example", class: "employer", push: "https · gh-route",
      accounts: [{ login: "pat-acme", host: "github.com", signed_in: false, active: false, token: "none" }],
    },
  ],
  owners: [
    { host: "github.com", owner: "pat", class: "personal", profile: "personal-solo", identities: ["pat"] },
    { host: "github.com", owner: "acme-corp", class: "employer", profile: "employer-reviewed", identities: ["acme"] },
  ],
  unknown_owner: "employer-reviewed",
  rules: [
    { id: "R1", family: "claude", device: "*", repo_class: "personal", identity: "pat", overridable: false },
    { id: "R2", family: "*", device: "laptop", identity: "pat", mismatch: "flag" },
  ],
  invariants: [
    { id: "I1", text: "A personal identity never authors or commits on an employer repo, on any path." },
    { id: "I2", text: "An agent publishes to an employer repo only through a feature branch and a human-reviewed pull request." },
  ],
  gh: [{ dir: "~/.config/gh", source: "default", found: true, hosts: [{ host: "github.com", active: "pat", users: [{ login: "pat", plain_token: false }] }] }],
  git: {
    name: "Pat Example", email: "pat@example.com", email_class: "personal", problem: null,
    helpers: [{ scope: "https://github.com", command: "!gh auth git-credential" }],
  },
  findings: [
    {
      id: "not-signed-in:pat-acme", severity: "warn", title: "pat-acme isn't signed in to gh on this device",
      detail: "The rules route github.com/acme-corp repos to acme (employer). Until pat-acme signs in here, those repos get no credential on this device.",
      fix: "gh auth login --hostname github.com, then gh auth switch --hostname github.com --user pat",
    },
    {
      id: "helper-not-routed", severity: "warn", title: "git over HTTPS isn't routed by owner",
      detail: "git's global helper for github.com is `!gh auth git-credential`, so a push from a terminal gets pat's token whatever the repo's owner. The workspace's route (git-credential-ws) picks the account from the owner.",
      fix: null,
    },
  ],
};

export function sampleResolve(p: Record<string, unknown>): Resolution {
  const repo = String(p.repo ?? "");
  const family = String(p.family ?? "*");
  const owner = repo.replace(/^https?:\/\/[^/]+\//, "").split("/").filter(Boolean).at(-2) ?? "";
  const base: Resolution = {
    repo, family, verdict: "undetermined", reasons: [], device: "laptop", repo_class: null, profile: null, rule: null, identity: null,
    account: null, host: "github.com", author: null, credential: null, signed_in: false, invariants_hit: [], notice: null, grant: "none",
  };
  if (owner === "pat") {
    return {
      ...base, verdict: "ready", repo_class: "personal", profile: "personal-solo", rule: "R1", identity: "pat", account: "pat",
      author: { name: "Pat Example", email: "pat@example.com" }, credential: "https · gh-route", signed_in: true,
    };
  }
  if (owner === "acme-corp") {
    return {
      ...base, verdict: "not-signed-in", repo_class: "employer", profile: "employer-reviewed", rule: "R2", identity: "acme", account: "pat-acme",
      author: { name: "Pat Example", email: "pat@acme.example" }, credential: "https · gh-route", reasons: ["pat-acme isn't signed in to gh on this device"],
    };
  }
  return { ...base, repo_class: "unknown", reasons: ["the repo's owner class is unknown: no rule names its owner, so no identity is chosen"] };
}

/** Workspace setup in a plain browser: a pin taken from a branch that hasn't merged, and two requests. */
export const sampleSetup: SetupStatus = {
  declared: true,
  approvals: true,
  installers: ["pin", "shims", "git-hooks", "identity", "claude-overlay", "claude-permissions", "sandbox-roots", "plugin", "projects-pointer", "home-beacon", "launchd", "mcp"],
  pin: { pinned: "181f8bb1bff1ca4b", checkout: "181f8bb1bff1ca4b", branch: "fix/a-branch", main: "06016739949f42d7", pinned_on_main: false },
  last_scheduled: "2026-10-25T22:11:06Z",
  fingerprint: "f1",
  requests: [
    { id: "req-2", installer: "projects-pointer", arg: null, action: "install", why: "The Projects pointer drifted from the workspace's copy.", from: "codex", created: 1793040000, state: "waiting", note: null },
    { id: "req-1", installer: "plugin", arg: null, action: "install", why: "Hooks plugin is behind.", from: "claude", created: 1793030000, state: "applied", note: "installed by standing permission" },
  ],
  permissions: [{ installer: "plugin", fingerprint: "f1", granted: 1793000000 }],
  runs: [{ at: 1793030030, label: "--install-plugin", by: "standing", request: "req-1", exit_code: 0, ok: true, output: "installed" }],
};

export function samplePlan(p: Record<string, unknown>): SetupPlan {
  const name = String(p.name ?? "");
  const label = `--${p.action ?? "install"}-${name}${p.arg ? `=${p.arg}` : ""}`;
  const text = `--- ~/Projects/AGENTS.md\n+++ ~/Projects/AGENTS.md\n@@ -1,3 +1,3 @@\n # ~/Projects — machine-local pointer\n-Repos live here; the contract is ./Workspace/AGENTS.md.\n+Repos live here; the contract is ./workspace/AGENTS.md.\n`;
  const backed = ["plugin", "projects-pointer", "home-beacon", "user-skills", "launchd"].includes(name);
  return { label, action: String(p.action ?? "install"), changes: true, risk: backed ? "backed-up" : "walls", plan_sha: "a".repeat(64), text };
}

// Identities & access (Stage 4, item 10) in a plain browser: the same made-up person.
const sampleNow = Math.floor(Date.parse("2026-11-04T12:00:00Z") / 1000);

export const sampleIdentities: IdentitiesView = {
  policy: { state: "ok" },
  device: "laptop",
  identities: [
    { id: "gh-pat", provider: "github", class: "personal", account: "pat", allowed_here: true, brokered: true, status: "ok", status_detail: null, last_used: sampleNow - 420, last_target: "https://github.com/pat/app.git" },
    { id: "linear-pat", provider: "linear", class: "personal", account: "pat", allowed_here: true, brokered: true, status: "unchecked", status_detail: null, last_used: null, last_target: null },
    { id: "gh-acme", provider: "github", class: "employer", account: "pat-acme", allowed_here: false, brokered: false, status: "problem", status_detail: "gh can't sign in to github.com as pat-acme: The token in keyring is invalid.", last_used: null, last_target: null },
  ],
};

export const sampleRules: RulesView = {
  policy: { state: "ok" },
  problems: [{ severity: "warning", message: "identity linear-pat is unreachable: no route or device default uses it (only `sy as` could)" }],
  rules: [
    { kind: "repo", sentence: "Repos owned by acme-corp on github.com → gh-acme", identity: "gh-acme", class: "employer", specificity: 2 },
    { kind: "repo", sentence: "Repos owned by pat on github.com → gh-pat", identity: "gh-pat", class: "personal", specificity: 2 },
    { kind: "service", sentence: "Jira in repos owned by acme-corp on github.com → jira-acme", identity: "jira-acme", class: "employer", specificity: 2 },
  ],
  walls: [
    "Never: an identity is never used in a repo of another class.",
    "Never: an identity is never released on a device that doesn't allow its class.",
    "A repo with any remote of a class other than personal belongs to that class, all of it.",
  ],
  devices: [
    { id: "laptop", classes: ["personal"], default: "gh-pat", this_device: true },
    { id: "work-laptop", classes: ["personal", "employer"], default: "gh-pat", this_device: false },
  ],
};

export function sampleExplain(p: Record<string, unknown>): Decision {
  const value = String(p.value ?? "");
  const employer = value.includes("acme-corp");
  return employer
    ? {
        outcome: { outcome: "refuse", reason: "gh-acme is employer, which laptop doesn't hold", fix: "use a device that allows employer", wall: "off-device" },
        steps: [
          { step: "device", detail: "laptop allows personal" },
          { step: "context", detail: `not in a repo; the target ${value} is the context` },
          { step: "classify", detail: "the repo is employer" },
          { step: "rule", detail: "github.com/acme-corp/* → gh-acme" },
          { step: "refuse", detail: "gh-acme is employer, which laptop doesn't hold" },
        ],
      }
    : {
        outcome: { outcome: "release", identity: "gh-pat", presence: false, presence_window_minutes: null, override: false },
        steps: [
          { step: "device", detail: "laptop allows personal" },
          { step: "context", detail: `not in a repo; the target ${value || "github.com/pat/app"} is the context` },
          { step: "classify", detail: "the repo is personal" },
          { step: "rule", detail: "github.com/pat/* → gh-pat" },
          { step: "walls", detail: "neither wall is crossed" },
          { step: "release", detail: "gh-pat" },
        ],
      };
}

export const sampleActivity: ActivityView = {
  chain_ok: true,
  chain: "The chain holds: 3 entries, none changed or removed.",
  entries: [
    { n: 2, at: sampleNow - 3600, kind: "credential", caller: "/Users/pat/bin/sy", role: "helper", surface: "terminal", target: "https://github.com/pat/leak.git", outcome: "refused", why: "gh-pat is personal, and this repo is employer", wall: "cross-class", overridden: false },
    { n: 3, at: sampleNow - 420, kind: "credential", caller: "/Users/pat/bin/sy", role: "helper", surface: "terminal", target: "https://github.com/pat/app.git", outcome: "granted", identity: "gh-pat", why: "github.com/pat/* → gh-pat", overridden: false },
    { n: 1, at: sampleNow - 7200, kind: "credential", caller: "/Users/pat/bin/sy", role: "helper", surface: "terminal", target: "https://github.com/pat/site.git", outcome: "granted", identity: "gh-pat", why: "github.com/pat/* → gh-pat", overridden: false },
  ],
};
