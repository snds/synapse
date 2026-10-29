// A POSIX locale from the system must never reach Intl as is: it throws, and the screen goes down.
import assert from "node:assert/strict";
import { test } from "node:test";
import { cleanTag, effective, type RegionPrefs } from "./region.ts";

const none: RegionPrefs = {
  language: null, formats: null, hour_cycle: "auto", first_day: "auto", units: "auto", currency: null, time_zone: null, extra: [],
};

test("a POSIX or broken locale becomes a tag the formatters accept", () => {
  assert.equal(cleanTag("en-US@posix"), "en-US");
  assert.equal(cleanTag("en_US.UTF-8"), "en-US");
  assert.equal(cleanTag("de_DE@euro"), "de-DE");
  assert.equal(cleanTag("C"), "en");
  assert.equal(cleanTag("POSIX"), "en");
  assert.equal(cleanTag("not a tag!"), "en");
  assert.equal(cleanTag(""), "en");
  assert.equal(cleanTag("fr-CA"), "fr-CA");
});

test("every formatter works from a POSIX system locale", () => {
  for (const locale of ["en-US@posix", "en_US.UTF-8", "C"]) {
    const e = effective(none, { locale, time_zone: "UTC" });
    assert.doesNotThrow(() => new Intl.DateTimeFormat(e.locale, { dateStyle: "medium", timeStyle: "short", hour12: e.hour12, timeZone: e.timeZone }).format(new Date()));
  }
});
