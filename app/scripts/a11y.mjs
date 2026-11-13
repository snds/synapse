#!/usr/bin/env node
// Exit test S10's automated half (docs/stage-2/STAGE-2.md): axe-core on every screen, in light
// and dark, in a headless Chrome driven over its DevTools protocol. No browser is downloaded: it
// uses the Chrome or Chromium already on the machine (GitHub's runners have one).
//
// The app runs on its sample data (a plain browser has no engine), so every screen renders the
// same components it does in the app. The screens are listed in screens.mjs, and the browser is
// driven through headless.mjs; shots.mjs (the screenshots) shares both.
//
// The sample opens every page load with a question in a dialog, and an agent's call follows a few
// seconds later (screens.mjs, INTERRUPTIONS). Until 2026-11-13 this check never answered them, so
// on most screens axe judged the dialog and skipped the page behind it. Now each is checked while
// it's on show, then answered as a person would, and each screen is reached by its address in that
// same window (headless.mjs, walk). A screen that a dialog still covers fails the run.
//
// The gate: WCAG 2.2 A and AA, except for contrast, where APCA is primary and WCAG is the fallback
// (Sean, 2026-10-17). Text contrast is gated on APCA Bronze, APCA's minimum (apca-check's rules on
// the reference apca-w3): Lc 75 under 16px, 60 from 16px, 45 from 32px. A serious or critical gate
// finding fails the run. Reported but not gating: WCAG 1.4.3's ratio (the fallback), APCA Silver+
// (the size-and-weight target), and best practices. Non-text contrast (borders, icons, focus rings)
// isn't checked by either rule set; it stays with the visual review.
//
// A clean run means no violation a machine can detect, never "accessible": automated rules find
// roughly a third of real problems. Keyboard paths and screen-reader use still need people.
//
// Usage: node scripts/a11y.mjs [--url <served app>] [--out <results.json>]
//   Without --url it builds the app if needed and serves dist/ with `vite preview`.
//   CHROME=<path> picks the browser.

import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import { findChrome, launch, sleep, walk } from "./headless.mjs";
import { INTERRUPTIONS, SCREENS, THEMES } from "./screens.mjs";

const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};

const GATE_TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22a", "wcag22aa", "apca-bronze"];
/** Rules that report without gating: WCAG's contrast ratio is the fallback; Silver+ is the target. */
const ADVISORY = new Set(["color-contrast", "color-contrast-apca-silver"]);

/** apca-check's rules, bundled for the page and pointed at the axe already loaded there. */
async function apcaBundle() {
  const out = await build({
    root: APP,
    configFile: false,
    logLevel: "silent",
    build: {
      write: false,
      lib: { entry: path.join(APP, "scripts", "apca-entry.js"), formats: ["iife"], name: "syApca" },
      rollupOptions: { external: ["axe-core"], output: { globals: { "axe-core": "axe" } } },
    },
  });
  return (Array.isArray(out) ? out[0] : out).output[0].code;
}

async function serve() {
  if (!fs.existsSync(path.join(APP, "dist", "index.html"))) {
    const b = spawnSync("npx", ["vite", "build"], { cwd: APP, stdio: "inherit" });
    if (b.status) throw new Error("the app didn't build");
  }
  const port = 4300 + Math.floor(Math.random() * 500);
  const server = spawn("npx", ["vite", "preview", "--port", String(port), "--strictPort"], {
    cwd: APP,
    env: { ...process.env, NO_COLOR: "1" },
  });
  const url = `http://localhost:${port}`;
  // Ready when it answers (its log is colored on CI, so it isn't parsed).
  for (let waited = 0; ; waited += 200) {
    if (await fetch(url).then((r) => r.ok, () => false)) break;
    if (waited > 30_000 || server.exitCode !== null) throw new Error("vite preview didn't start");
    await sleep(200);
  }
  return { url, stop: () => server.kill() };
}

async function main() {
  const chromePath = findChrome();
  if (!chromePath) {
    console.error("S10: no Chrome or Chromium found; set CHROME=<path>. Nothing was checked.");
    return 2;
  }
  const served = opt("--url") ? { url: opt("--url"), stop: () => {} } : await serve();
  const findings = [];
  const screens = [];
  let unmeasured = 0;
  const unmeasuredWhy = [];
  /** Screens the walk couldn't reach (a dialog still covered it, or it never rendered): a failed run. */
  const unreached = [];
  /** Sample interruptions that never showed: noted, since there was nothing to check. */
  const missing = new Set();
  const asked = new Set();
  let browser;
  try {
    browser = await launch(chromePath, { width: 1280, height: 800, profile: "sy-a11y-" });
    const { page, evaluate } = browser;
    const axe = fs.readFileSync(path.join(APP, "node_modules", "axe-core", "axe.min.js"), "utf8");
    const apca = await apcaBundle();
    for (const theme of THEMES) {
      await page("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
      /** axe on what's on show now, recorded under `name`. */
      const check = async (name) => {
        if (!(await evaluate(`typeof window.axe === "object"`))) {
          await evaluate(axe);
          await evaluate(apca);
        }
        const run = await evaluate(`axe.run(document, { resultTypes: ["violations", "incomplete"] }).then((r) => ({
          violations: r.violations.map((v) => ({
            rule: v.id, impact: v.impact, tags: v.tags, help: v.help, url: v.helpUrl,
            nodes: v.nodes.map((n) => ({ target: n.target.join(" "), summary: n.failureSummary })),
          })),
          unmeasured: r.incomplete.filter((v) => v.id === "color-contrast-apca-bronze").reduce((a, v) => a + v.nodes.length, 0),
          unmeasuredWhy: r.incomplete.filter((v) => v.id === "color-contrast").flatMap((v) => v.nodes.map((n) => [n.target.join(" ").slice(0, 70), (n.any[0] || {}).message || ""])),
        }))`);
        const result = run.violations;
        unmeasured += run.unmeasured;
        unmeasuredWhy.push(...run.unmeasuredWhy.map(([t, m]) => ({ screen: name, theme, target: t, why: m })));
        screens.push({ screen: name, theme, violations: result.length });
        for (const v of result) {
          const gate = !ADVISORY.has(v.rule) && v.tags.some((t) => GATE_TAGS.includes(t));
          findings.push({
            id: `${v.rule}@${name}/${theme}`,
            severity: v.impact,
            rule: v.rule,
            selector: v.nodes[0]?.target ?? "",
            message: v.help,
            wcag: v.tags.filter((t) => /^wcag\d/.test(t)),
            gate,
            screen: name,
            theme,
            nodes: v.nodes.length,
            examples: v.nodes,
            url: v.url,
          });
        }
      };
      // Each interruption is checked while it's on show; then it's answered and each screen behind
      // it is checked (headless.mjs, walk).
      await walk(browser, served.url, SCREENS, INTERRUPTIONS, {
        interruption: (it) => {
          asked.add(it.name);
          return check(it.name);
        },
        screen: (screen) => check(screen.name),
        failed: (screen, e) => unreached.push({ screen: screen.name, theme, why: e.message }),
        missing: (name) => missing.add(`"${name}" (${theme})`),
      });
    }
  } finally {
    await browser?.close();
    served.stop();
  }

  const serious = findings.filter((f) => f.gate && (f.severity === "serious" || f.severity === "critical"));
  const byRule = new Map();
  for (const f of findings) {
    const why = f.rule === "color-contrast" ? ", WCAG fallback" : f.rule === "color-contrast-apca-silver" ? ", APCA Silver+ target" : f.gate ? "" : ", best practice";
    const key = `${f.rule} (${f.severity}${why})`;
    byRule.set(key, [...(byRule.get(key) ?? []), f]);
  }
  const count = (rule) => findings.filter((f) => f.rule === rule).reduce((a, f) => a + f.nodes, 0);
  console.log(`S10 axe-core: ${SCREENS.length} screens and ${asked.size} sample interruptions × ${THEMES.length} themes; ${findings.length} findings, ${serious.length} serious or critical (WCAG 2.2 A/AA, contrast by APCA Bronze)`);
  console.log(`  contrast: APCA Bronze ${count("color-contrast-apca-bronze")} elements below; Silver+ ${count("color-contrast-apca-silver")}; WCAG fallback ${count("color-contrast")}; ${unmeasured} couldn't be measured`);
  for (const [rule, list] of [...byRule].sort()) {
    const where = [...new Set(list.map((f) => `${f.screen}/${f.theme}`))];
    console.log(`  ${rule}: ${list.reduce((a, f) => a + f.nodes, 0)} elements on ${where.length} screen states, e.g. ${list[0].selector} (${where.slice(0, 3).join("; ")})`);
  }
  for (const u of unreached) console.log(`  NOT CHECKED ${u.screen}/${u.theme}: ${u.why}`);
  for (const m of missing) console.log(`  note: the sample's ${m} never showed; if it no longer has it, take it out of INTERRUPTIONS in screens.mjs`);
  const out = opt("--out");
  if (out) fs.writeFileSync(out, JSON.stringify({ screens, findings, unmeasured, unmeasuredWhy, unreached }, null, 2));
  // A screen that couldn't be reached wasn't checked, so the run can't pass.
  return serious.length || unreached.length ? 1 : 0;
}

main().then(
  (code) => process.exit(code),
  (e) => {
    console.error(`S10: ${e.message}`);
    process.exit(2);
  },
);
