#!/usr/bin/env node
// Token lint: the app's code uses Unicron tokens, never raw colors or lengths. It feeds VD-01 in the
// design checks (`runs` in ../../.design-harness.json). Nothing here blocks: CI doesn't run it, and
// the design checks only warn. Based on Warpcore's scripts/lint-tokens.mjs.
//
//   (a) No color literals in .ts, .tsx or .css: hex, rgb(), hsl(), oklch() and friends. A color made
//       only of tokens, such as oklch(var(--l) var(--c) var(--h)), is fine.
//   (b) No Tailwind palette classes (bg-blue-500).
//   (c) No raw lengths in Tailwind arbitrary values (w-[12px]), and no raw values in inline styles.
//   (d) No raw lengths in CSS, except on app-only component knobs (--c-*), which exist to hold them.
//
//   (e) The one place raw colors belong: the app's own accent, in the theme slots that Unicron leaves
//       to each app (`themeSlots` in @unicron/tokens, so the list follows the installed version).
//
// Type sizes set by token classes aren't checked. Skipped, because they aren't the app's own screen:
//   - tests, and src/mock: sample data, where a color is content;
//   - kit-page.ts, and qrSvg in RecoveryView.tsx: a page for printing, which loads no tokens.
//
// Run: npm run lint:tokens [-- dir] · exit 1 with every finding listed, 0 when clean.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const app = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const root = path.resolve(process.argv[2] ?? path.join(app, "src"));
const SKIP = [/(^|\/)src\/mock\//, /(^|\/)places\/devices\/kit-page\.ts$/, /\.test\.tsx?$/];
/** One function to skip in a file that is otherwise checked. */
const SKIP_FUNCTION = [{ file: /(^|\/)places\/devices\/RecoveryView\.tsx$/, name: "qrSvg" }];

const COLOR = /#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb|color)\(/g;
/** What may follow "oklch(": only var() tokens without a fallback, spaces, and a slash before the alpha. */
const TOKENS_ONLY = /^(?:\s|\/|var\(\s*--[\w-]+\s*\))+\)/;
const PALETTE_CLASS =
  /\b(?:bg|text|border|ring|fill|stroke|from|via|to|outline|divide|shadow|accent|caret|decoration|placeholder)-(?:(?:red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose|slate|gray|zinc|neutral|stone)-\d{2,3}|black|white)\b/g;
const LENGTH = /(?<![\w.-])-?\d*\.?\d+(?:px|rem|em|ch|vh|vw|dvh|dvw)\b/;
const ARBITRARY = /[\w-]+-\[[^\]\s]*\]/g;
const INLINE_STYLE = /style=\{\{[^}]*\}\}/g;
const DECLARATION = /([\w-]+)\s*:\s*([^;{}]+);/g;

/** The slots each app gives a raw color: its accent, per ground. */
const SLOTS = new Set(JSON.parse(fs.readFileSync(path.join(app, "node_modules/@unicron/tokens/dist/tokens.json"), "utf8")).themeSlots);
/** The spans of a CSS file that are a theme slot's value. */
const slotValues = (text) => [...text.matchAll(DECLARATION)].filter((m) => SLOTS.has(m[1])).map((m) => [m.index, m.index + m[0].length]);

const posix = (p) => p.replaceAll("\\", "/");
/** Blanks text but keeps its newlines, so a finding's line number stays true. */
const blank = (s) => s.replace(/[^\n]/g, " ");

function walk(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return walk(full);
    return /\.(ts|tsx|css)$/.test(entry.name) && !SKIP.some((s) => s.test(posix(full))) ? [full] : [];
  });
}

function read(file) {
  let text = fs.readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//g, blank).replace(/(^|\s)\/\/.*$/gm, blank);
  for (const skip of SKIP_FUNCTION) {
    // A top-level function ends at the first line that is only a closing brace.
    if (skip.file.test(posix(file))) text = text.replace(new RegExp(`^(?:export )?function ${skip.name}\\([\\s\\S]*?^\\}`, "m"), blank);
  }
  return text;
}

const found = { color: [], length: [] };
function report(kind, file, text, index, what) {
  found[kind].push(`${posix(path.relative(app, file))}:${text.slice(0, index).split("\n").length}: ${what}`);
}

for (const file of walk(root)) {
  const text = read(file);
  const slots = file.endsWith(".css") ? slotValues(text) : [];
  for (const m of text.matchAll(COLOR)) {
    if (slots.some(([from, to]) => m.index >= from && m.index < to)) continue;
    if (m[0].endsWith("(") && TOKENS_ONLY.test(text.slice(m.index + m[0].length))) continue;
    report("color", file, text, m.index, `raw color "${m[0]}"`);
  }
  if (file.endsWith(".css")) {
    for (const m of text.matchAll(DECLARATION)) {
      if (!m[1].startsWith("--c-") && LENGTH.test(m[2])) report("length", file, text, m.index, `raw length in "${m[0].trim()}"`);
    }
    continue;
  }
  for (const m of text.matchAll(PALETTE_CLASS)) report("color", file, text, m.index, `palette class "${m[0]}"`);
  for (const m of text.matchAll(ARBITRARY)) {
    if (LENGTH.test(m[0].slice(m[0].indexOf("[")))) report("length", file, text, m.index, `raw length in "${m[0]}"`);
  }
  for (const m of text.matchAll(INLINE_STYLE)) {
    if (/:\s*["'`]?-?\d/.test(m[0])) report("length", file, text, m.index, `raw value in "${m[0]}"`);
  }
}

const total = found.color.length + found.length.length;
for (const line of [...found.color, ...found.length]) console.log(`  ${line}`);
// Last, because the design checks keep only the end of the output.
console.log(total ? `Token lint: ${found.color.length} raw colors, ${found.length.length} raw lengths` : "Token lint: clean");
process.exit(total ? 1 : 0);
