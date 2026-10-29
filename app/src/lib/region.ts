/**
 * Region and language as a person thinks of them (D152): the language you read, the region whose
 * formats you want, where you are now, and other places you work with. They're separate because
 * people's lives are: a US citizen on a UK work visa may want US English and US formats while
 * their clock is London's; a German working in Kyiv may want German and German formats, Kyiv's
 * time, and hryvnia beside euros.
 *
 * Choosing one region fills in the rest (its language, formats, currency, units and time zone);
 * each can then be changed on its own. Files never change: only what the window shows (format.ts).
 */

export type HourCycle = "auto" | "h12" | "h23";
export type FirstDay = "auto" | "mon" | "sun" | "sat";
export type Units = "auto" | "metric" | "us" | "uk";

/** Another place you work with: its clock and its money show beside yours. */
export type ExtraRegion = { region: string; time_zone: string };

export type RegionPrefs = {
  /** A language tag such as `en-US` or `de`; null follows the system. */
  language: string | null;
  /** The region whose formats to use (`GB`); null takes it from the language. */
  formats: string | null;
  hour_cycle: HourCycle;
  first_day: FirstDay;
  units: Units;
  /** ISO 4217, such as `GBP`; null takes the formats region's. */
  currency: string | null;
  /** An IANA zone; null follows the system. */
  time_zone: string | null;
  extra: ExtraRegion[];
};

export const REGION_KEYS = {
  language: "region.language",
  formats: "region.formats",
  hour_cycle: "region.hour_cycle",
  first_day: "region.first_day",
  units: "region.units",
  currency: "region.currency",
  time_zone: "region.time_zone",
  extra: "region.extra",
} as const satisfies Record<keyof RegionPrefs, string>;

export const REGION_DEFAULTS: RegionPrefs = {
  language: null, formats: null, hour_cycle: "auto", first_day: "auto", units: "auto", currency: null, time_zone: null, extra: [],
};

/** What a region brings with it. Kept short: the places people most often pick, plus Intl's names. */
type RegionFacts = { language: string; currency: string; zone: string; units: Exclude<Units, "auto">; first: Exclude<FirstDay, "auto"> };
export const REGIONS: Record<string, RegionFacts> = {
  US: { language: "en-US", currency: "USD", zone: "America/New_York", units: "us", first: "sun" },
  GB: { language: "en-GB", currency: "GBP", zone: "Europe/London", units: "uk", first: "mon" },
  IE: { language: "en-IE", currency: "EUR", zone: "Europe/Dublin", units: "metric", first: "mon" },
  CA: { language: "en-CA", currency: "CAD", zone: "America/Toronto", units: "metric", first: "sun" },
  AU: { language: "en-AU", currency: "AUD", zone: "Australia/Sydney", units: "metric", first: "mon" },
  NZ: { language: "en-NZ", currency: "NZD", zone: "Pacific/Auckland", units: "metric", first: "mon" },
  IN: { language: "en-IN", currency: "INR", zone: "Asia/Kolkata", units: "metric", first: "sun" },
  DE: { language: "de-DE", currency: "EUR", zone: "Europe/Berlin", units: "metric", first: "mon" },
  AT: { language: "de-AT", currency: "EUR", zone: "Europe/Vienna", units: "metric", first: "mon" },
  CH: { language: "de-CH", currency: "CHF", zone: "Europe/Zurich", units: "metric", first: "mon" },
  FR: { language: "fr-FR", currency: "EUR", zone: "Europe/Paris", units: "metric", first: "mon" },
  ES: { language: "es-ES", currency: "EUR", zone: "Europe/Madrid", units: "metric", first: "mon" },
  MX: { language: "es-MX", currency: "MXN", zone: "America/Mexico_City", units: "metric", first: "sun" },
  IT: { language: "it-IT", currency: "EUR", zone: "Europe/Rome", units: "metric", first: "mon" },
  NL: { language: "nl-NL", currency: "EUR", zone: "Europe/Amsterdam", units: "metric", first: "mon" },
  PT: { language: "pt-PT", currency: "EUR", zone: "Europe/Lisbon", units: "metric", first: "mon" },
  BR: { language: "pt-BR", currency: "BRL", zone: "America/Sao_Paulo", units: "metric", first: "sun" },
  PL: { language: "pl-PL", currency: "PLN", zone: "Europe/Warsaw", units: "metric", first: "mon" },
  UA: { language: "uk-UA", currency: "UAH", zone: "Europe/Kyiv", units: "metric", first: "mon" },
  SE: { language: "sv-SE", currency: "SEK", zone: "Europe/Stockholm", units: "metric", first: "mon" },
  JP: { language: "ja-JP", currency: "JPY", zone: "Asia/Tokyo", units: "metric", first: "sun" },
  KR: { language: "ko-KR", currency: "KRW", zone: "Asia/Seoul", units: "metric", first: "sun" },
  CN: { language: "zh-CN", currency: "CNY", zone: "Asia/Shanghai", units: "metric", first: "mon" },
  SG: { language: "en-SG", currency: "SGD", zone: "Asia/Singapore", units: "metric", first: "sun" },
  AE: { language: "ar-AE", currency: "AED", zone: "Asia/Dubai", units: "metric", first: "mon" },
  ZA: { language: "en-ZA", currency: "ZAR", zone: "Africa/Johannesburg", units: "metric", first: "sun" },
};

/** The languages offered first; any other tag can still be typed under "Other". */
export const LANGUAGES = ["en-US", "en-GB", "de-DE", "fr-FR", "es-ES", "it-IT", "nl-NL", "pt-BR", "pl-PL", "uk-UA", "sv-SE", "ja-JP", "ko-KR", "zh-CN"];

/** A region or language in its own words where Intl knows them, else its code. */
export function regionName(code: string, inLocale = "en"): string {
  try {
    return new Intl.DisplayNames([inLocale], { type: "region" }).of(code) ?? code;
  } catch {
    return code;
  }
}
export function languageName(tag: string, inLocale = "en"): string {
  try {
    return new Intl.DisplayNames([inLocale], { type: "language" }).of(tag) ?? tag;
  } catch {
    return tag;
  }
}

/** A tag's region, if it has one: `en-GB` → `GB`. */
export function regionOf(tag: string | null | undefined): string | null {
  if (!tag) return null;
  try {
    return new Intl.Locale(tag).region ?? null;
  } catch {
    return null;
  }
}

/** `en-US` → `en`. */
export const baseLanguage = (tag: string) => tag.split("-")[0].toLowerCase();

/**
 * Everything a choice of one region fills in, for the region picker's "use everything from" step.
 * The language keeps yours when it's already set: moving to the UK doesn't change what you read.
 */
export function fromRegion(code: string, current: RegionPrefs): RegionPrefs {
  const f = REGIONS[code];
  if (!f) return { ...current, formats: code };
  return { ...current, language: current.language ?? f.language, formats: code, currency: null, time_zone: f.zone, units: "auto", first_day: "auto", hour_cycle: "auto" };
}

/** The effective values, with "auto" settled from the formats region (or the system's). */
export type Effective = {
  language: string;
  formatsRegion: string | null;
  locale: string;
  currency: string;
  units: Exclude<Units, "auto">;
  first: Exclude<FirstDay, "auto">;
  hour12: boolean;
  timeZone: string;
};

const FIRST_FROM_INTL: Record<number, Exclude<FirstDay, "auto">> = { 1: "mon", 7: "sun", 6: "sat" };

/** The formats region's own first day, from Intl where it says, else the table. */
function regionFirstDay(locale: string, region: string | null): Exclude<FirstDay, "auto"> {
  try {
    const l = new Intl.Locale(locale) as Intl.Locale & { getWeekInfo?: () => { firstDay: number }; weekInfo?: { firstDay: number } };
    const info = l.getWeekInfo?.() ?? l.weekInfo;
    if (info && FIRST_FROM_INTL[info.firstDay]) return FIRST_FROM_INTL[info.firstDay];
  } catch {
    // Older engines: the table below.
  }
  return (region && REGIONS[region]?.first) || "mon";
}

function regionHour12(locale: string): boolean {
  try {
    return new Intl.DateTimeFormat(locale, { hour: "numeric" }).resolvedOptions().hour12 ?? false;
  } catch {
    return false;
  }
}

/**
 * A locale tag the formatters accept. A system can report a POSIX locale (`en_US.UTF-8`,
 * `en-US@posix`, `C`), which `Intl` refuses with a RangeError that takes the whole screen down; so
 * the encoding and modifier go, `_` becomes `-`, and a tag `Intl` still rejects becomes `en`.
 */
export function cleanTag(tag: string | null | undefined): string {
  const t = (tag ?? "").split(/[.@]/)[0].replace(/_/g, "-").trim();
  if (!t || t === "C" || t === "POSIX") return "en";
  try {
    return Intl.getCanonicalLocales(t)[0] ?? "en";
  } catch {
    return "en";
  }
}

/**
 * What the window shows with these choices. `system` is the device's own (the engine's Region):
 * its locale and time zone stand in for whatever isn't set.
 */
export function effective(p: RegionPrefs, system: { locale: string; time_zone: string | null }): Effective {
  const language = cleanTag(p.language ?? system.locale);
  const formatsRegion = p.formats ?? regionOf(language) ?? regionOf(cleanTag(system.locale));
  const locale = formatsRegion ? `${baseLanguage(language)}-${formatsRegion}` : language;
  const facts = formatsRegion ? REGIONS[formatsRegion] : undefined;
  return {
    language,
    formatsRegion,
    locale,
    currency: p.currency ?? facts?.currency ?? "USD",
    units: p.units !== "auto" ? p.units : (facts?.units ?? "metric"),
    first: p.first_day !== "auto" ? p.first_day : regionFirstDay(locale, formatsRegion),
    hour12: p.hour_cycle === "auto" ? regionHour12(locale) : p.hour_cycle === "h12",
    timeZone: p.time_zone ?? system.time_zone ?? "UTC",
  };
}

/** The tag the engine keeps (its `set_region`): language with the formats region, no extensions. */
export const engineTag = (e: Effective) => e.locale;

const UNIT_WORDS: Record<Exclude<Units, "auto">, string> = {
  metric: "Metric (km, kg, °C)",
  us: "US (miles, pounds, °F)",
  uk: "UK (miles, stone, °C)",
};
export const unitsLabel = (u: Exclude<Units, "auto">) => UNIT_WORDS[u];
const DAY_WORDS: Record<Exclude<FirstDay, "auto">, string> = { mon: "Monday", sun: "Sunday", sat: "Saturday" };
export const dayLabel = (d: Exclude<FirstDay, "auto">) => DAY_WORDS[d];

/** Sample values in these formats, for the preview beside the choices. */
export function preview(e: Effective, when = new Date()) {
  const time = (zone: string) =>
    new Intl.DateTimeFormat(e.locale, { hour: "numeric", minute: "2-digit", hour12: e.hour12, timeZone: zone, timeZoneName: "short" }).format(when);
  return {
    date: new Intl.DateTimeFormat(e.locale, { dateStyle: "full", timeZone: e.timeZone }).format(when),
    short: new Intl.DateTimeFormat(e.locale, { dateStyle: "short", timeZone: e.timeZone }).format(when),
    time: time(e.timeZone),
    number: new Intl.NumberFormat(e.locale).format(1234567.89),
    money: new Intl.NumberFormat(e.locale, { style: "currency", currency: e.currency }).format(1234.5),
    time_in: time,
    money_in: (currency: string) => new Intl.NumberFormat(e.locale, { style: "currency", currency }).format(1234.5),
  };
}

/** The system's zones, for the time zone picker, with a short list when Intl can't list them. */
export function timeZones(): string[] {
  const intl = Intl as typeof Intl & { supportedValuesOf?: (k: string) => string[] };
  try {
    const all = intl.supportedValuesOf?.("timeZone");
    if (all?.length) return all;
  } catch {
    // Fall through.
  }
  return [...new Set(Object.values(REGIONS).map((r) => r.zone))].sort();
}
