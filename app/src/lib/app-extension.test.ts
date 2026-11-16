// The app's own layer on Unicron (app-extension.css), read as text. Run with `npm test`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const css = readFileSync(join(import.meta.dirname, "..", "app-extension.css"), "utf8");
/** The file without its comments, so a rule is never found in prose. */
const rules = css.replace(/\/\*[\s\S]*?\*\//g, "");

test("the app declares its theme: all 28 slots, 14 per ground, as raw colours (Unicron 1)", () => {
  const block = /\[data-theme="[a-z]+"\]\s*\{([^}]*)\}/.exec(rules);
  assert.ok(block, "no theme block");
  const slots = [...block[1].matchAll(/--g-theme-(graphite|stone)-([a-z-]+):\s*(#[0-9A-Fa-f]{6});/g)];
  assert.equal(slots.length, 28);
  for (const ground of ["graphite", "stone"]) {
    assert.deepEqual(
      slots.filter((s) => s[1] === ground).map((s) => s[2]),
      ["ground", "raised", "rule", "grid-dot", "faint", "label", "secondary", "body", "primary-fill", "primary-on-fill", "primary-text", "primary-soft", "primary-display", "live"],
    );
  }
  // Raw colours live in the theme block only.
  assert.equal(rules.replace(block[0], "").match(/#[0-9A-Fa-f]{3,8}\b/g), null);
});

test("small text takes Unicron's small-text inks; no core role is redefined and nothing is mixed (Synapse 1)", () => {
  assert.doesNotMatch(css, /TEMPORARY/);
  assert.doesNotMatch(rules, /color-mix\(/);
  for (const role of ["--text-label", "--primary-text", "--critical-text", "--secondary-live", "--live-text"]) {
    assert.doesNotMatch(rules, new RegExp(`(^|[\\s;{])${role}:`), `${role} is the core's`);
  }
  for (const [utility, ink] of [
    ["text-label", "small-label"], ["muted-foreground", "small-label"], ["primary-text", "small-primary"],
    ["critical-text", "small-critical"], ["destructive", "small-critical"], ["secondary-live", "small-live"], ["running-foreground", "small-live"],
  ]) {
    assert.match(rules, new RegExp(`--text-color-${utility}: var\\(--${ink}\\);`), utility);
  }
  assert.match(rules, /--muted-foreground: var\(--small-label\);/);
});

test("persona blue is swatch 09 and rose is plum 11 (Synapse 11)", () => {
  assert.match(rules, /--persona-blue: var\(--swatch-09\);/);
  assert.match(rules, /--persona-rose: var\(--swatch-11\);/);
});
