// When Synapse's access locks (D289): the setting in Device and security. The shell asks the access
// process as its `ui` role, so an agent can't change it; a plain browser gets sample data.
import { queryOptions } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import type { Reach } from "./approvals.ts";

export type LockWhen = "sleep" | "screen" | "never";

export type AccessLock = {
  reach: Reach;
  reason: string | null;
  fix: string | null;
  /** False where the access process can't tell that the computer locked: the setting is hidden. */
  supported: boolean;
  when: LockWhen | null;
};

export const LOCK_CHOICES: { value: LockWhen; label: string }[] = [
  { value: "sleep", label: "When the computer sleeps" },
  { value: "screen", label: "When the screen locks" },
  { value: "never", label: "Never" },
];

/** What a choice costs, said only for the one that stops work you may expect to go on. */
export function lockNote(when: LockWhen | null): string | null {
  return when === "screen" ? "Agents can't use your connected accounts while the screen is locked." : null;
}

export const LOCK_COMMANDS = { state: "access_lock_state", set: "access_lock_set" } as const;

export interface AccessLockClient {
  state(): Promise<AccessLock>;
  set(when: LockWhen): Promise<void>;
}

export function shellAccessLock(call: typeof invoke = invoke): AccessLockClient {
  return {
    state: () => call<AccessLock>(LOCK_COMMANDS.state),
    set: (when) => call<void>(LOCK_COMMANDS.set, { when }),
  };
}

export function sampleAccessLock(): AccessLockClient {
  let when: LockWhen = "sleep";
  return {
    state: async () => ({ reach: "ready", reason: null, fix: null, supported: true, when }),
    set: async (w) => { when = w; },
  };
}

const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const accessLock: AccessLockClient = IN_APP ? shellAccessLock() : sampleAccessLock();

export const accessLockQuery = queryOptions({ queryKey: ["access_lock"], queryFn: () => accessLock.state() });
