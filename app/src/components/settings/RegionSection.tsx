import brand from "@brand/brand.json";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, Icon, IconButton, NativeSelect, NativeSelectOption } from "@unicron/ui";
import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import { Group, More, Row, ScopeMenu, SettingsPage } from "@/components/settings/Controls";
import { usePref } from "@/components/settings/store";
import type { Region } from "@/generated/Region";
import { api } from "@/lib/engine";
import { ANY_SCOPE } from "@/lib/prefs";
import {
  dayLabel, effective, engineTag, fromRegion, LANGUAGES, languageName, preview, REGION_KEYS, REGIONS, regionName,
  timeZones, unitsLabel, type ExtraRegion, type FirstDay, type HourCycle, type RegionPrefs, type Units,
} from "@/lib/region";

type Settings = { region: Region; region_setting: string | null };

/** Every region preference, each with its own scope. */
function useRegionPrefs() {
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

const CURRENCIES = [...new Set(Object.values(REGIONS).map((r) => r.currency))].sort();
const REGION_CODES = Object.keys(REGIONS).sort((a, b) => regionName(a).localeCompare(regionName(b)));

/**
 * Region & language (D152): pick where you are and everything follows; change any part on its
 * own; add the other places you work with. A live preview shows each change before you leave.
 */
export function RegionSection() {
  const queries = useQueryClient();
  const settings = useQuery({ queryKey: ["settings"], queryFn: () => api<Settings>("settings") });
  // The system's own region: once these choices set the engine's, the engine reports them back, so
  // the browser's stands in for the system then.
  const fromSystem = settings.data && settings.data.region.source !== "setting";
  const system = {
    locale: fromSystem ? settings.data!.region.locale : navigator.language,
    time_zone: settings.data?.region.time_zone ?? Intl.DateTimeFormat().resolvedOptions().timeZone,
  };
  const r = useRegionPrefs();
  const e = useMemo(() => effective(r.prefs, system), [r.prefs, system]);
  const p = preview(e);
  // A zone the system lists under another spelling (Kyiv, Kiev) still shows as chosen.
  const allZones = useMemo(timeZones, []);
  const zones = r.prefs.time_zone && !allZones.includes(r.prefs.time_zone) ? [r.prefs.time_zone, ...allZones] : allZones;

  // The engine shows values in one tag (its Region); keep it in step with what these choices make.
  const setRegion = useMutation({
    mutationFn: (tag: string | null) => api<Region>("set_region", { region: tag }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: ["settings"] }),
  });
  const tag = r.prefs.language || r.prefs.formats ? engineTag(e) : null;
  useEffect(() => {
    if (!settings.data || setRegion.isPending) return;
    if ((settings.data.region_setting ?? null) !== tag) setRegion.mutate(tag);
  }, [tag, settings.data]); // eslint-disable-line react-hooks/exhaustive-deps

  /** The one-step choice: "I'm in the UK" fills in the rest, keeping the language you read. */
  const [moving, setMoving] = useState("");
  const applyRegion = (code: string) => {
    const next = fromRegion(code, r.prefs);
    r.formats.set(next.formats);
    if (!r.prefs.language) r.language.set(next.language);
    r.zone.set(next.time_zone);
    for (const k of [r.hour, r.first, r.units, r.currency] as const) k.set(undefined as never);
    toast.success(`Set up for ${regionName(code)}. Change any part below.`);
    setMoving("");
  };

  const auto = (what: string) => `Automatic (${what})`;
  return (
    <SettingsPage title="Region & language" description="Your language, your formats, and where you are can each be different. Choose a region to fill in all three, then change any part.">
      <div className="grid grid-cols-1 gap-6 xl:grid-cols-[minmax(0,1fr)_18rem]">
        <div className="flex flex-col gap-7">
          <Group>
            <Row label="I'm in" description="Fills in formats, currency, units and time zone from one choice. Your language stays as it is." htmlFor="region-quick"
              control={
                <div className="flex items-center gap-2">
                  <NativeSelect id="region-quick" value={moving} onChange={(ev) => setMoving(ev.target.value)}>
                    <NativeSelectOption value="">Choose a region…</NativeSelectOption>
                    {REGION_CODES.map((c) => <NativeSelectOption key={c} value={c}>{regionName(c)}</NativeSelectOption>)}
                  </NativeSelect>
                  <Button disabled={!moving} onClick={() => applyRegion(moving)}>Use</Button>
                </div>
              } />
          </Group>

          <Group title="Language" description={`The language names of days and months read in. ${brand.name}'s own words are English for now.`}>
            <Row label="Language" htmlFor="region-language"
              control={
                <NativeSelect id="region-language" value={r.prefs.language ?? ""} onChange={(ev) => r.language.set(ev.target.value || undefined)}>
                  <NativeSelectOption value="">{auto(`the system's: ${languageName(system.locale)}`)}</NativeSelectOption>
                  {LANGUAGES.map((l) => {
                    const own = languageName(l, l);
                    return <NativeSelectOption key={l} value={l}>{languageName(l)}{own !== languageName(l) && ` — ${own}`}</NativeSelectOption>;
                  })}
                </NativeSelect>
              }
              scope={<ScopeMenu label="language" pref={r.language as never} format={(v) => languageName(String(v))} />} />
          </Group>

          <Group title="Formats" description="How dates, times, numbers and money are written. Files always keep the standard forms; only the screen changes.">
            <Row label="Formats from" htmlFor="region-formats" description={`Now: ${regionName(e.formatsRegion ?? "001")}`}
              control={
                <NativeSelect id="region-formats" value={r.prefs.formats ?? ""} onChange={(ev) => r.formats.set(ev.target.value || undefined)}>
                  <NativeSelectOption value="">{auto("from your language")}</NativeSelectOption>
                  {REGION_CODES.map((c) => <NativeSelectOption key={c} value={c}>{regionName(c)}</NativeSelectOption>)}
                </NativeSelect>
              }
              scope={<ScopeMenu label="formats" pref={r.formats as never} format={(v) => regionName(String(v))} />} />
            <Row label="Clock" htmlFor="region-hour"
              control={
                <NativeSelect id="region-hour" value={r.prefs.hour_cycle} onChange={(ev) => r.hour.set(ev.target.value === "auto" ? undefined : (ev.target.value as HourCycle))}>
                  <NativeSelectOption value="auto">{auto(e.hour12 ? "12-hour" : "24-hour")}</NativeSelectOption>
                  <NativeSelectOption value="h12">12-hour (2:30 PM)</NativeSelectOption>
                  <NativeSelectOption value="h23">24-hour (14:30)</NativeSelectOption>
                </NativeSelect>
              }
              scope={<ScopeMenu label="the clock" pref={r.hour as never} />} />
            <Row label="Week starts on" htmlFor="region-first"
              control={
                <NativeSelect id="region-first" value={r.prefs.first_day} onChange={(ev) => r.first.set(ev.target.value === "auto" ? undefined : (ev.target.value as FirstDay))}>
                  <NativeSelectOption value="auto">{auto(dayLabel(e.first))}</NativeSelectOption>
                  <NativeSelectOption value="mon">Monday</NativeSelectOption>
                  <NativeSelectOption value="sun">Sunday</NativeSelectOption>
                  <NativeSelectOption value="sat">Saturday</NativeSelectOption>
                </NativeSelect>
              }
              scope={<ScopeMenu label="the first day of the week" pref={r.first as never} />} />
            <Row label="Measurements" htmlFor="region-units"
              control={
                <NativeSelect id="region-units" value={r.prefs.units} onChange={(ev) => r.units.set(ev.target.value === "auto" ? undefined : (ev.target.value as Units))}>
                  <NativeSelectOption value="auto">{auto(unitsLabel(e.units))}</NativeSelectOption>
                  <NativeSelectOption value="metric">{unitsLabel("metric")}</NativeSelectOption>
                  <NativeSelectOption value="us">{unitsLabel("us")}</NativeSelectOption>
                  <NativeSelectOption value="uk">{unitsLabel("uk")}</NativeSelectOption>
                </NativeSelect>
              }
              scope={<ScopeMenu label="measurements" pref={r.units as never} />} />
            <Row label="Currency" htmlFor="region-currency"
              control={
                <NativeSelect id="region-currency" value={r.prefs.currency ?? ""} onChange={(ev) => r.currency.set(ev.target.value || undefined)}>
                  <NativeSelectOption value="">{auto(e.currency)}</NativeSelectOption>
                  {CURRENCIES.map((c) => <NativeSelectOption key={c} value={c}>{c}</NativeSelectOption>)}
                </NativeSelect>
              }
              scope={<ScopeMenu label="currency" pref={r.currency as never} />} />
          </Group>

          <Group title="Where you are" description="Your clock. It can differ from your formats: US formats on London time is fine.">
            <Row label="Time zone" htmlFor="region-zone"
              control={
                <NativeSelect id="region-zone" value={r.prefs.time_zone ?? ""} onChange={(ev) => r.zone.set(ev.target.value || undefined)}>
                  <NativeSelectOption value="">{auto(`the system's: ${system.time_zone ?? "UTC"}`)}</NativeSelectOption>
                  {zones.map((z) => <NativeSelectOption key={z} value={z}>{z.replace(/_/g, " ")}</NativeSelectOption>)}
                </NativeSelect>
              }
              scope={<ScopeMenu label="the time zone" pref={r.zone as never} />} />
          </Group>

          <OtherRegions pref={r.extra} />

          <More label="For agents and files">
            <p className="text-sm text-muted-foreground">
              {brand.name} writes every date as <span className="font-mono">YYYY-MM-DD</span> and every number in plain decimal, whatever you choose here, so files read
              the same on every device and for every agent. The engine shows values in <span className="font-mono">{settings.data?.region.locale ?? e.locale}</span>.
            </p>
          </More>
        </div>

        <aside aria-label="Preview" className="flex h-fit flex-col gap-3 rounded-lg border bg-card p-4 text-sm xl:sticky xl:top-0">
          <p className="type-overline text-muted-foreground">Preview</p>
          <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-2">
            <dt className="text-muted-foreground">Date</dt><dd>{p.date}</dd>
            <dt className="text-muted-foreground">Short</dt><dd>{p.short}</dd>
            <dt className="text-muted-foreground">Time</dt><dd>{p.time}</dd>
            <dt className="text-muted-foreground">Number</dt><dd className="tabular-nums">{p.number}</dd>
            <dt className="text-muted-foreground">Money</dt><dd className="tabular-nums">{p.money}</dd>
            <dt className="text-muted-foreground">Week</dt><dd>Starts {dayLabel(e.first)}</dd>
            <dt className="text-muted-foreground">Units</dt><dd>{unitsLabel(e.units)}</dd>
          </dl>
          {r.prefs.extra.length > 0 && (
            <>
              <p className="type-overline pt-2 text-muted-foreground">Also</p>
              <ul className="flex flex-col gap-1.5">
                {r.prefs.extra.map((x) => (
                  <li key={x.region} className="flex justify-between gap-2">
                    <span>{regionName(x.region)}</span>
                    <span className="text-right tabular-nums text-muted-foreground">{p.time_in(x.time_zone)} · {p.money_in(REGIONS[x.region]?.currency ?? "USD")}</span>
                  </li>
                ))}
              </ul>
            </>
          )}
        </aside>
      </div>
    </SettingsPage>
  );
}

/** Other places you work with: their time and money show beside yours, in your formats. */
function OtherRegions({ pref }: { pref: ReturnType<typeof usePref<ExtraRegion[]>> }) {
  const [adding, setAdding] = useState("");
  const list = pref.value;
  const add = () => {
    if (!adding || list.some((x) => x.region === adding)) return;
    pref.set([...list, { region: adding, time_zone: REGIONS[adding]?.zone ?? "UTC" }]);
    setAdding("");
  };
  return (
    <Group title="Other regions" description="Places you work with or for. Their time and money show beside yours, written your way."
      actions={<ScopeMenu label="other regions" pref={pref as never} format={(v) => (v as ExtraRegion[]).map((x) => x.region).join(", ") || "None"} />}>
      {list.map((x) => (
        <Row key={x.region} label={regionName(x.region)} description={`${x.time_zone.replace(/_/g, " ")} · ${REGIONS[x.region]?.currency ?? ""}`}
          control={<IconButton label={`Remove ${regionName(x.region)}`} onClick={() => pref.set(list.filter((y) => y.region !== x.region))}><Icon name="close" /></IconButton>} />
      ))}
      <div className="flex items-center gap-2 p-4">
        <NativeSelect aria-label="Region to add" value={adding} onChange={(ev) => setAdding(ev.target.value)}>
          <NativeSelectOption value="">Add a region…</NativeSelectOption>
          {REGION_CODES.filter((c) => !list.some((x) => x.region === c)).map((c) => <NativeSelectOption key={c} value={c}>{regionName(c)}</NativeSelectOption>)}
        </NativeSelect>
        <Button variant="outline" disabled={!adding} onClick={add}><Icon name="add" /> Add</Button>
      </div>
    </Group>
  );
}
