// Updates (U4, the local channel): the shell offers a newer build, and you choose when to restart
// into it. This file holds what the command palette and the rail offer for each state, and the
// client over the shell's commands. Settings → About draws unicron's update rows.
import { queryOptions, type QueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { IconName } from "@unicron/ui";
import { canCheckForUpdates, type UpdateStatus } from "@unicron/ui/update-status";
import { sampleUpdates } from "../mock/updates.ts";

// The status and its words are unicron's (`@unicron/ui`, update-status; 1.0's words): the same type, the
// same status line and the same "can check" rule in every app. Only the client and the palette's
// offers live here.
export type { UpdateChannel, UpdateState, UpdateStatus } from "@unicron/ui/update-status";

/** The shell's commands, and the event every change arrives on. */
export const UPDATE_COMMANDS = {
  status: "update_status",
  check: "update_check",
  restart: "update_restart",
  auto: "update_auto_set",
  reload: "app_reload",
} as const;
export const UPDATE_EVENT = "sy:update";

/** What the page can ask of the shell's updater. */
export interface UpdateClient {
  status(): Promise<UpdateStatus>;
  /** Checks now. The outcome arrives through `onStatus`. */
  check(): Promise<unknown>;
  /** Installs the ready build and restarts the app and its background service. */
  restart(): Promise<unknown>;
  /** The "Check for updates automatically" switch. */
  setAuto(on: boolean): Promise<unknown>;
  /** Closes and reopens the app and its background service. */
  reload(): Promise<unknown>;
  /** Every change; resolves to the unsubscribe. */
  onStatus(handler: (s: UpdateStatus) => void): Promise<() => void>;
}

/** The client over the shell's commands and event. */
export function shellUpdates(call: typeof invoke = invoke, on: typeof listen = listen): UpdateClient {
  return {
    status: () => call<UpdateStatus>(UPDATE_COMMANDS.status),
    check: () => call(UPDATE_COMMANDS.check),
    restart: () => call(UPDATE_COMMANDS.restart),
    setAuto: (on) => call(UPDATE_COMMANDS.auto, { on }),
    reload: () => call(UPDATE_COMMANDS.reload),
    onStatus: (handler) => on<UpdateStatus>(UPDATE_EVENT, (e) => handler(e.payload)),
  };
}

const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** The page's one client: the shell's in the app, sample data in a plain browser. */
export const updates: UpdateClient = IN_APP ? shellUpdates() : sampleUpdates();

/** Whether a command's answer is a status, so the screens can take it before its event arrives. */
export const isStatus = (v: unknown): v is UpdateStatus => !!v && typeof v === "object" && "state" in v && "channel" in v;

export const updateStatusQuery = queryOptions({ queryKey: ["update_status"], queryFn: () => updates.status(), staleTime: Infinity });

/** Keeps the status current from the shell's events. */
export function followUpdates(queries: QueryClient, client: UpdateClient = updates): void {
  void client.onStatus((s) => queries.setQueryData(updateStatusQuery.queryKey, s));
}

export type UpdateAction = "check" | "restart" | "reload";

/** Runs one action through a client. */
export function runUpdate(client: UpdateClient, action: UpdateAction): Promise<unknown> {
  return action === "check" ? client.check() : action === "restart" ? client.restart() : client.reload();
}

/** A command the palette offers. */
export type UpdateOffer = { id: string; label: string; detail: string; icon: IconName; action: UpdateAction };

/** The palette's update commands: Check while it can, Restart when a build is ready, and Reload always. */
export function updateOffers(s: UpdateStatus | undefined): UpdateOffer[] {
  const offers: UpdateOffer[] = [];
  if (s && canCheckForUpdates(s)) offers.push({ id: "update-check", label: "Check for updates", detail: "About", icon: "renew", action: "check" });
  if (s?.state === "ready") offers.push({ id: "update-restart", label: "Restart to update", detail: "A new build is ready", icon: "restart", action: "restart" });
  offers.push({ id: "app-reload", label: "Reload app", detail: "Close and reopen the app and its background service", icon: "restart", action: "reload" });
  return offers;
}

/** Whether the rail marks Settings: only when a build is ready. */
export function updateBadge(s: UpdateStatus | undefined): boolean {
  return s?.state === "ready";
}

/** The plain words for a thrown error. */
export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : typeof e === "string" ? e : "That didn't work.";
}
