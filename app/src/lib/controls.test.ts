// Sean's UI review (2026-10-17): every field and button shares one height. Unicron's controls all
// default to 32px (h-8); its smaller sizes (sm 28px, xs 24px) made rows with mixed heights, such
// as the page header's search button between two 32px icon buttons. So the app never asks for them.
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

// Until 2026-11-14 this rule read only the files directly in components/. Reading every folder
// found ten sized buttons in Settings' sections, which it had never looked at. They are listed,
// not excused: the list may only shrink (each goes when its section is rebuilt), and a sized
// control anywhere else still fails. The rule itself is up for Sean's review (decisions.md, D231).
const KNOWN_SIZES = [
  ...Array<string>(4).fill('components/settings/AccessSection.tsx: <Button size="sm">'),
  'components/settings/ConnectionSections.tsx: <Button size="sm">',
  'components/settings/Controls.tsx: <Button size="sm">',
  ...Array<string>(3).fill('components/settings/PrefsBackup.tsx: <Button size="sm">'),
  'components/settings/WorkspaceSections.tsx: <Button size="lg">',
];

test("controls use Unicron's one default height", () => {
  const found: string[] = [];
  for (const file of [...FILES].sort()) {
    const text = read(file);
    // Each opening tag of a control, across lines, up to its first unquoted ">".
    for (const m of text.matchAll(new RegExp(`<(${CONTROLS.join("|")})\\b((?:[^>"{]|"[^"]*"|\\{[^}]*\\})*)>`, "g"))) {
      const size = /\bsize="(xs|sm|lg)"/.exec(m[2]);
      if (size) found.push(`${file}: <${m[1]} size="${size[1]}">`);
    }
    // A link drawn as a button asks for its size the same way.
    for (const m of text.matchAll(/buttonVariants\(\{[^}]*\bsize: "(xs|sm|lg)"/g)) found.push(`${file}: buttonVariants size "${m[1]}"`);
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
