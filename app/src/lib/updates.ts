// Updates (U4, the local channel): the shell offers a newer build, and you choose when to restart
// into it. This file holds the status the shell reports, the words for it, what Settings → About,
// the command palette and the rail offer for each state, and the client over the shell's commands.
import { queryOptions, type QueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { IconName } from "@unicron/ui";
import { sampleUpdates } from "../mock/updates.ts";

export type UpdateState = "idle" | "checking" | "up_to_date" | "downloading" | "ready" | "available" | "failed";

/** Where updates come from: the web feed's two channels, or builds made on this Mac. */
export type UpdateChannel = "main" | "stable" | "local";

/** Where an update stands, as the shell reports it (the update kit's `UpdateStatus`). Plain words, nothing secret. */
export type UpdateStatus = {
  /** The running version. */
  version: string;
  channel: UpdateChannel;
  /** Whether this build checks for updates at all. */
  enabled: boolean;
  /** Why it doesn't, in one line. */
  off: string | null;
  /** The "Check automatically" switch. */
  auto_check: boolean;
  state: UpdateState;
  /** 0 to 99 while downloading. */
  percent: number | null;
  /** The newer version (downloading, ready, available). */
  offered: string | null;
  /** What went wrong, in plain words (failed). */
  error: string | null;
  /** Where to get the newer build by hand (available). */
  link: string | null;
  /** Why the app points there instead of updating itself (available). */
  link_why: string | null;
  /** The last check was asked for (a button or the palette). */
  asked: boolean;
};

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
  /** The "Check automatically" switch. */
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

/** The one status line under "Check for updates". */
/** When the automatic check runs, for the switch's description: the local channel looks every five minutes. */
export function autoCheckWhen(s: Pick<UpdateStatus, "channel">): string {
  return s.channel === "local" ? "When the app opens, and every five minutes." : "When the app opens, and every six hours.";
}

export function updateLine(s: UpdateStatus, appName: string): string {
  if (!s.enabled) return s.off ?? "Updates are off in this build.";
  switch (s.state) {
    case "idle":
      if (!s.auto_check) return "Automatic checks are off. Check whenever you like.";
      // The local channel looks for this Mac's newest build every five minutes, as often as the rebuild runs.
      return s.channel === "local"
        ? `${appName} looks for a new build from this Mac every five minutes.`
        : `${appName} checks for updates when it opens and every six hours.`;
    case "checking":
      return "Checking for updates…";
    case "up_to_date":
      return `${appName} is up to date.`;
    case "downloading":
      return `Downloading the update… ${s.percent ?? 0}%`;
    case "ready":
      return "A new build is ready. Restart to update, or it installs when you quit.";
    case "available":
      return `A newer build is out. ${s.link_why ?? ""}`.trim();
    case "failed":
      return s.error ?? "The update didn't work.";
  }
}

/** Where updates come from, as Settings names it. */
export function channelName(s: Pick<UpdateStatus, "channel">): string {
  return s.channel === "local" ? "builds made on this Mac" : s.channel === "main" ? "main channel (every merged change)" : "stable channel";
}

/** Whether "Check for updates" can be pressed now. */
export function canCheck(s: UpdateStatus): boolean {
  return s.enabled && s.state !== "checking" && s.state !== "downloading";
}

export type UpdateAction = "check" | "restart" | "reload";

/** What Settings → About shows for a status. */
export function aboutControls(s: UpdateStatus): { check: { disabled: boolean }; restart: boolean; reload: boolean; auto: boolean } {
  return { check: { disabled: !canCheck(s) }, restart: s.state === "ready", reload: s.state !== "ready", auto: s.enabled };
}

/** Runs one action through a client. */
export function runUpdate(client: UpdateClient, action: UpdateAction): Promise<unknown> {
  return action === "check" ? client.check() : action === "restart" ? client.restart() : client.reload();
}

/** A command the palette offers. */
export type UpdateOffer = { id: string; label: string; detail: string; icon: IconName; action: UpdateAction };

/** The palette's update commands: Check while it can, Restart when a build is ready, and Reload always. */
export function updateOffers(s: UpdateStatus | undefined): UpdateOffer[] {
  const offers: UpdateOffer[] = [];
  if (s && canCheck(s)) offers.push({ id: "update-check", label: "Check for updates", detail: "About", icon: "refresh", action: "check" });
  if (s?.state === "ready") offers.push({ id: "update-restart", label: "Restart to update", detail: "A new build is ready", icon: "restart_alt", action: "restart" });
  offers.push({ id: "app-reload", label: "Reload app", detail: "Close and reopen the app and its background service", icon: "replay", action: "reload" });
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
