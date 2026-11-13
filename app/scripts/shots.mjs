#!/usr/bin/env node
// Screenshots of every screen, to look at before and after a change to the interface: each screen
// in screens.mjs (the list the accessibility gate uses), at a desktop and a phone size, in light
// and dark. It is for people and agents to compare by eye; nothing here passes or fails on looks.
//
// The app is built from the working tree into a temporary folder (never dist/) and served from
// there, so a picture is always of the code as it stands. It runs on its sample data, as it does
// in any plain browser, in the Chrome or Chromium already on the machine (headless.mjs).
//
// For each size and theme the app is opened once and used as a person would: the sample's own
// interruptions (screens.mjs: the preferences question, an agent's call) are pictured, answered
// and put away, and then each screen is reached by its address in that same window. A screen
// that opens something over the app (the command palette) is followed by a fresh window.
//
// So that two runs of the same code give the same pictures, the page's clock starts at CLOCK,
// in California's time zone and US English. The 3D graph still differs a little from run to run.
//
// Usage: node scripts/shots.mjs [--out <folder>] [--only <text>] [--viewport desktop|phone]
//                               [--theme light|dark] [--scale <n>] [--url <served app>]
//   --out       where the pictures go (default: .shots/ here, which git ignores)
//   --only      only screens whose name or file name contains the text, in any case
//   --scale     device pixels per CSS pixel (default 1, so a picture is 1440×900 or 390×844)
//   --url       an app that's already served (`npm run dev`), instead of building
//   CHROME=<path> picks the browser.
// Files are named <screen>-<desktop|phone>-<light|dark>.png, and shots.json lists them.
// Exit code: 0 when every picture was taken, 1 when a screen didn't load or threw an error,
// 2 when nothing could run.

import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build, preview } from "vite";
import { findChrome, launch, walk } from "./headless.mjs";
import { INTERRUPTIONS, SCREENS, THEMES } from "./screens.mjs";

const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};

/** The two sizes the 2026-11 design is drawn at. The phone also reports a touch screen. */
const VIEWPORTS = [
  { name: "desktop", width: 1440, height: 900, mobile: false },
  { name: "phone", width: 390, height: 844, mobile: true },
];
/** Where the page's clock starts on every run, so "3 days ago" reads the same each time. */
const CLOCK = "2026-11-12T14:26:00-08:00";
const TIME_ZONE = "America/Los_Angeles";
const LOCALE = "en-US";

/** "Health: an issue's sheet" becomes "health-an-issues-sheet". */
const slug = (name) =>
  name.toLowerCase().replace(/['’]/g, "").replace(/&/g, "and").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

/** Runs in the page before any of its script: `Date` starts at CLOCK and keeps ticking from there. */
const fixedClock = `(() => {
  const Real = Date, start = ${Date.parse(CLOCK)}, t0 = performance.now();
  const now = () => Math.round(start + performance.now() - t0);
  function Clock(...a) {
    if (!new.target) return new Real(now()).toString();
    return Reflect.construct(Real, a.length ? a : [now()], new.target);
  }
  Object.setPrototypeOf(Clock, Real);
  Clock.prototype = Real.prototype;
  Clock.now = now;
  globalThis.Date = Clock;
})()`;

/** Builds the working tree into a temporary folder and serves it on a free port. */
async function serve() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "sy-shots-app-"));
  // Errors only: the size notes `npm run build` prints aren't this tool's business.
  await build({ root: APP, logLevel: "error", build: { outDir: dir, emptyOutDir: true } });
  const server = await preview({ root: APP, logLevel: "error", build: { outDir: dir }, preview: { port: 4800, strictPort: false } });
  const url = server.resolvedUrls?.local[0];
  if (!url) throw new Error("vite preview didn't start");
  return {
    url: url.replace(/\/$/, ""),
    stop: async () => {
      await new Promise((r) => server.httpServer.close(r));
      fs.rmSync(dir, { recursive: true, force: true });
    },
  };
}

async function main() {
  if (args.includes("--help") || args.includes("-h")) {
    const text = fs.readFileSync(fileURLToPath(import.meta.url), "utf8");
    console.log(text.slice(text.indexOf("// Usage:"), text.indexOf("\nimport ")).replace(/^\/\/ ?/gm, "").trimEnd());
    return 0;
  }
  const only = opt("--only")?.toLowerCase();
  const scale = Number(opt("--scale") ?? 1);
  const viewports = VIEWPORTS.filter((v) => !opt("--viewport") || v.name === opt("--viewport"));
  const themes = THEMES.filter((t) => !opt("--theme") || t === opt("--theme"));
  const wanted = (name) => !only || name.toLowerCase().includes(only) || slug(name).includes(only);
  let screens = SCREENS.map((s) => ({ ...s, file: slug(s.name) })).filter((s) => wanted(s.name));
  // Only an interruption was asked for: the first screen still has to open for it to show over.
  if (!screens.length && INTERRUPTIONS.some((i) => wanted(i.name))) screens = [{ ...SCREENS[0], file: slug(SCREENS[0].name), unasked: true }];
  const twice = [...screens.map((s) => s.file), ...INTERRUPTIONS.map((i) => slug(i.name))].filter((f, i, all) => all.indexOf(f) !== i);
  if (twice.length) throw new Error(`two screens would share a file name: ${[...new Set(twice)].join(", ")}`);
  if (!(scale > 0) || !viewports.length || !themes.length || !screens.length) {
    console.error("shots: nothing matches. --viewport is desktop or phone, --theme is light or dark, --only matches a screen's name, --scale is a number above 0.");
    return 2;
  }
  const chromePath = findChrome();
  if (!chromePath) {
    console.error("shots: no Chrome or Chromium found; set CHROME=<path>. No pictures were taken.");
    return 2;
  }
  const out = path.resolve(opt("--out") ?? path.join(APP, ".shots"));
  fs.mkdirSync(out, { recursive: true });

  const started = Date.now();
  const served = opt("--url") ? { url: opt("--url").replace(/\/$/, ""), stop: () => {} } : await serve();
  const files = [];
  const notes = new Set();
  let browser;
  try {
    browser = await launch(chromePath, { width: VIEWPORTS[0].width, height: VIEWPORTS[0].height, profile: "sy-shots-" });
    const { cdp, sessionId, page, evaluate } = browser;
    await page("Log.enable");
    await page("Page.addScriptToEvaluateOnNewDocument", { source: fixedClock });
    await page("Emulation.setTimezoneOverride", { timezoneId: TIME_ZONE });
    await page("Emulation.setLocaleOverride", { locale: LOCALE });
    // What went wrong while a screen was up: an error nothing caught fails its picture; an error
    // the page only logged is listed with it.
    let thrown = [];
    let logged = [];
    cdp.on("Runtime.exceptionThrown", sessionId, (p) => thrown.push(p.exceptionDetails.exception?.description?.split("\n")[0] ?? p.exceptionDetails.text));
    cdp.on("Runtime.consoleAPICalled", sessionId, (p) => {
      if (p.type === "error") logged.push(p.args.map((a) => a.value ?? a.description ?? "").join(" ").slice(0, 300));
    });
    cdp.on("Log.entryAdded", sessionId, (p) => {
      if (p.entry.level === "error") logged.push(`${p.entry.text} ${p.entry.url ?? ""}`.trim().slice(0, 300));
    });
    const shoot = async (file) => {
      // A phone's window pans across a page wider than itself when focus moves (today's layout
      // at 390 px is one). Pan back to the corner, as a thumb would, so a picture doesn't depend
      // on what had focus before it.
      const [x, y] = await evaluate(`[Math.ceil(visualViewport.offsetLeft), Math.ceil(visualViewport.offsetTop)]`);
      if (x || y) await page("Input.synthesizeScrollGesture", { x: 195, y: 422, xDistance: x, yDistance: y, speed: 3000 });
      const { data } = await page("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(out, file), Buffer.from(data, "base64"));
    };
    // A screen's entry carries what went wrong since the entry before it; then the lists restart.
    const record = (entry) => {
      if (logged.length) entry.logged = [...new Set(logged)];
      thrown = [];
      logged = [];
      if (!entry.unasked || entry.failed) files.push(entry);
      delete entry.unasked;
    };
    for (const viewport of viewports) {
      await page("Emulation.setDeviceMetricsOverride", { width: viewport.width, height: viewport.height, deviceScaleFactor: scale, mobile: viewport.mobile });
      await page("Emulation.setTouchEmulationEnabled", { enabled: viewport.mobile, maxTouchPoints: viewport.mobile ? 5 : 1 });
      for (const theme of themes) {
        await page("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
        const where = { viewport: viewport.name, theme };
        const named = (name) => `${name}-${viewport.name}-${theme}.png`;
        const entry = (screen) => ({ file: named(screen.file), screen: screen.name, route: screen.route, ...where, unasked: screen.unasked });
        thrown = [];
        logged = [];
        await walk(browser, served.url, screens, INTERRUPTIONS, {
          interruption: async (it, screen) => {
            if (!wanted(it.name)) return;
            await shoot(named(slug(it.name)));
            files.push({ file: named(slug(it.name)), screen: it.name, route: screen.route, ...where });
          },
          screen: async (screen) => {
            const e = entry(screen);
            if (!screen.unasked) await shoot(e.file);
            if (thrown.length) e.failed = `the page threw: ${thrown[0]}`;
            record(e);
          },
          failed: async (screen, error) => record({ ...entry(screen), failed: error.message }),
          missing: async (name) => {
            notes.add(`"${name}" never showed (${viewport.name}, ${theme}); if the sample no longer has it, take it out of INTERRUPTIONS in screens.mjs`);
          },
        });
      }
    }
  } finally {
    await browser?.close();
    await served.stop();
  }

  const failed = files.filter((f) => f.failed);
  const noisy = files.filter((f) => f.logged && !f.failed);
  // A run of some of the screens (--only, --viewport, --theme) updates their lines in the folder's
  // shots.json and keeps the rest, so the list still describes every picture there.
  const partial = !!(only || opt("--viewport") || opt("--theme"));
  const listed = path.join(out, "shots.json");
  let kept = [];
  if (partial && fs.existsSync(listed)) {
    try {
      const fresh = new Set(files.map((f) => f.file));
      kept = (JSON.parse(fs.readFileSync(listed, "utf8")).files ?? []).filter((f) => !fresh.has(f.file));
    } catch {
      // An unreadable list is replaced by this run's.
    }
  }
  fs.writeFileSync(listed, `${JSON.stringify({ taken: new Date().toISOString(), clock: CLOCK, timeZone: TIME_ZONE, scale, viewports: VIEWPORTS, files: [...kept, ...files] }, null, 2)}\n`);
  const states = new Set(files.map((f) => f.screen)).size;
  console.log(`shots: ${files.length - failed.length} of ${files.length} pictures (${states} screen states × ${viewports.map((v) => `${v.name} ${v.width}×${v.height}`).join(", ")} × ${themes.join(", ")}) in ${Math.round((Date.now() - started) / 1000)} s`);
  console.log(`  ${out}`);
  for (const f of failed) console.log(`  FAILED ${f.file}: ${f.failed}`);
  for (const n of notes) console.log(`  note: ${n}`);
  if (noisy.length) console.log(`  ${noisy.length} pictures were taken while the page logged an error; shots.json has each`);
  // A full run names every picture it should; anything else in the folder is from before.
  if (!partial) {
    const known = new Set(files.map((f) => f.file));
    const old = fs.readdirSync(out).filter((f) => f.endsWith(".png") && !known.has(f));
    if (old.length) console.log(`  ${old.length} older pictures in the folder aren't from this run (a screen renamed or removed?): ${old.slice(0, 5).join(", ")}${old.length > 5 ? ", …" : ""}`);
  }
  return failed.length ? 1 : 0;
}

main().then(
  (code) => process.exit(code),
  (e) => {
    console.error(`shots: ${e.message}`);
    process.exit(2);
  },
);
