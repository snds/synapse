// Control heights (decisions.md, D231, which amends Sean's one-height rule of 2026-10-17 for
// Unicron 1.0): a control takes the size the design draws. M (40px) is the default and needs no
// `size`. S (32px, `size="sm"`) is for the ghost and text actions the briefs name: a row's action,
// a toolbar's, a status line's. L (48px) belongs to the floating controls, which are FloatButtons
// with sizes of their own, so no control here asks for `lg`. Nothing asks for `xs`. The old rule's
// reason still holds and is checked by eye (rules.md 12): never two heights in one row.
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { test } from "node:test";

const CONTROLS = ["Button", "IconButton", "NativeSelect", "Toggle", "ToggleGroup", "ToggleGroupItem", "Input", "InputGroup", "InputGroupButton", "Textarea"];
// Every .tsx under src, wherever it lives: the views in components/, each place's own in places/,
// and the shared parts. Each is named by its path from src (`components/Page.tsx`).
const src = join(import.meta.dirname, "..");
const under = (dir: string): string[] =>
  readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? under(p) : p.endsWith(".tsx") ? [relative(src, p)] : [];
  });
const FILES = under(src);
const read = (file: string) => readFileSync(join(src, file), "utf8");

// Screens move between folders; a move must never leave these rules reading nothing.
test("the rules below read every screen, the ones under places/ too", () => {
  assert.ok(FILES.some((f) => f.startsWith("places/")), "the scan found no .tsx under places/");
  assert.ok(FILES.some((f) => f.startsWith("components/")), "the scan found no .tsx under components/");
});

// Controls sized against the rule, all in Settings' sections, which were written to the one-height
// rule's exception list before the scan read every folder (2026-11-14). They are listed, not
// excused: the list may only shrink (each goes when its section is rebuilt), and a control sized
// against the rule anywhere else fails.
const KNOWN_SIZES = [
  'components/settings/AccessSection.tsx: <Button size="sm">',
  ...Array<string>(2).fill('components/settings/AccessSection.tsx: <Button variant="outline" size="sm">'),
  ...Array<string>(3).fill('components/settings/PrefsBackup.tsx: <Button variant="outline" size="sm">'),
  'components/settings/WorkspaceSections.tsx: <Button size="lg">',
];

/** The kinds a small (S) control may be: text only, no fill and no outline. */
const SMALL_KINDS = ["ghost", "ghost-muted", "ghost-destructive", "link", "needs-you-text"];

test("controls take the size the design draws: M by default, S for ghost and text actions only", () => {
  const found: string[] = [];
  for (const file of [...FILES].sort()) {
    const text = read(file);
    // Each opening tag of a control, across lines, up to its first unquoted ">".
    for (const m of text.matchAll(new RegExp(`<(${CONTROLS.join("|")})\\b((?:[^>"{]|"[^"]*"|\\{[^}]*\\})*)>`, "g"))) {
      const size = /\bsize="(xs|sm|lg)"/.exec(m[2])?.[1];
      if (!size) continue;
      const variant = /\bvariant="([^"]*)"/.exec(m[2])?.[1];
      if (size === "sm" && variant && SMALL_KINDS.includes(variant)) continue;
      found.push(`${file}: <${m[1]}${variant ? ` variant="${variant}"` : ""} size="${size}">`);
    }
    // A link drawn as a button asks for its size the same way.
    for (const m of text.matchAll(/buttonVariants\(\{([^}]*)\}/g)) {
      const size = /\bsize: "(xs|sm|lg)"/.exec(m[1])?.[1];
      if (!size) continue;
      const variant = /\bvariant: "([^"]*)"/.exec(m[1])?.[1];
      if (size === "sm" && variant && SMALL_KINDS.includes(variant)) continue;
      found.push(`${file}: buttonVariants${variant ? ` variant "${variant}"` : ""} size "${size}"`);
    }
  }
  assert.deepEqual(found, KNOWN_SIZES);
});

// Sean's UI review (2026-10-18): bars across the top of panes, side by side in the Library, were
// three heights. Every pane bar and toolbar row is a PaneBar (Page.tsx), one 48px height. A hand-made
// bar (a flex row centered with a bottom border) anywhere else would bring its own height back.
test("pane bars are PaneBars, one height", () => {
  const found: string[] = [];
  for (const file of FILES.filter((f) => f !== "components/Page.tsx")) {
    const text = read(file);
    for (const m of text.matchAll(/className="([^"]*)"/g)) {
      const cls = m[1].split(/\s+/);
      if (cls.includes("border-b") && cls.includes("flex") && cls.includes("items-center")) found.push(`${file}: ${m[1]}`);
    }
  }
  assert.deepEqual(found, []);
});

// Sean's UI review round 2 (2026-10-20, F14): text sizes come from the text roles (type-page-title,
// type-section-title, type-group-title, type-body, type-body-strong, type-support, type-meta,
// type-overline, from Unicron 0.14), not hand-picked pixels. 11 and 13 px labels made by hand in
// ten places were why nothing read as a heading. Sizes relative to their text (em) stay allowed.
test("text sizes come from the text roles, not raw pixels", () => {
  const found: string[] = [];
  for (const file of FILES) {
    const text = read(file);
    for (const m of text.matchAll(/\btext-\[(\d+(?:\.\d+)?(?:px|rem))\]/g)) found.push(`${file}: text-[${m[1]}]`);
  }
  assert.deepEqual(found, []);
});

// A link drawn as a button (Link className={buttonVariants(…)}) carries the base's
// border-transparent and the outline's border-border at once; without a merge the transparent one
// won in light mode, so links lost their edge beside real buttons (2026-10-20). Real buttons merge
// their classes; a link has to pass them through cn() too.
test("links drawn as buttons merge their classes", () => {
  const found: string[] = [];
  for (const file of FILES) {
    const text = read(file);
    if (/className=\{buttonVariants\(/.test(text)) found.push(file);
  }
  assert.deepEqual(found, []);
});
