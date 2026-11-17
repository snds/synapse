// The phone's words for what the hubs send: app names, times and status words. State and actions,
// not reasons (D271).
import type { SessionOf } from "../phone/view.ts";

const APPS: Record<string, string> = { "claude-code": "Claude Code", cursor: "Cursor", codex: "Codex", cli: "Terminal", gemini: "Gemini", windsurf: "Windsurf" };

/** An app's name from the surface a session runs in. */
export const appName = (surface: string) => APPS[surface] ?? surface.replace(/[-_]+/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());

const pad = (n: number) => String(n).padStart(2, "0");

/** 09:14, by this phone's clock. */
export const hhmm = (secs: number) => {
  const d = new Date(secs * 1000);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
};

/** "SAT 15 NOV". */
export const day = (ms: number) =>
  new Date(ms).toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" }).replace(/,/g, "").toUpperCase();

/** "2 min ago", "09:10" today, "Yest." or a date. */
export function ago(secs: number, now = Date.now() / 1000): string {
  const s = Math.max(0, Math.floor(now - secs));
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  return when(secs, now);
}

/** "09:14" today, "Yest." yesterday, else "12 Nov". */
export function when(secs: number, now = Date.now() / 1000): string {
  const d = new Date(secs * 1000);
  const today = new Date(now * 1000);
  if (d.toDateString() === today.toDateString()) return hhmm(secs);
  const y = new Date(today);
  y.setDate(y.getDate() - 1);
  if (d.toDateString() === y.toDateString()) return "Yest.";
  return d.toLocaleDateString("en-GB", { day: "numeric", month: "short" });
}

/** A session's status word, and whether it is live work (teal). */
export function status(s: SessionOf, now = Date.now() / 1000): { word: string; live: boolean } {
  if (s.waits) return { word: "Waits on you", live: true };
  if (s.ended) return { word: `Ended ${hhmm(s.ended)}`, live: false };
  if (s.paused) return { word: "Paused", live: false };
  if (s.state === "lost") return { word: "Lost", live: false };
  return { word: `Live ${Math.max(1, Math.round((now - s.started) / 60))} min`, live: true };
}

/** What a session is on, as a title. */
export const sessionTitle = (s: SessionOf) => s.title ?? `${appName(s.surface)} in ${s.project}`;

/** "001" style counts, as the section headers draw them. */
export const count3 = (n: number) => String(n).padStart(3, "0");
