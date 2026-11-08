import type { Attempt, IdentitiesClient, IdentitiesState, IdentityState } from "../lib/identities.ts";

/**
 * Identities in a plain browser: one personal GitHub identity to connect (its code shows, then it
 * connects after a few seconds), one connected Linear workspace, and an employer identity whose
 * class waits for you to confirm it's you. Nothing here is a real token.
 */
export function sampleIdentities(signIn = 6000): IdentitiesClient {
  const rows: IdentityState[] = [
    { id: "gh-personal", token: "none", expires_at: null, renews: false, ssh: "agent", connect_by: "github-app", cannot_connect: null, attempt: null },
    { id: "gh-employer", token: "locked", expires_at: null, renews: false, ssh: "none", connect_by: null, cannot_connect: "name its GitHub App in the policy (github_app = \"<client id>\" under gh-employer), or sign in from your terminal with sy-access signin gh-employer --from-gh", attempt: null },
    { id: "linear-personal", token: "kept", expires_at: Math.floor(Date.now() / 1000) + 3600, renews: true, ssh: "none", connect_by: "browser", cannot_connect: null, attempt: null },
    { id: "jira-employer", token: "none", expires_at: null, renews: false, ssh: "none", connect_by: null, cannot_connect: "no MCP server is known for atlassian; name it in services.toml", attempt: null },
  ];
  const view = (): IdentitiesState => ({ reach: "ready", reason: null, fix: null, identities: rows.map((r) => ({ ...r })) });
  const row = (id: string) => rows.find((r) => r.id === id);
  return {
    state: async () => view(),
    connect: async (id) => {
      const r = row(id);
      if (!r) throw new Error(`no identity ${id} in the policy`);
      if (!r.connect_by) return (r.attempt = { state: "failed", reason: r.cannot_connect ?? "can't connect" });
      const a: Attempt = r.connect_by === "github-app"
        ? { state: "code", code: "WDJB-MJHT", page: "https://github.com/login/device", expires_at: Math.floor(Date.now() / 1000) + 900 }
        : { state: "browser", url: "https://mcp.linear.app/authorize" };
      r.attempt = a;
      setTimeout(() => {
        r.attempt = { state: "done", account: "snds" };
        r.token = "kept";
        r.renews = true;
      }, signIn);
      return a;
    },
    forget: async (id) => {
      const r = row(id);
      if (!r) throw new Error(`no identity ${id} in the policy`);
      const had = { identity: id, token: r.token !== "none", ssh_key: r.ssh !== "none" };
      Object.assign(r, { token: "none", ssh: "none", renews: false, expires_at: null, attempt: null });
      return had;
    },
  };
}
