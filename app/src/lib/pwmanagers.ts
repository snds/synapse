// Password-manager hand-offs for the recovery kit (Stage L item L5.17, screen SY-74). The shell
// finds 1Password's `op`, Bitwarden's `bw` and Lockdown, and hands the kit to one: the kit goes
// from the service straight into the manager, so the page never holds it on this path. The page
// gets back only each manager's state, and the kit's state with the copy recorded. A plain
// browser gets sample data.
import { invoke } from "@tauri-apps/api/core";
import type { KitStatus } from "../generated/KitStatus.ts";
import { recoverySample } from "../mock/recovery.ts";

export type PwManager = "lockdown" | "one-password" | "bitwarden";

/** Where a manager stands on this computer. */
export type PwReach = "ready" | "locked" | "signed-out" | "unavailable" | "missing";

export type PwFound = { manager: PwManager; reach: PwReach };

export const PW_COMMANDS = { managers: "pw_managers", save: "pw_save" } as const;

export interface PwClient {
  managers(): Promise<PwFound[]>;
  /** Keeps a copy of the kit in `manager`; answers with the kit's state. */
  save(manager: PwManager, workspace: string): Promise<KitStatus>;
}

/** The shell answers a refusal with its plain words; the screen shows them as an error. */
const asError = (e: unknown): never => {
  throw e instanceof Error ? e : new Error(String(e));
};

export function shellPw(call: typeof invoke = invoke): PwClient {
  return {
    managers: () => call<PwFound[]>(PW_COMMANDS.managers).catch(asError),
    save: (manager, workspace) => call<KitStatus>(PW_COMMANDS.save, { manager, workspace }).catch(asError),
  };
}

/** Sample answers: 1Password ready, Bitwarden locked, Lockdown without its local channel yet. */
export function samplePw(): PwClient {
  const found: PwFound[] = [
    { manager: "lockdown", reach: "unavailable" },
    { manager: "one-password", reach: "ready" },
    { manager: "bitwarden", reach: "locked" },
  ];
  return {
    managers: async () => found,
    save: async (manager) => {
      const f = found.find((x) => x.manager === manager);
      if (f?.reach === "locked") throw new Error("Bitwarden is locked.");
      if (f?.reach !== "ready") throw new Error(`${managerName(manager)} isn't ready.`);
      return recoverySample("recovery_copy", { place: manager }) as KitStatus;
    },
  };
}

const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const pw: PwClient = IN_APP ? shellPw() : samplePw();

export function manager(found: PwFound[] | undefined, m: PwManager): PwReach {
  return found?.find((f) => f.manager === m)?.reach ?? "missing";
}

/** A save button works when the manager is installed and answers; a locked one says so on click. */
export function canSave(reach: PwReach): boolean {
  return reach === "ready" || reach === "locked" || reach === "signed-out";
}

const NAMES: Record<PwManager, string> = { lockdown: "Lockdown", "one-password": "1Password", bitwarden: "Bitwarden" };

export function managerName(m: PwManager): string {
  return NAMES[m];
}

/** Lockdown's answer to a second approval for a joining device (L5.17, asked from pairing by L5.19). */
export type SecondApproval = "approved" | "refused" | "not-asked";

/**
 * Asks Lockdown for its second approval of a device joining, when it gives one. In a plain browser
 * there is no Lockdown: `not-asked`, and pairing goes ahead on the person's own approval.
 */
export async function secondApproval(ask: { workspace: string; device: string; kind: string; phrase: string }, call: typeof invoke = invoke): Promise<SecondApproval> {
  if (!IN_APP) return "not-asked";
  return call<SecondApproval>("pw_second_approval", ask).catch(asError);
}

/** Whether pairing finishes after the person said the words match: anything but Lockdown's no. */
export const pairingGoesAhead = (a: SecondApproval) => a !== "refused";
