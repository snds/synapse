// Connect, reconnect and remove identities (Stage 4 item 10, D210). The shell asks the access
// process itself, as its `ui` role, and the access process runs each sign-in, so no token reaches
// the page. This file holds the view, the words for it, and the client over the shell's three
// commands; a plain browser gets sample data.
import { queryOptions } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import type { Reach } from "./approvals.ts";
import { sampleIdentities } from "../mock/identities.ts";

/** Where one identity's sign-in is. */
export type Attempt =
  | { state: "code"; code: string; page: string; expires_at: number }
  | { state: "browser"; url: string }
  | { state: "done"; account: string }
  | { state: "failed"; reason: string };

/** One identity on this device: whether a token and an SSH key are here, never their values. */
export type IdentityState = {
  id: string;
  /** `kept` in the vault, `held` in memory only, `locked` (its class needs you present), or `none`. */
  token: "kept" | "held" | "locked" | "none";
  expires_at: number | null;
  renews: boolean;
  /** `kept` in the vault, `agent` (only its public key here; the key is in your own agent), or `none`. */
  ssh: "kept" | "agent" | "none";
  connect_by: "github-app" | "browser" | null;
  /** Why the app can't connect it, and what to do. */
  cannot_connect: string | null;
  attempt: Attempt | null;
};

export type IdentitiesState = {
  reach: Reach;
  reason: string | null;
  fix: string | null;
  identities: IdentityState[];
};

export const IDENTITY_COMMANDS = { state: "identities_state", connect: "identity_connect", forget: "identity_forget" } as const;

export interface IdentitiesClient {
  state(): Promise<IdentitiesState>;
  connect(identity: string): Promise<Attempt>;
  forget(identity: string): Promise<{ identity: string; token: boolean; ssh_key: boolean }>;
}

export function shellIdentities(call: typeof invoke = invoke): IdentitiesClient {
  return {
    state: () => call<IdentitiesState>(IDENTITY_COMMANDS.state),
    connect: (identity) => call<Attempt>(IDENTITY_COMMANDS.connect, { identity }),
    forget: (identity) => call(IDENTITY_COMMANDS.forget, { identity }),
  };
}

const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const identities: IdentitiesClient = IN_APP ? shellIdentities() : sampleIdentities();

/** Whether any sign-in is waiting for you, so the page looks again soon. */
export function waitingForYou(s: IdentitiesState | undefined): boolean {
  return !!s?.identities.some((i) => i.attempt?.state === "code" || i.attempt?.state === "browser");
}

export const identitiesStateQuery = queryOptions({
  queryKey: ["identities_state"],
  queryFn: () => identities.state(),
  refetchInterval: (q) => (waitingForYou(q.state.data) ? 2000 : false),
  staleTime: 15_000,
});

/** What the token part of a row says. */
export function tokenWords(i: Pick<IdentityState, "token" | "expires_at" | "renews">, now = Date.now()): string {
  switch (i.token) {
    case "none":
      return "Not connected on this device";
    case "locked":
      return "Kept, locked until you confirm it's you";
    case "held":
      return "Connected until the access process stops";
    case "kept": {
      if (i.renews) return "Connected, renews itself";
      if (i.expires_at === null) return "Connected";
      const days = Math.floor((i.expires_at * 1000 - now) / 86_400_000);
      if (days < 0) return "Expired: reconnect it";
      return days === 0 ? "Connected, expires today" : `Connected, expires in ${days} day${days === 1 ? "" : "s"}`;
    }
  }
}

/** What the SSH part of a row says, or nothing when there's no key. */
export function sshWords(ssh: IdentityState["ssh"]): string | null {
  return ssh === "kept" ? "SSH key kept here" : ssh === "agent" ? "SSH key in your own agent" : null;
}

/** The button: Connect when there's nothing here, Reconnect otherwise. */
export function connectLabel(i: Pick<IdentityState, "token">): "Connect" | "Reconnect" {
  return i.token === "none" ? "Connect" : "Reconnect";
}

/** What the confirmation for Remove says. */
export function removeText(i: Pick<IdentityState, "id" | "token" | "ssh">): string {
  const parts = [i.token !== "none" ? "its token" : null, i.ssh !== "none" ? "its SSH key" : null].filter(Boolean);
  const what = parts.length ? parts.join(" and ") : "anything kept for it";
  return `This forgets ${what} on this device. Your rules don't change, and you can connect it again later.`;
}

/** Whether Remove has anything to remove. */
export function removable(i: Pick<IdentityState, "token" | "ssh">): boolean {
  return i.token !== "none" || i.ssh !== "none";
}
