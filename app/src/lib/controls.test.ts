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
  }
  assert.deepEqual(found, []);
});
