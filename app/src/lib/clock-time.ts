// A time in a row, by the rule the four apps settled on (cross-app settlement, 2026-11-16): the
// clock time today (`14:26`), the weekday this week (`Mon 14:26`), the date before that (`Nov 3`,
// `Nov 3, 2025` in another year). How long ago it was goes in the time's tooltip. Every Figma frame
// draws clock times in rows, and a clock time is exact where "3 days ago" is not.
// Plain functions, so `npm test` runs them; shared/ClockTime.tsx draws them.

/** Anything a row knows a moment by: an ISO string (a date alone is noon that day), or milliseconds. */
export type Moment = string | number | Date;

/** The moment in milliseconds, or null when it isn't one. */
export function toMs(at: Moment | null | undefined): number | null {
  if (at === null || at === undefined || at === "") return null;
  if (at instanceof Date) return Number.isNaN(at.getTime()) ? null : at.getTime();
  if (typeof at === "number") return Number.isFinite(at) ? at : null;
  const t = Date.parse(at.length === 10 ? `${at}T12:00:00` : at);
  return Number.isNaN(t) ? null : t;
}

const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);
/** Whole days between the two days, by the calendar: 0 today, 1 yesterday. */
const daysBefore = (ms: number, now: number) => Math.round((startOfDay(now) - startOfDay(ms)) / 86_400_000);

const CLOCK: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit", hourCycle: "h23" };

/** The row's time: `14:26` today, `Mon 14:26` within the last six days, else the date. */
export function rowTime(at: Moment | null | undefined, now = Date.now()): string {
  const ms = toMs(at);
  if (ms === null) return typeof at === "string" ? at : "";
  const days = daysBefore(ms, now);
  const clock = new Date(ms).toLocaleTimeString("en-US", CLOCK);
  if (days === 0) return clock;
  if (days > 0 && days < 7) return `${new Date(ms).toLocaleDateString("en-US", { weekday: "short" })} ${clock}`;
  const sameYear = new Date(ms).getFullYear() === new Date(now).getFullYear();
  return new Date(ms).toLocaleDateString("en-US", sameYear ? { month: "short", day: "numeric" } : { month: "short", day: "numeric", year: "numeric" });
}

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"} ago`;

/** How long ago, for the tooltip: "Just now", "12 minutes ago", "3 hours ago", "Yesterday", "4 days ago", "5 weeks ago". */
export function ageWords(at: Moment | null | undefined, now = Date.now()): string {
  const ms = toMs(at);
  if (ms === null) return "";
  const minutes = Math.floor((now - ms) / 60_000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return plural(minutes, "minute");
  const days = daysBefore(ms, now);
  if (days === 0) return plural(Math.floor(minutes / 60), "hour");
  if (days === 1) return "Yesterday";
  if (days < 14) return plural(days, "day");
  if (days < 60) return plural(Math.floor(days / 7), "week");
  if (days < 365) return plural(Math.floor(days / 30), "month");
  return plural(Math.floor(days / 365), "year");
}
