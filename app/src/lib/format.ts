/**
 * Region and formats (Stage 2 item 12): values shown in the device's locale, and read back from it.
 *
 * Files keep the standard forms (model §6): `YYYY-MM-DD` dates, date-times with an offset, and plain
 * decimal numbers. Only the window shows the local form, so changing the region changes no file.
 *
 * Every locale gets the Gregorian calendar, in its own digits, order and separators. A locale whose
 * default calendar differs (fa-IR, ar-SA) still shows Gregorian dates: reading other calendars back
 * exactly is a larger job.
 */

const DATE: Intl.DateTimeFormatOptions = { calendar: "gregory", year: "numeric", month: "2-digit", day: "2-digit", timeZone: "UTC" };

/** The locale's own digits, mapped to 0–9. */
function digitMap(locale: string): Map<string, string> {
  const nf = new Intl.NumberFormat(locale, { useGrouping: false });
  const map = new Map<string, string>();
  for (let d = 0; d <= 9; d++) map.set(nf.format(d), String(d));
  return map;
}

/** Local digits as ASCII, and the minus sign and bidirectional marks a locale adds, normalized. */
function ascii(text: string, locale: string): string {
  const map = digitMap(locale);
  return [...text]
    .map((c) => map.get(c) ?? c)
    .join("")
    .replace(/[‎‏؜‪-‮]/g, "")
    .replace(/−/g, "-");
}

/** `2026-10-16` in the locale's form. */
export function formatDate(iso: string, locale: string): string {
  const [y, m, d] = iso.split("-").map(Number);
  return new Intl.DateTimeFormat(locale, DATE).format(Date.UTC(y, m - 1, d));
}

/** The order the locale writes year, month and day in, learned from a date with three distinct parts. */
function dateOrder(locale: string): ("year" | "month" | "day")[] {
  return new Intl.DateTimeFormat(locale, DATE)
    .formatToParts(Date.UTC(2006, 10, 22))
    .map((p) => p.type)
    .filter((t): t is "year" | "month" | "day" => t === "year" || t === "month" || t === "day");
}

/** A date in the locale's form, back to `YYYY-MM-DD`; null when it isn't one. */
export function parseDate(text: string, locale: string): string | null {
  const nums = ascii(text, locale).match(/\d+/g);
  const order = dateOrder(locale);
  if (!nums || nums.length !== 3 || order.length !== 3) return null;
  const v = Object.fromEntries(order.map((k, i) => [k, Number(nums[i])])) as Record<"year" | "month" | "day", number>;
  const date = new Date(Date.UTC(v.year, v.month - 1, v.day));
  if (date.getUTCFullYear() !== v.year || date.getUTCMonth() !== v.month - 1 || date.getUTCDate() !== v.day) return null;
  return `${String(v.year).padStart(4, "0")}-${String(v.month).padStart(2, "0")}-${String(v.day).padStart(2, "0")}`;
}

const TIME: Intl.DateTimeFormatOptions = {
  ...DATE,
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hourCycle: "h23",
  timeZoneName: "longOffset",
};

/** A date-time with an offset, shown in `timeZone` with that zone's offset. */
export function formatDateTime(iso: string, locale: string, timeZone: string): string {
  return new Intl.DateTimeFormat(locale, { ...TIME, timeZone }).format(new Date(iso));
}

/**
 * A date-time in the locale's form, back to `YYYY-MM-DDTHH:MM:SS±HH:MM`; null when it isn't one.
 * It walks the locale's own pattern (fields and the separators between them), so the zone is read
 * wherever the locale puts it.
 */
export function parseDateTime(text: string, locale: string, timeZone: string): string | null {
  const pattern = new Intl.DateTimeFormat(locale, { ...TIME, timeZone }).formatToParts(Date.UTC(2006, 10, 22, 13, 44, 55));
  const s = ascii(text, locale);
  let at = 0;
  const v: Record<string, number> = {};
  let offset = "+00:00";
  for (let i = 0; i < pattern.length; i++) {
    const { type, value } = pattern[i];
    if (type === "literal") {
      const lit = ascii(value, locale);
      if (s.startsWith(lit, at)) at += lit.length;
      continue;
    }
    if (type === "timeZoneName") {
      // To the next separator, or the end: "GMT", "GMT-07:00", "UTC+05:30"…
      const next = pattern.slice(i + 1).find((p) => p.type === "literal");
      const end = next ? s.indexOf(ascii(next.value, locale), at) : s.length;
      const zone = s.slice(at, end < 0 ? s.length : end);
      const m = zone.match(/([+-])(\d{1,2})(?::?(\d{2}))?/);
      if (m) offset = `${m[1]}${m[2].padStart(2, "0")}:${m[3] ?? "00"}`;
      at += zone.length;
      continue;
    }
    const digits = s.slice(at).match(/^\d+/);
    if (!digits) return null;
    v[type] = Number(digits[0]);
    at += digits[0].length;
  }
  const p2 = (n: number) => String(n).padStart(2, "0");
  const iso = `${String(v.year).padStart(4, "0")}-${p2(v.month)}-${p2(v.day)}T${p2(v.hour)}:${p2(v.minute)}:${p2(v.second)}${offset}`;
  return Number.isNaN(Date.parse(iso)) ? null : iso;
}

/** A plain decimal (`-1234567.89`) in the locale's form, exactly: no rounding, every digit kept. */
export function formatNumber(decimal: string, locale: string): string {
  const fraction = decimal.split(".")[1]?.length ?? 0;
  const nf = new Intl.NumberFormat(locale, { minimumFractionDigits: fraction, maximumFractionDigits: fraction });
  // A string keeps its exact digits (Intl.NumberFormat v3), where a float would round.
  return nf.format(decimal as unknown as number);
}

/** A number in the locale's form, back to a plain decimal; null when it isn't one. */
export function parseNumber(text: string, locale: string): string | null {
  const parts = new Intl.NumberFormat(locale).formatToParts(-12345.6);
  const group = parts.find((p) => p.type === "group")?.value ?? "";
  const decimal = parts.find((p) => p.type === "decimal")?.value ?? ".";
  let s = ascii(text, locale).trim();
  if (group) s = s.split(ascii(group, locale)).join("");
  // Spaces of any width group digits in some locales.
  s = s.replace(/[\s  ]/g, "").split(ascii(decimal, locale)).join(".");
  return /^-?\d+(\.\d+)?$/.test(s) ? s : null;
}
