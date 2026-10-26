import type { AccessOverview, Resolution } from "@/lib/access";
import type { SetupStatus } from "@/lib/setup";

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

/** Workspace setup in a plain browser: a pin taken from a branch that hasn't merged. */
export const sampleSetup: SetupStatus = {
  declared: true,
  installers: ["pin", "shims", "git-hooks", "identity", "claude-overlay", "claude-permissions", "sandbox-roots", "plugin", "projects-pointer", "home-beacon", "launchd", "mcp"],
  pin: { pinned: "181f8bb1bff1ca4b", checkout: "181f8bb1bff1ca4b", branch: "fix/a-branch", main: "06016739949f42d7", pinned_on_main: false },
  last_scheduled: "2026-10-25T22:11:06Z",
};
