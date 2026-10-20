// Sean's UI review (2026-10-17): every field and button shares one height. Unicron's controls all
// default to 32px (h-8); its smaller sizes (sm 28px, xs 24px) made rows with mixed heights, such
// as the page header's search button between two 32px icon buttons. So the app never asks for them.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const CONTROLS = ["Button", "IconButton", "NativeSelect", "Toggle", "ToggleGroup", "ToggleGroupItem", "Input", "InputGroup", "InputGroupButton", "Textarea"];
const dir = join(import.meta.dirname, "../components");

test("controls use Unicron's one default height", () => {
  const found: string[] = [];
  for (const file of readdirSync(dir).filter((f) => f.endsWith(".tsx"))) {
    const text = readFileSync(join(dir, file), "utf8");
    // Each opening tag of a control, across lines, up to its first unquoted ">".
    for (const m of text.matchAll(new RegExp(`<(${CONTROLS.join("|")})\\b((?:[^>"{]|"[^"]*"|\\{[^}]*\\})*)>`, "g"))) {
      const size = /\bsize="(xs|sm|lg)"/.exec(m[2]);
      if (size) found.push(`${file}: <${m[1]} size="${size[1]}">`);
    }
    // A link drawn as a button asks for its size the same way.
    for (const m of text.matchAll(/buttonVariants\(\{[^}]*\bsize: "(xs|sm|lg)"/g)) found.push(`${file}: buttonVariants size "${m[1]}"`);
  }
  assert.deepEqual(found, []);
});

// Sean's UI review (2026-10-18): bars across the top of panes, side by side in the Library, were
// three heights. Every pane bar and toolbar row is a PaneBar (Page.tsx), one 48px height. A hand-made
// bar (a flex row centered with a bottom border) anywhere else would bring its own height back.
test("pane bars are PaneBars, one height", () => {
  const found: string[] = [];
  for (const file of readdirSync(dir).filter((f) => f.endsWith(".tsx") && f !== "Page.tsx")) {
    const text = readFileSync(join(dir, file), "utf8");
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
  for (const file of readdirSync(dir).filter((f) => f.endsWith(".tsx"))) {
    const text = readFileSync(join(dir, file), "utf8");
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
  for (const file of readdirSync(dir).filter((f) => f.endsWith(".tsx"))) {
    const text = readFileSync(join(dir, file), "utf8");
    if (/className=\{buttonVariants\(/.test(text)) found.push(file);
  }
  assert.deepEqual(found, []);
});
