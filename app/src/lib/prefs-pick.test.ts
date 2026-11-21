// The preferences question, setting by setting. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { PrefEntry } from "./prefs.ts";
import { answerOf, buttonWords, doneWords, placeId, preset, yoursWords } from "./prefs-pick.ts";

const at = { kind: "everywhere" } as const;
const e = (key: string, value: unknown): PrefEntry => ({ key, scope: at, value, device: "Old Mac", at: 1 });
const theme = e("appearance.theme", "dark");
const language = e("region.language", "de-DE");
const notice = e("notify.sync", true);
const shown = [theme, notice, language];

test("nothing taken keeps the app's list, and the button says so", () => {
  assert.deepEqual(answerOf(shown, new Set()), { choice: "app", take: [] });
  assert.equal(buttonWords(0), "Keep my settings");
  assert.equal(doneWords(0, "workspace"), "Kept your settings for workspace");
});

test("taking the theme sends a pick of just the theme: English is never sent", () => {
  const a = answerOf(shown, new Set([placeId(theme)]));
  assert.equal(a.choice, "pick");
  assert.deepEqual(a.take, [{ key: "appearance.theme", scope: at }]);
  assert.equal(buttonWords(1), "Use 1 setting from the workspace");
  assert.equal(buttonWords(2), "Use 2 settings from the workspace");
});

test("each row shows the app's own value beside the workspace's", () => {
  const app = [e("region.language", "en-US")];
  assert.equal(yoursWords(app, language), "American English");
  assert.equal(yoursWords(app, theme), "Not set");
});

test("the quick choices switch on none, only what's missing, or all", () => {
  assert.equal(preset("none", [theme, notice], [language]).size, 0);
  assert.deepEqual([...preset("missing", [theme, notice], [language])], [placeId(theme), placeId(notice)]);
  assert.equal(preset("all", [theme, notice], [language]).size, 3);
});
