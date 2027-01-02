// The app's own layer on Unicron (app-extension.css), read as text. Run with `npm test`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const css = readFileSync(join(import.meta.dirname, "..", "app-extension.css"), "utf8");
/** The file without its comments, so a rule is never found in prose. */
const rules = css.replace(/\/\*[\s\S]*?\*\//g, "");

test("the app declares only its accent: the seven primary slots per ground, as raw colours (Unicron 3)", () => {
  const block = /\[data-theme="[a-z]+"\]\s*\{([^}]*)\}/.exec(rules);
  assert.ok(block, "no theme block");
  const slots = [...block[1].matchAll(/--g-theme-(graphite|stone)-([a-z-]+):\s*(#[0-9A-Fa-f]{6}(?:[0-9A-Fa-f]{2})?);/g)];
  assert.equal(slots.length, 14);
  for (const ground of ["graphite", "stone"]) {
    assert.deepEqual(
      slots.filter((s) => s[1] === ground).map((s) => s[2]),
      ["primary-fill", "primary-fill-hover", "primary-on-fill", "primary-text", "primary-strong", "primary-soft", "primary-display"],
    );
  }
  // Raw colours live in the theme block only.
  assert.equal(rules.replace(block[0], "").match(/#[0-9A-Fa-f]{3,8}\b/g), null);
});

test("coloured small text takes Unicron's small-text inks, supporting text its label ink; no core role is redefined and nothing is mixed (Synapse 1)", () => {
  assert.doesNotMatch(css, /TEMPORARY/);
  assert.doesNotMatch(rules, /color-mix\(/);
  for (const role of ["--text-label", "--primary-text", "--critical-text", "--secondary-live", "--live-text", "--warning-text", "--needs-you-text"]) {
    assert.doesNotMatch(rules, new RegExp(`(^|[\\s;{])${role}:`), `${role} is the core's`);
  }
  for (const [utility, ink] of [
    ["primary-text", "small-primary"],
    ["critical-text", "small-critical"], ["destructive", "small-critical"], ["secondary-live", "small-live"], ["running-foreground", "small-live"],
  ]) {
    assert.match(rules, new RegExp(`--text-color-${utility}: var\\(--${ink}\\);`), utility);
  }
  // small-label is body text since Unicron 3, so nothing here points at it.
  assert.doesNotMatch(rules, /small-label|--muted-foreground:/);
});

test("a personal workspace is swatch 09 and an employer one swatch 02", () => {
  assert.match(rules, /--class-personal: var\(--swatch-09\);/);
  assert.match(rules, /--class-employer: var\(--swatch-02\);/);
});
