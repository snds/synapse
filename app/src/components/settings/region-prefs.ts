import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { usePref } from "@/components/settings/store";
import type { Region } from "@/generated/Region";
import { api } from "@/lib/engine";
import { ANY_SCOPE } from "@/lib/prefs";
import { effective, REGION_KEYS, type ExtraRegion, type FirstDay, type HourCycle, type RegionPrefs, type Units } from "@/lib/region";

/** Every region preference, each with its own scope. */
export function useRegionPrefs() {
  const language = usePref<string | null>(REGION_KEYS.language, null, ANY_SCOPE);
  const formats = usePref<string | null>(REGION_KEYS.formats, null, ANY_SCOPE);
  const hour = usePref<HourCycle>(REGION_KEYS.hour_cycle, "auto", ANY_SCOPE);
  const first = usePref<FirstDay>(REGION_KEYS.first_day, "auto", ANY_SCOPE);
  const units = usePref<Units>(REGION_KEYS.units, "auto", ANY_SCOPE);
  const currency = usePref<string | null>(REGION_KEYS.currency, null, ANY_SCOPE);
  const zone = usePref<string | null>(REGION_KEYS.time_zone, null, ["everywhere", "persona", "device"]);
  const extra = usePref<ExtraRegion[]>(REGION_KEYS.extra, [], ANY_SCOPE);
  const prefs: RegionPrefs = {
    language: language.value, formats: formats.value, hour_cycle: hour.value, first_day: first.value,
    units: units.value, currency: currency.value, time_zone: zone.value, extra: extra.value,
  };
  return { prefs, language, formats, hour, first, units, currency, zone, extra };
}

/**
 * A moment as Region & language says to show it (D152): its formats, hour cycle and time zone, to
 * the minute. Seconds and the browser's own locale read as a log, not a time (round 3, R4 F13).
 * `"day"` shows a date alone, for things that happen on a day rather than at a moment.
 */
export function useWhen(only: "moment" | "day" = "moment"): (iso: string) => string {
  const settings = useQuery({ queryKey: ["settings"], queryFn: () => api<{ region: Region }>("settings") });
  const { prefs } = useRegionPrefs();
  const fromSystem = settings.data && settings.data.region.source !== "setting";
  const locale = fromSystem ? settings.data!.region.locale : navigator.language;
  const zone = settings.data?.region.time_zone ?? Intl.DateTimeFormat().resolvedOptions().timeZone;
  return useMemo(() => {
    const e = effective(prefs, { locale, time_zone: zone });
    // A day (a calibration round's date) has no time of day, and no time zone to shift it by.
    const f =
      only === "day"
        ? new Intl.DateTimeFormat(e.locale, { dateStyle: "medium", timeZone: "UTC" })
        : new Intl.DateTimeFormat(e.locale, { dateStyle: "medium", timeStyle: "short", hour12: e.hour12, timeZone: e.timeZone });
    return (iso: string) => f.format(new Date(iso));
    // prefs is rebuilt each render; its values are what matter.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [JSON.stringify(prefs), locale, zone, only]);
}
