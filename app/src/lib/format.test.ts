// Exit test S7, value round trip (metric 17): a standard value shown in each supported locale and
// read back must be the same value. Run with `npm test` (Node runs TypeScript directly).
import assert from "node:assert/strict";
import { test } from "node:test";
import { formatDate, formatDateTime, formatNumber, parseDate, parseDateTime, parseNumber } from "./format.ts";

const LOCALES = ["en-US", "en-GB", "de-DE", "fr-FR", "es-ES", "pt-BR", "ja-JP", "zh-CN", "ko-KR", "hi-IN", "ar-EG", "fa-IR"];
const DATES = ["2026-10-16", "1999-01-02", "2024-02-29", "2000-12-31"];
const DATE_TIMES = ["2026-10-16T09:30:05-07:00", "2024-02-29T23:59:59+00:00", "2026-03-08T02:30:00+05:30"];
const ZONES = ["America/Los_Angeles", "Europe/Berlin", "Asia/Kolkata", "UTC"];
const NUMBERS = ["0", "7", "-42", "1234", "1234567.89", "-0.5", "1000000", "3.14159"];

test("dates round-trip in every locale", () => {
  for (const locale of LOCALES)
    for (const iso of DATES) {
      const shown = formatDate(iso, locale);
      assert.equal(parseDate(shown, locale), iso, `${locale}: ${iso} shown as ${shown}`);
    }
});

test("date-times keep their instant in every locale and zone", () => {
  for (const locale of LOCALES)
    for (const zone of ZONES)
      for (const iso of DATE_TIMES) {
        const shown = formatDateTime(iso, locale, zone);
        const back = parseDateTime(shown, locale, zone);
        assert.ok(back, `${locale} ${zone}: ${shown} didn't parse`);
        assert.equal(Date.parse(back), Date.parse(iso), `${locale} ${zone}: ${iso} shown as ${shown}, read back as ${back}`);
      }
});

test("numbers round-trip exactly in every locale", () => {
  for (const locale of LOCALES)
    for (const n of NUMBERS) {
      const shown = formatNumber(n, locale);
      assert.equal(parseNumber(shown, locale), n, `${locale}: ${n} shown as ${shown}`);
    }
});

test("text that isn't a value is refused", () => {
  assert.equal(parseDate("31/02/2026", "en-GB"), null, "no 31 February");
  assert.equal(parseDate("someday", "en-US"), null);
  assert.equal(parseNumber("12a", "en-US"), null);
});
