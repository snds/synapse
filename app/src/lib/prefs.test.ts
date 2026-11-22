// Preferences with a scope (D149) and the region model (D152). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { applyChoice, differences, entryAt, putEntry, resolve, type PrefContext, type PrefEntry } from "./prefs.ts";
import { effective, fromRegion, REGION_DEFAULTS } from "./region.ts";

const laptop: PrefContext = { device: "laptop", surface: "desktop", persona: "work" };

test("the most specific matching scope wins", () => {
  let list: PrefEntry[] = [];
  list = putEntry(list, "appearance.theme", { kind: "everywhere" }, "light");
  assert.equal(resolve(list, "appearance.theme", laptop, "system").value, "light");
  list = putEntry(list, "appearance.theme", { kind: "persona", id: "work" }, "dark");
  assert.equal(resolve(list, "appearance.theme", laptop, "system").value, "dark");
  list = putEntry(list, "appearance.theme", { kind: "device", id: "laptop" }, "system");
  const r = resolve(list, "appearance.theme", laptop, "light");
  assert.equal(r.value, "system");
  assert.deepEqual(r.from, { kind: "device", id: "laptop" });
  assert.equal(r.overrides.length, 2);
});

test("another device's or persona's entry never applies here", () => {
  let list: PrefEntry[] = [];
  list = putEntry(list, "appearance.theme", { kind: "device", id: "desk" }, "dark");
  list = putEntry(list, "appearance.theme", { kind: "persona", id: "personal" }, "light");
  const r = resolve(list, "appearance.theme", laptop, "system");
  assert.equal(r.value, "system");
  assert.equal(r.from, null);
});

test("clearing a scope's entry falls back to the next one out", () => {
  let list: PrefEntry[] = [];
  list = putEntry(list, "region.language", { kind: "everywhere" }, "en-US");
  list = putEntry(list, "region.language", { kind: "device", id: "laptop" }, "de-DE");
  list = putEntry(list, "region.language", { kind: "device", id: "laptop" }, undefined);
  assert.equal(entryAt(list, "region.language", { kind: "device", id: "laptop" }), undefined);
  assert.equal(resolve(list, "region.language", laptop, null).value, "en-US");
});

const SYSTEM = { locale: "en-US", time_zone: "America/Los_Angeles" };

test("by default everything follows the system", () => {
  const e = effective(REGION_DEFAULTS, SYSTEM);
  assert.equal(e.locale, "en-US");
  assert.equal(e.timeZone, "America/Los_Angeles");
  assert.equal(e.currency, "USD");
  assert.equal(e.units, "us");
});

test("a US citizen in the UK keeps US English and formats with London's clock", () => {
  const p = { ...REGION_DEFAULTS, language: "en-US", time_zone: "Europe/London" };
  const e = effective(p, SYSTEM);
  assert.equal(e.locale, "en-US");
  assert.equal(e.timeZone, "Europe/London");
  assert.equal(e.currency, "USD");
});

test("a German in Kyiv: German, German formats, Kyiv's time, hryvnia beside", () => {
  let p = fromRegion("UA", { ...REGION_DEFAULTS, language: "de-DE" });
  assert.equal(p.language, "de-DE", "moving doesn't change what you read");
  assert.equal(p.time_zone, "Europe/Kyiv");
  p = { ...p, formats: "DE", extra: [{ region: "UA", time_zone: "Europe/Kyiv" }] };
  const e = effective(p, SYSTEM);
  assert.equal(e.locale, "de-DE");
  assert.equal(e.currency, "EUR");
  assert.equal(e.first, "mon");
  assert.equal(e.hour12, false);
});

test("each format can be changed on its own", () => {
  const p = { ...REGION_DEFAULTS, formats: "GB", hour_cycle: "h12" as const, currency: "EUR", units: "metric" as const, first_day: "sun" as const };
  const e = effective(p, SYSTEM);
  assert.equal(e.locale, "en-GB");
  assert.equal(e.hour12, true);
  assert.equal(e.currency, "EUR");
  assert.equal(e.units, "metric");
  assert.equal(e.first, "sun");
});

test("a workspace's backup: what the app lacks, what differs, and each source", () => {
  const app: PrefEntry[] = [{ key: "appearance.theme", scope: { kind: "everywhere" }, value: "light" }];
  const backup: PrefEntry[] = [
    { key: "appearance.theme", scope: { kind: "everywhere" }, value: "dark" },
    { key: "region.language", scope: { kind: "everywhere" }, value: "de-DE" },
  ];
  const d = differences(app, backup);
  assert.equal(d.missing.length, 1);
  assert.equal(d.changed.length, 1);
  assert.deepEqual(applyChoice(app, backup, "workspace"), backup);
  const both = applyChoice(app, backup, "combine");
  assert.equal(both.length, 2);
  assert.equal(both[0].value, "light", "combining keeps the app's own values");
  assert.deepEqual(applyChoice(app, backup, "app"), app);
});

test("a stored preference reads in the screen's words, never as a raw value or id", async () => {
  const { valueWords, scopeWords } = await import("./prefs-words.ts");
  assert.equal(valueWords("appearance.theme", "dark"), "Graphite");
  assert.equal(valueWords("appearance.theme", "light"), "Stone");
  assert.equal(valueWords("appearance.theme", "system"), "System");
  assert.equal(valueWords("region.language", "de-DE"), "German (Germany)");
  assert.equal(valueWords("notify.sync", true), "On");
  assert.equal(scopeWords({ kind: "everywhere" }), "Everywhere");
  assert.equal(scopeWords({ kind: "persona", id: "p-1" }, { persona: (id) => (id === "p-1" ? "Work" : undefined) }), "Only for Work");
  assert.equal(scopeWords({ kind: "persona", id: "p-9" }), "Only for one persona");
  assert.equal(scopeWords({ kind: "device", id: "mac-1" }, { device: "mac-1" }), "Only on this device");
  assert.equal(scopeWords({ kind: "device", id: "mac-2" }, { device: "mac-1" }), "Only on another device");
  assert.equal(scopeWords({ kind: "surface", id: "tray" }), "Only in the menu bar");
});

test("a persona's colour reads as its swatch's own name; rose is Plum (Synapse 11)", async () => {
  const { PERSONA_COLOR_WORDS } = await import("./prefs-words.ts");
  assert.deepEqual(PERSONA_COLOR_WORDS, { blue: "Blue", green: "Green", amber: "Orange", violet: "Violet", rose: "Plum" });
});

test("the persona detail names its colour with the menu's words, so one colour has one name", async () => {
  const { readFileSync } = await import("node:fs");
  const view = readFileSync(new URL("../places/personas/PersonasView.tsx", import.meta.url), "utf8");
  assert.match(view, /label="Colour">\{PERSONA_COLOR_WORDS\[p\.color\]/);
  assert.doesNotMatch(view, /"Rose"|"Amber"/);
});

test("a pick takes only the named settings: the theme, and English stays", () => {
  const at = { kind: "everywhere" } as const;
  const e = (key: string, value: unknown): PrefEntry => ({ key, scope: at, value, device: "d", at: 1 });
  const app = [e("appearance.theme", "light"), e("region.language", "en-US")];
  const backup = [e("appearance.theme", "dark"), e("region.language", "de-DE"), e("notify.sync", true)];
  const out = applyChoice(app, backup, "pick", [{ key: "appearance.theme", scope: at }, { key: "notify.sync", scope: at }]);
  const v = (k: string) => out.find((x) => x.key === k)?.value;
  assert.equal(v("appearance.theme"), "dark");
  assert.equal(v("region.language"), "en-US");
  assert.equal(v("notify.sync"), true);
  assert.deepEqual(applyChoice(app, backup, "pick", []), app);
  assert.throws(() => applyChoice(app, backup, "pick", [{ key: "region.units", scope: at }]));
});
