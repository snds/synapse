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
// isn't checked by either rule set; it stays with the visual review. One exception (Sean,
// 2026-12-01): an APCA Bronze miss on Unicron 2.0's shared colours that clears WCAG 2's 4.5:1 is
// reported as accepted, not gated; one on this app's own accent still gates (ACCENT below).
//
// Every screen is walked twice: in a desktop window (1280×800) and as a phone (390×844, touch),
// where the shell is the phone's floating chrome and every layer is a sheet. The same gate rules
// apply to both. A screen's line in the report is its name, with "@ phone" for the phone's walk.
//
// On the phone's walk each control's touch target is measured too (Unicron contract 6.6: 44 px,
// counting the hit area a control extends beyond its box). A target under 44 px fails the run
// when it is in the shell's chrome, or on a screen whose entry has `sean` (a screen built to the
// 2026-11 design; an entry marked `sean.pending` is one Sean will be sent, not rebuilt yet); on a
// screen not rebuilt yet it is listed, not gating, for the lane that rebuilds it. On the same
// screens the phone's layout is checked: no text squeezed into a column a few words wide, and no
// control running off the right edge (SQUEEZED).
//
// A clean run means no violation a machine can detect, never "accessible": automated rules find
// roughly a third of real problems. Keyboard paths and screen-reader use still need people.
//
// Every screen's name is printed as it starts and as it ends. Each has a time limit (headless.mjs,
// SCREEN_MS, 45 s); one that runs out of time fails the run, named, and the walk goes on. The
// whole run has a cap too (A11Y_MINUTES, 35), well inside CI's 60-minute job.
//
// Usage: node scripts/a11y.mjs [--url <served app>] [--out <results.json>] [--only <text>]
//   Without --url it builds the app if needed and serves dist/ with `vite preview`.
//   --only walks only the screens whose name holds <text> (any case), for a quick look.
//   CHROME=<path> picks the browser.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build, preview } from "vite";
import { findChrome, launch, resize, walk } from "./headless.mjs";
import { INTERRUPTIONS, SCREENS, THEMES } from "./screens.mjs";

const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};

/**
 * Script: text squeezed into a column too narrow to read, and controls that run off the screen's
 * right edge, on show now. Squeezed: a run of text of more than 8 characters, under 80 px wide and
 * taller than three of its lines (a label column a phone left 40 px, so help wraps a word a line).
 * Run on the phone's walk; it gates on built screens, as the touch targets do.
 */
const SQUEEZED = `(() => {
  const out = [];
  const top = [...document.querySelectorAll("[role=dialog], [role=alertdialog], [role=menu]")].filter((d) => d.getClientRects().length).pop();
  const root = top ?? document.body;
  // A control in a row that scrolls sideways (a chip row) is meant to run past the edge.
  const scrolls = (el) => { for (let a = el.parentElement; a && a !== document.body; a = a.parentElement) if (/auto|scroll|hidden|clip/.test(getComputedStyle(a).overflowX)) return true; return false; };
  for (const el of root.querySelectorAll("*")) {
    if (el.closest("[inert], [aria-hidden='true'], [data-sonner-toaster], svg")) continue;
    if (!el.getClientRects().length) continue;
    const text = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent).join("").trim();
    const r = el.getBoundingClientRect();
    const cs = getComputedStyle(el);
    if (text.length > 8 && r.width > 0 && r.width < 80) {
      const lh = parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.4;
      if (r.height > 3 * lh + 1) out.push({ what: "squeezed", text: text.slice(0, 30), w: Math.round(r.width) });
    }
    if (el.matches("input, select, textarea, button, [role=combobox]") && r.width > 0 && r.right > innerWidth + 1 && !scrolls(el)) {
      out.push({ what: "past the edge", text: (el.getAttribute("aria-label") || el.textContent || el.id || el.tagName).trim().slice(0, 30), w: Math.round(r.right) });
    }
  }
  return out;
})()`;

/** The two walks: a desktop window, and a phone held upright (touch, so pointers are coarse). */
const VIEWPORTS = [
  { name: "desktop", width: 1280, height: 800, mobile: false },
  { name: "phone", width: 390, height: 844, mobile: true },
];
/** The least a touch target measures, each way (Unicron's `--size-touch-min`). */
const TOUCH_MIN = 44;

/**
 * Script: every control on show whose touch target is under `TOUCH_MIN` px wide or tall. A
 * control's target is its own box, or the larger hit area it extends with a pseudo-element
 * (Unicron's `hit-area`), or the label that wraps it. Left out: controls that can't be pressed
 * (disabled, hidden, inert, under a modal layer), links inside a sentence (WCAG 2.5.8's inline
 * exception), and the browser's own controls. `chrome` says the control is the shell's.
 */
const TOUCH_TARGETS = `(() => {
  const MIN = ${TOUCH_MIN};
  const out = [];
  const px = (v) => (v.endsWith("px") ? parseFloat(v) : 0);
  const size = (el) => {
    const r = el.getBoundingClientRect();
    let w = r.width, h = r.height;
    for (const pseudo of ["::before", "::after"]) {
      const s = getComputedStyle(el, pseudo);
      if (s.content === "none" || s.position !== "absolute" || s.pointerEvents === "none") continue;
      w = Math.max(w, px(s.width));
      h = Math.max(h, px(s.height));
    }
    return { w, h, r };
  };
  const top = [...document.querySelectorAll("[role=dialog], [role=alertdialog], [role=menu]")].filter((d) => d.getClientRects().length).pop();
  for (const el of document.querySelectorAll("a[href], button, input:not([type=hidden]), select, textarea, summary, [role=button], [role=link], [role=tab], [role=menuitem], [role=menuitemradio], [role=menuitemcheckbox], [role=checkbox], [role=radio], [role=switch], [role=option]")) {
    if (el.disabled || el.getAttribute("aria-disabled") === "true" || el.getAttribute("aria-hidden") === "true") continue;
    if (el.closest("[inert], [aria-hidden='true'], [data-sonner-toaster]")) continue;
    if (top && !top.contains(el)) continue;
    const cs = getComputedStyle(el);
    if (cs.visibility === "hidden" || cs.display === "none" || cs.pointerEvents === "none" || !el.getClientRects().length) continue;
    let { w, h, r } = size(el);
    if (w === 0 || h === 0) continue;
    // A visually hidden input (a switch's, a checkbox's) is pressed through what draws it.
    if (w <= 1 || h <= 1) continue;
    // A link or button in a line of text.
    if (cs.display === "inline" && el.parentElement && [...el.parentElement.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) continue;
    const label = el.closest("label");
    if (label) {
      const l = size(label);
      w = Math.max(w, l.w);
      h = Math.max(h, l.h);
    }
    // A control that fills a row someone else sized (a stretched link over a list row) takes the row's target.
    if (w >= MIN - 0.5 && h >= MIN - 0.5) continue;
    const name = (el.getAttribute("aria-label") || el.textContent || el.getAttribute("title") || el.getAttribute("placeholder") || "").trim().replace(/\\s+/g, " ").slice(0, 40);
    out.push({
      what: el.tagName.toLowerCase() + (el.getAttribute("data-slot") ? "[data-slot=" + el.getAttribute("data-slot") + "]" : el.getAttribute("role") ? "[role=" + el.getAttribute("role") + "]" : ""),
      name,
      w: Math.round(w), h: Math.round(h),
      chrome: !!el.closest("[data-slot=app-frame-top-row], [data-slot=app-frame-bottom-row], [data-slot=accessory], [data-slot=tab-bar], [data-slot=page-head], [data-slot=app-frame-page-head], [data-slot=top-bar]"),
    });
  }
  return out;
})()`;

const GATE_TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22a", "wcag22aa", "apca-bronze"];
/** Rules that report without gating: WCAG's contrast ratio is the fallback; Silver+ is the target. */
const ADVISORY = new Set(["color-contrast", "color-contrast-apca-silver"]);

/**
 * Unicron 2.0's shared colours (Figma, published 2026-11-24) were solved to WCAG 2's 4.5:1, not to
 * APCA's floors, and Sean chose (2026-12-01) to accept them at that: an APCA Bronze miss whose pair
 * clears 4.5:1 is reported, not gated, unless it involves this app's own accent, which is ours to fix.
 * This is the same line Unicron's own gate draws with its FIGMA_2 exceptions.
 */
const ACCENT = new Set(
  (fs.readFileSync(path.join(APP, "src", "app-extension.css"), "utf8").match(/#[0-9a-f]{6}/gi) ?? [])
    .map((h) => h.toLowerCase())
    .filter((h) => h !== "#ffffff"),
);
const luminance = (hex) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
/** Whether one APCA Bronze miss is a shared Unicron colour that clears WCAG 2's 4.5:1. */
function sharedAtWcag(summary) {
  const m = /foreground color: (#[0-9a-f]{6}), background color: (#[0-9a-f]{6})/i.exec(summary ?? "");
  if (!m) return false;
  const [fg, bg] = [m[1].toLowerCase(), m[2].toLowerCase()];
  if (ACCENT.has(fg) || ACCENT.has(bg)) return false;
  const [a, b] = [luminance(fg), luminance(bg)];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) >= 4.5;
}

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

/**
 * Serves dist/ from this process, so the server can't outlive the run: a child `npx vite preview`
 * left its vite grandchild listening after every run. A11Y_PORT picks the first port to try;
 * a taken port moves to the next free one, and the URL the server reports is the one used.
 */
async function serve() {
  if (!fs.existsSync(path.join(APP, "dist", "index.html"))) {
    await build({ root: APP, logLevel: "error" });
  }
  const port = Number(process.env.A11Y_PORT) || 4300 + Math.floor(Math.random() * 500);
  const server = await preview({ root: APP, logLevel: "error", preview: { port, strictPort: false } });
  const url = server.resolvedUrls?.local[0]?.replace(/\/$/, "");
  if (!url) throw new Error("vite preview didn't start");
  const stop = () => new Promise((r) => server.httpServer.close(() => r()));
  for (const signal of ["SIGINT", "SIGTERM"]) process.once(signal, () => stop().finally(() => process.exit(130)));
  return { url, stop };
}

/**
 * The whole run's cap, in minutes (A11Y_MINUTES overrides). CI's job has 60 minutes for every
 * step; this one gets 35 of them. A screen not started by then fails the run, naming it.
 */
const CAP_MINUTES = Number(process.env.A11Y_MINUTES) || 35;

async function main() {
  const started = Date.now();
  const deadline = started + CAP_MINUTES * 60_000;
  // If even the cap's own failures can't be written (the browser stopped answering), stop anyway,
  // with a line that says so, rather than wait for the CI job to be cancelled.
  setTimeout(() => {
    console.error(`S10: still running ${CAP_MINUTES + 3} minutes in, past the run's cap; stopped. Nothing after the last "start" line above was checked.`);
    process.exit(1);
  }, (CAP_MINUTES + 3) * 60_000).unref();
  const only = opt("--only")?.toLowerCase();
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
  /** Every screen state walked, by name and size; and the sizes walked. */
  const states = new Set();
  const walked = new Set();
  /** Touch targets under the least size, from the phone's walk. */
  const small = [];
  const squeezed = [];
  const axe = fs.readFileSync(path.join(APP, "node_modules", "axe-core", "axe.min.js"), "utf8");
  const apca = await apcaBundle();
  /**
   * One walk: half the screens at one size in one theme, in a browser of its own. The walks run
   * side by side (A11Y_JOBS at a time, 4 by default), since a walk spends most of its time waiting
   * on the page. Halves, because a desktop screen takes nearly twice as long as a phone's: whole
   * walks left the phone's two jobs idle while the desktop's ran past the cap. Each browser has one page, so none is a background tab that
   * the browser slows down.
   */
  const walkOne = async (viewport, theme, half) => {
    const browser = await launch(chromePath, { width: viewport.width, height: viewport.height, profile: "sy-a11y-" });
    try {
      const { page, evaluate } = browser;
      await resize(browser, { width: viewport.width, height: viewport.height, deviceScaleFactor: 1, mobile: viewport.mobile });
      await page("Emulation.setTouchEmulationEnabled", { enabled: viewport.mobile, maxTouchPoints: viewport.mobile ? 5 : 1 });
      await page("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
      const phone = viewport.name === "phone";
      // A state that exists only in a wider window (the open sidebar's menu) or a narrower one
      // (the phone's chrome) is left out of the other walk, as the screenshots leave it out.
      const widthOf = (sc) => sc.viewport?.width ?? viewport.width;
      const all = SCREENS.filter((sc) => !only || sc.name.toLowerCase().includes(only)).filter((sc) => (!sc.minWidth || widthOf(sc) >= sc.minWidth) && (!sc.maxWidth || widthOf(sc) <= sc.maxWidth));
      const middle = Math.ceil(all.length / 2);
      const list = half === 1 ? all.slice(0, middle) : all.slice(middle);
      if (list.length === 0) return;
      walked.add(viewport.name);
      for (const sc of list) states.add(`${sc.name}@${viewport.name}`);
      /** A screen built to the design at this size: its entry has `sean`, not `pending`, and isn't for another size only. */
      const built = (e) => !!e.sean && !e.sean.pending && (!e.sean.only || e.sean.only.includes(viewport.name));
      /** The touch targets on show now (the phone's walk only), recorded under `name`. `built`: the screen is one built to the design. */
      const touch = async (name, built) => {
        if (!phone) return;
        if (!(await evaluate(`matchMedia("(pointer: coarse)").matches`))) throw new Error("the phone's walk isn't reporting a touch screen, so touch targets can't be measured");
        for (const t of await evaluate(TOUCH_TARGETS)) small.push({ ...t, screen: name, theme, gate: t.chrome || built });
        if (built) for (const t of await evaluate(SQUEEZED)) squeezed.push({ ...t, screen: name, theme });
      };
      /** axe on what's on show now, recorded under `name`. */
      const check = async (plain) => {
        const name = phone ? `${plain} @ phone` : plain;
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
        for (const raw of result) {
          // APCA Bronze misses on the shared colours at WCAG AA are reported apart, not gated (see ACCENT).
          const accepted = raw.rule === "color-contrast-apca-bronze" ? raw.nodes.filter((n) => sharedAtWcag(n.summary)) : [];
          if (accepted.length) {
            findings.push({
              id: `apca-bronze-accepted@${name}/${theme}`, severity: "minor", rule: "apca-bronze-accepted-wcag-aa",
              selector: accepted[0].target, message: "Below APCA Bronze, at WCAG 2 AA: a shared Unicron colour (accepted 2026-12-01)",
              wcag: [], gate: false, screen: name, theme, nodes: accepted.length, examples: accepted, url: raw.url,
            });
          }
          const v = accepted.length ? { ...raw, nodes: raw.nodes.filter((n) => !accepted.includes(n)) } : raw;
          if (v.nodes.length === 0) continue;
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
      await walk(browser, served.url, list, INTERRUPTIONS, {
        interruption: async (it) => {
          asked.add(`${it.name}@${viewport.name}`);
          await check(it.name);
          await touch(`${it.name} @ phone`, built(it));
        },
        screen: async (screen) => {
          await check(screen.name);
          await touch(`${screen.name} @ phone`, built(screen));
        },
        failed: (screen, e) => unreached.push({ screen: phone ? `${screen.name} @ phone` : screen.name, theme, why: e.message }),
        missing: (name) => missing.add(`"${name}" (${viewport.name}, ${theme})`),
      }, { label: `${viewport.name} ${theme} ${half}/2`, deadline });
    } finally {
      await browser.close();
    }
  };
  try {
    const walks = VIEWPORTS.flatMap((viewport) => THEMES.flatMap((theme) => [1, 2].map((half) => [viewport, theme, half])));
    const jobs = Math.max(1, Number(process.env.A11Y_JOBS) || VIEWPORTS.length * THEMES.length);
    const runners = Array.from({ length: Math.min(jobs, walks.length) }, async () => {
      for (let w = walks.shift(); w; w = walks.shift()) await walkOne(...w);
    });
    await Promise.all(runners);
  } finally {
    await served.stop();
  }

  const serious = findings.filter((f) => f.gate && (f.severity === "serious" || f.severity === "critical"));
  const byRule = new Map();
  for (const f of findings) {
    const why = f.rule === "color-contrast" ? ", WCAG fallback" : f.rule === "color-contrast-apca-silver" ? ", APCA Silver+ target" : f.gate ? "" : ", best practice";
    const key = `${f.rule} (${f.severity}${why})`;
    byRule.set(key, [...(byRule.get(key) ?? []), f]);
  }
  const count = (rule) => findings.filter((f) => f.rule === rule).reduce((a, f) => a + f.nodes, 0);
  const sizes = VIEWPORTS.filter((v) => walked.has(v.name)).map((v) => `${v.name} ${v.width}×${v.height}`).join(" and ");
  console.log(`S10 axe-core: ${states.size} screen states and ${asked.size} sample interruptions (${sizes}) × ${THEMES.length} themes in ${Math.round((Date.now() - started) / 60_000)} min; ${findings.length} findings, ${serious.length} serious or critical (WCAG 2.2 A/AA, contrast by APCA Bronze)`);
  console.log(`  contrast: APCA Bronze ${count("color-contrast-apca-bronze")} elements below; Silver+ ${count("color-contrast-apca-silver")}; WCAG fallback ${count("color-contrast")}; ${unmeasured} couldn't be measured`);
  for (const [rule, list] of [...byRule].sort()) {
    const where = [...new Set(list.map((f) => `${f.screen}/${f.theme}`))];
    console.log(`  ${rule}: ${list.reduce((a, f) => a + f.nodes, 0)} elements on ${where.length} screen states, e.g. ${list[0].selector} (${where.slice(0, 3).join("; ")})`);
    // A finding that fails the run says why, so the log alone is enough to fix it.
    const fails = list.find((f) => f.gate && (f.severity === "serious" || f.severity === "critical"));
    if (fails) console.log(`    why: ${(fails.examples[0]?.summary ?? "").replace(/\s+/g, " ").slice(0, 300)}`);
  }
  // Touch targets, from the phone's walk: the same control on many screens is one line.
  const targets = (list) => {
    const by = new Map();
    for (const t of list) {
      const key = `${t.what} "${t.name}" ${t.w}×${t.h}`;
      by.set(key, [...(by.get(key) ?? []), t.screen]);
    }
    return [...by].map(([key, where]) => ({ key, screens: [...new Set(where)] }));
  };
  const smallGate = targets(small.filter((t) => t.gate));
  const smallNoted = targets(small.filter((t) => !t.gate));
  console.log(`  touch targets (phone, ${TOUCH_MIN} px): ${smallGate.length} under it in the chrome or on a built screen; ${smallNoted.length} on screens not rebuilt yet (listed in --out, not gating)`);
  for (const t of smallGate) console.log(`  TOUCH ${t.key} on ${t.screens.length} screen states, e.g. ${t.screens.slice(0, 2).join("; ")}`);
  console.log(`  phone layout: ${squeezed.length} squeezed texts or controls past the edge on built screens`);
  for (const t of squeezed.slice(0, 20)) console.log(`  LAYOUT ${t.what} "${t.text}" (${t.w} px) on ${t.screen}/${t.theme}`);
  for (const u of unreached) console.log(`  NOT CHECKED ${u.screen}/${u.theme}: ${u.why}`);
  for (const m of missing) console.log(`  note: the sample's ${m} never showed; if it no longer has it, take it out of INTERRUPTIONS in screens.mjs`);
  const out = opt("--out");
  if (out) fs.writeFileSync(out, JSON.stringify({ screens, findings, unmeasured, unmeasuredWhy, unreached, touch: { min: TOUCH_MIN, gate: smallGate, advisory: smallNoted }, squeezed }, null, 2));
  // A screen that couldn't be reached wasn't checked, so the run can't pass; nor can one with a
  // touch target too small in the chrome or on a built screen.
  return serious.length || unreached.length || smallGate.length || squeezed.length ? 1 : 0;
}

main().then(
  (code) => process.exit(code),
  (e) => {
    console.error(`S10: ${e.message}`);
    process.exit(2);
  },
);
