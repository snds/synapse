// The tray popover (tray design, approved 2026-11-28; gaps G1 and G2): the main way into the app.
// It answers one question, is everything fine, and offers one action for anything that isn't.
// Plain functions over what the app already reads, so `npm test` runs them without React or the
// engine; TrayView.tsx draws them.
import { harnessWords, type Need } from "../../shared/needs-you.ts";
import { appName } from "../coordination/words.ts";

/** Where a row's action goes: a place in the window, the "Ask first" layer, or the service itself. */
export type TrayGo = { to: string; search?: Record<string, string> } | { ask: true } | { service: "restart" | "repair" };

/** One row: a mark for how much it matters, two lines, and one action. */
export type TrayRow = {
  /** `urgent` runs out or breaks something soon; `review` can wait for you; `quiet` is upkeep that puts nothing at risk. */
  tone: "urgent" | "review" | "quiet";
  title: string;
  detail: string;
  action: { label: string; go: TrayGo };
};

/** The icon's state (D4: one icon). A dot only when something is for you; never a count. */
export type IconState = "good" | "warnings" | "critical" | "locked" | "unreachable";

export type TrayModel = {
  title: string;
  sub: string;
  rows: TrayRow[];
  /** Upkeep worth one quiet line that leaves the title and the dot alone (C3): the helper's Repair. */
  quiet: TrayRow[];
  /** The worst row's tone, for the dot on the icon. */
  dot: "urgent" | "review" | null;
  icon: IconState;
  /** Whether the service can't be reached: the popover says so and offers one way out. */
  stopped: boolean;
  /** Paused: the round Resume button shows beside the title. */
  paused: boolean;
  /** G10: one quiet line for what was done on its own today; null when nothing was. */
  handled: string | null;
};

/** G10's words: "Handled 3 things today". */
export const handledLine = (n: number | undefined): string | null => (n ? `Handled ${n} ${n === 1 ? "thing" : "things"} today` : null);

export type TrayInput = {
  /** What waits, first by priority, then the rest (shared/needs-you.ts). */
  first: Need | null;
  rest: Need[];
  /** The service's read failed: it isn't running, or can't read the workspace. */
  unreachable: boolean;
  /** The checks' worst severity, when read. */
  worst?: "critical" | "high" | "medium" | "low" | "info" | null;
  /** When the workspace was last read, as the clock writes it (`7:00 AM`). */
  checked?: string;
  /** The app's name, from the brand file (D37). */
  name: string;
  /** What the app saw of the service (G7): running, stopped, or stopping again and again. */
  service?: { state: "running" } | { state: "stopped"; at?: string } | { state: "keeps-stopping" };
  /** The Linear sign-in, when it ends within a week or has ended (G5). `day` as the clock writes it. */
  linear?: { day: string; ended: boolean };
  /** The helper model hasn't run for a day (G6). */
  helperDown?: boolean;
  /** Paused from More: when it resumes, as the clock writes it. */
  paused?: string;
  /** What upkeep did on its own today (G10). */
  handled?: number;
  /** Digest day (G16): the week just closed, until it's opened. */
  week?: { fixed: number; added: number; waiting: number };
};

/** G16: on digest day the week sits in the tray until opened. Quiet: it puts nothing at risk. */
export function weekRow(w: { fixed: number; added: number; waiting: number }): TrayRow {
  const parts = [`${w.fixed} fixed`, `${w.added} new`, w.waiting ? `${w.waiting} waiting` : "nothing waiting"];
  return { tone: "quiet", title: "This week", detail: parts.join(", "), action: { label: "Open", go: { to: "/health", search: { tab: "digest" } } } };
}

/** G6: the one notice the helper ever shows. Jobs keep working without it, so it never raises the dot. */
const HELPER_ROW: TrayRow = {
  tone: "quiet",
  title: "The helper isn’t running",
  detail: "Since yesterday",
  action: { label: "Repair", go: { to: "/settings", search: { section: "helper" } } },
};

/** A week, in ms: how far ahead a sign-in that runs out is shown (G5). */
export const SIGNIN_WARN_MS = 7 * 24 * 60 * 60 * 1000;

/** What `linear.signin` said, as the tray shows it: only when it ends within a week, or has. */
export function linearEnding(s: { signed_in: boolean; expires_at: number | null } | undefined, now: number): { at: number; ended: boolean } | undefined {
  if (!s?.signed_in || s.expires_at == null) return undefined;
  const at = s.expires_at * 1000;
  return at - now <= SIGNIN_WARN_MS ? { at, ended: at <= now } : undefined;
}

/** G5: the mirror stops when the app token runs out, and it has no refresh, so this outranks reviews. */
function signinRow(l: { day: string; ended: boolean }): TrayRow {
  return {
    tone: "urgent",
    title: l.ended ? "Linear signed out" : `Linear sign-in ends ${l.day}`,
    detail: l.ended ? "The Linear mirror stopped" : "The Linear mirror stops then",
    action: { label: "Reconnect", go: { to: "/settings", search: { section: "access" } } },
  };
}

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many);

/** One need as a tray row. Words follow the approved canvas: sentence case, "for you", no jargon. */
export function row(n: Need): TrayRow {
  switch (n.kind) {
    case "call":
      return {
        tone: "urgent",
        title: `${n.call.tool} wants your OK`,
        detail: n.count > 1 ? `And ${n.count - 1} more ${plural(n.count - 1, "ask", "asks")}` : `As ${n.call.identity}`,
        action: { label: "Answer", go: { ask: true } },
      };
    case "pause":
      return {
        tone: "review",
        title: `${appName(n.pause.surface)} can't save ${n.pause.path.split("/").pop() ?? n.pause.path}`,
        detail: n.count > 1 ? `And ${n.count - 1} more` : `${appName(n.pause.holder_surface)} has it`,
        action: { label: "Choose", go: { to: "/coordination", search: { view: "collision", session: n.pause.session, path: n.pause.path } } },
      };
    case "proposals": {
      const noun = n.harnessChanges === 0 ? plural(n.fixes, "fix", "fixes") : "changes";
      return {
        tone: "review",
        title: n.count === 1 ? n.first.title : n.fixes === 0 ? harnessWords(n) : `${n.count} ${noun} to review`,
        detail: n.count === 1 ? (n.first.harness ? "Harness change" : "Drafted fix") : n.titles[0] ?? "",
        action: { label: "Review", go: n.all === "harnesses" ? { to: "/harnesses", search: { tab: "review" } } : { to: "/health", search: { tab: "fixes" } } },
      };
    }
    case "setup":
      return {
        tone: "review",
        title: `An agent asks to set up ${n.first.installer}`,
        detail: n.count > 1 ? `And ${n.count - 1} more` : "Waiting for your OK",
        action: { label: "Review", go: { to: "/settings", search: { section: "setup" } } },
      };
    case "runs":
      return {
        tone: "review",
        title: `Decide on ${n.run.task}`,
        detail: n.run.project ?? "Harness run",
        action: { label: "Decide", go: { to: "/harnesses", search: { run: n.run.run } } },
      };
  }
}

/** What the popover shows. */
export function trayModel(i: TrayInput): TrayModel {
  // G7: plain words and one action, never the raw error. Restart first; Repair after a second
  // stop within the hour.
  if (i.service?.state === "keeps-stopping") {
    const repair: TrayRow = { tone: "urgent", title: `Repair ${i.name}`, detail: "Sets up the login item again, then restarts", action: { label: "Repair", go: { service: "repair" } } };
    return { title: `${i.name} keeps stopping`, sub: "It stopped twice in the last hour", rows: [repair], quiet: [], dot: "urgent", icon: "unreachable", stopped: true, paused: false, handled: null };
  }
  if (i.unreachable || i.service?.state === "stopped") {
    const at = i.service?.state === "stopped" ? i.service.at : undefined;
    const restart: TrayRow = { tone: "urgent", title: at ? `The service stopped at ${at}` : "The service isn't running", detail: "", action: { label: "Restart", go: { service: "restart" } } };
    return { title: `${i.name} stopped`, sub: "Checks and sync are paused", rows: [restart], quiet: [], dot: "urgent", icon: "unreachable", stopped: true, paused: false, handled: null };
  }
  const needs = i.first ? [i.first, ...i.rest] : [];
  const rows = [...needs.map(row), ...(i.linear ? [signinRow(i.linear)] : [])].sort((a, b) => (a.tone === b.tone ? 0 : a.tone === "urgent" ? -1 : 1));
  const quiet = [...(i.week ? [weekRow(i.week)] : []), ...(i.helperDown ? [HELPER_ROW] : [])];
  const icon: IconState = i.worst === "critical" || i.worst === "high" ? "critical" : i.worst === "medium" || i.worst === "low" ? "warnings" : "good";
  const dot = rows.length === 0 || rows[0].tone === "quiet" ? null : rows[0].tone;
  // Paused: the title says so and when it ends. What waits still shows; nothing new taps you.
  if (i.paused) return { title: "Paused", sub: `Resumes at ${i.paused}`, rows, quiet, dot, icon, stopped: false, paused: true, handled: handledLine(i.handled) };
  if (rows.length === 0) {
    return { title: "All good", sub: i.checked ? `Checked at ${i.checked}` : "Checking…", rows, quiet, dot, icon, stopped: false, paused: false, handled: handledLine(i.handled) };
  }
  // The count of things, not of kinds: what a person would tick off.
  const things = needs.reduce((n, x) => n + x.count, 0) + (i.linear ? 1 : 0);
  return { title: `${things} for you`, sub: "Most urgent first", rows, quiet, dot, icon, stopped: false, paused: false, handled: handledLine(i.handled) };
}

/** The address of the popover's own window: the app loads `index.html?view=tray` there. */
export const isTrayWindow = (search: string): boolean => new URLSearchParams(search).get("view") === "tray";

/**
 * G11: each workspace's state as this computer last saw it. The service checks one workspace at a
 * time (the open one), so the switcher shows the others as they were when they were last open,
 * with the time. Kept on this computer only: a work workspace's state never leaves it.
 */
export type SeenState = { dot: TrayModel["dot"]; at: number };
export const SEEN_STATES = "sy.tray.workspaces";

/** The seen states with this workspace's now added: the map to store. */
export function rememberState(saved: Record<string, SeenState>, path: string, dot: TrayModel["dot"], at: number): Record<string, SeenState> {
  return { ...saved, [path]: { dot, at } };
}

/** A workspace's row words in the switcher: its state, and for one not open now, when that was. */
export function stateWords(seen: SeenState | undefined, open: boolean, clock: (at: number) => string): string {
  if (!seen) return open ? "Checking…" : "Open it to check";
  const word = seen.dot === "urgent" ? "Needs a fix" : seen.dot === "review" ? "For you" : "All good";
  return open ? word : `${word} · ${clock(seen.at)}`;
}
