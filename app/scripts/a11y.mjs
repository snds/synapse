#!/usr/bin/env node
// Exit test S10's automated half (docs/stage-2/STAGE-2.md): axe-core on every screen, in light
// and dark, in a headless Chrome driven over its DevTools protocol. No browser is downloaded: it
// uses the Chrome or Chromium already on the machine (GitHub's runners have one).
//
// The app runs on its sample data (a plain browser has no engine), so every screen renders the
// same components it does in the app.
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
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";

const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};

/** Every screen, and the states that open over one. */
const SCREENS = [
  { name: "Home", route: "/" },
  { name: "Health: issues", route: "/health" },
  { name: "Health: an issue's sheet", route: "/health?issue=frontmatter.portable%3A07-projects%2F18-bootstrap-generator%2FSPEC.md" },
  { name: "Health: a waiting fix's sheet", route: "/health?tab=fixes&fix=001-fix-1-issue-in-1-file" },
  { name: "Health: tools", route: "/health?tab=tools" },
  { name: "Health: a tool run's sheet", route: "/health?tab=tools&run=run-2" },
  { name: "Health: create and import", route: "/health?tab=scores" },
  { name: "Harnesses", route: "/harnesses" },
  { name: "Harnesses: a harness's sheet", route: "/harnesses?harness=visual-qa.literal" },
  { name: "Harnesses: a run waiting for a person", route: "/harnesses?run=run-98163414cc31b57a" },
  { name: "History", route: "/history" },
  { name: "History: an override's sheet", route: "/history?override=ovr-20261029-1a2b3c" },
  { name: "Library", route: "/library" },
  { name: "Library: a file open", route: "/library?file=03-skills%2Fuid-color-for-ui%2FSKILL.md" },
  { name: "Graph", route: "/graph" },
  { name: "Graph: a node's sheet", route: "/graph?node=03-skills%2Flead-ui-designer%2FSKILL.md" },
  { name: "Graph: the list", route: "/graph?view=list" },
  { name: "Projects", route: "/projects" },
  { name: "Projects: a link to a status-page item", route: "/projects?item=test-c8" },
  { name: "Library: a link to a heading", route: "/library?file=03-skills%2Fuid-color-for-ui%2FSKILL.md&item=contrast" },
  { name: "Domains & skills: a skill's sheet", route: "/skills?skill=03-skills%2Fuid-color-for-ui%2FSKILL.md" },
  { name: "A skill's page", route: "/skill?path=03-skills%2Fdesign-foundations%2FSKILL.md" },
  { name: "Settings: general", route: "/settings" },
  { name: "Settings: an agent app's sheet", route: "/settings?section=apps&app=claude-code" },
  { name: "Settings: a section for later", route: "/settings?section=plugins" },
  { name: "Settings: Personas & access", route: "/settings?section=personas" },
  { name: "Settings: Identities & access, identities", route: "/settings?section=access" },
  { name: "Settings: Identities & access, rules and the tester", route: "/settings?section=access&tab=rules" },
  { name: "Settings: Identities & access, activity", route: "/settings?section=access&tab=activity" },
  { name: "Settings: Workspace setup", route: "/settings?section=setup" },
  { name: "Settings: About", route: "/settings?section=about" },
  { name: "Import: ready to scan", route: "/import?id=imp-sample-2" },
  { name: "Import: the review", route: "/import?id=imp-sample-1" },
  { name: "Import: a finding's sheet", route: "/import?id=imp-sample-1&finding=f-imp-sample-1-0003" },
  { name: "Import into this workspace", route: "/merge" },
  { name: "Create: the first step", route: "/create" },
  {
    name: "Command palette",
    route: "/",
    open: `document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", metaKey: true, ctrlKey: true, bubbles: true }))`,
  },
];
const THEMES = ["light", "dark"];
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

function findChrome() {
  if (process.env.CHROME) return process.env.CHROME;
  const mac = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
  ];
  for (const p of mac) if (fs.existsSync(p)) return p;
  for (const name of ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"]) {
    const r = spawnSync("sh", ["-c", `command -v ${name}`], { encoding: "utf8" });
    if (r.status === 0 && r.stdout.trim()) return r.stdout.trim();
  }
  return null;
}

/** Waits for a line matching `re` on a stream; resolves with the match. */
function waitFor(stream, re, ms) {
  return new Promise((resolve, reject) => {
    let buf = "";
    const timer = setTimeout(() => reject(new Error(`timed out waiting for ${re}`)), ms);
    stream.on("data", (d) => {
      buf += d.toString();
      const m = re.exec(buf);
      if (m) {
        clearTimeout(timer);
        resolve(m);
      }
    });
  });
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

/** A minimal DevTools protocol client over Node's built-in WebSocket. */
async function connect(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = reject;
  });
  let next = 1;
  const pending = new Map();
  const listeners = [];
  ws.onmessage = (e) => {
    const msg = JSON.parse(e.data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(`${msg.error.message}`));
      else resolve(msg.result);
    } else if (msg.method) {
      for (const l of listeners) l(msg);
    }
  };
  const send = (method, params = {}, sessionId) =>
    new Promise((resolve, reject) => {
      const id = next++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) }));
    });
  const once = (method, sessionId) =>
    new Promise((resolve) => {
      const l = (msg) => {
        if (msg.method === method && msg.sessionId === sessionId) {
          listeners.splice(listeners.indexOf(l), 1);
          resolve(msg.params);
        }
      };
      listeners.push(l);
    });
  return { send, once, close: () => ws.close() };
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function main() {
  const chromePath = findChrome();
  if (!chromePath) {
    console.error("S10: no Chrome or Chromium found; set CHROME=<path>. Nothing was checked.");
    return 2;
  }
  const served = opt("--url") ? { url: opt("--url"), stop: () => {} } : await serve();
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "sy-a11y-"));
  const chrome = spawn(chromePath, [
    "--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`,
    "--no-first-run", "--no-default-browser-check", "--window-size=1280,800",
    // WebGL in software, for the graph, where there's no GPU (CI).
    "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "about:blank",
  ]);
  const findings = [];
  const screens = [];
  let unmeasured = 0;
  const unmeasuredWhy = [];
  try {
    const [, wsUrl] = await waitFor(chrome.stderr, /DevTools listening on (ws:\/\/\S+)/, 30_000);
    const cdp = await connect(wsUrl);
    const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
    const { sessionId } = await cdp.send("Target.attachToTarget", { targetId, flatten: true });
    const page = (method, params) => cdp.send(method, params, sessionId);
    await page("Page.enable");
    await page("Runtime.enable");
    await page("Emulation.setDeviceMetricsOverride", { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
    const axe = fs.readFileSync(path.join(APP, "node_modules", "axe-core", "axe.min.js"), "utf8");
    const apca = await apcaBundle();
    const evaluate = async (expression) => {
      const r = await page("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
      return r.result.value;
    };
    for (const theme of THEMES) {
      await page("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
      for (const screen of SCREENS) {
        // A new document per screen, so each starts clean. (A query string before the hash would
        // reach the router as part of the route's own parameters.)
        let loaded = cdp.once("Page.loadEventFired", sessionId);
        await page("Page.navigate", { url: "about:blank" });
        await loaded;
        loaded = cdp.once("Page.loadEventFired", sessionId);
        await page("Page.navigate", { url: `${served.url}/#${screen.route}` });
        await loaded;
        // Let lazy screens load and sample data render.
        for (let i = 0; i < 40; i++) {
          const busy = await evaluate(`!document.querySelector("main") || !!document.querySelector("[data-slot=spinner], .animate-spin")`);
          if (!busy) break;
          await sleep(100);
        }
        // Icons are a font: until it has loaded, a glyph reads as its name ("contrast"), and axe
        // judges that text. Check what a person sees, with the fonts in.
        await evaluate(`document.fonts.ready.then(() => document.fonts.status)`);
        if (screen.open) {
          await evaluate(screen.open);
          await sleep(400);
        }
        await sleep(300);
        // Contrast is measured at rest: a sheet still fading in reads as low contrast. Wait for every
        // finite animation and transition (spinners and the graph loop run forever), and again for
        // any that start meanwhile (a sheet can open once its data arrives, after the first wait):
        // at rest means none running across two quiet checks 100 ms apart, at most 3 s in all.
        await evaluate(`(async () => {
          const running = () => document.getAnimations().filter((a) =>
            a.effect && a.effect.getTiming().iterations !== Infinity && a.playState === "running");
          const end = Date.now() + 3000;
          let quiet = 0;
          while (quiet < 2 && Date.now() < end) {
            const now = running();
            if (now.length === 0) quiet++;
            else {
              quiet = 0;
              await Promise.race([Promise.all(now.map((a) => a.finished.catch(() => null))),
                new Promise((r) => setTimeout(r, Math.max(0, end - Date.now())))]);
            }
            await new Promise((r) => setTimeout(r, 100));
          }
          return true;
        })()`);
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
        unmeasuredWhy.push(...run.unmeasuredWhy.map(([t, m]) => ({ screen: screen.name, theme, target: t, why: m })));
        screens.push({ screen: screen.name, theme, violations: result.length });
        for (const v of result) {
          const gate = !ADVISORY.has(v.rule) && v.tags.some((t) => GATE_TAGS.includes(t));
          findings.push({
            id: `${v.rule}@${screen.name}/${theme}`,
            severity: v.impact,
            rule: v.rule,
            selector: v.nodes[0]?.target ?? "",
            message: v.help,
            wcag: v.tags.filter((t) => /^wcag\d/.test(t)),
            gate,
            screen: screen.name,
            theme,
            nodes: v.nodes.length,
            examples: v.nodes,
            url: v.url,
          });
        }
      }
    }
    cdp.close();
  } finally {
    // Chrome writes to its profile while it shuts down: wait for it, then clean up, best effort.
    const exited = chrome.exitCode !== null ? Promise.resolve() : new Promise((r) => chrome.once("exit", r));
    chrome.kill();
    await Promise.race([exited, sleep(5000)]);
    served.stop();
    try {
      fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    } catch {
      // A leftover temporary folder isn't a failed check.
    }
  }

  const serious = findings.filter((f) => f.gate && (f.severity === "serious" || f.severity === "critical"));
  const byRule = new Map();
  for (const f of findings) {
    const why = f.rule === "color-contrast" ? ", WCAG fallback" : f.rule === "color-contrast-apca-silver" ? ", APCA Silver+ target" : f.gate ? "" : ", best practice";
    const key = `${f.rule} (${f.severity}${why})`;
    byRule.set(key, [...(byRule.get(key) ?? []), f]);
  }
  const count = (rule) => findings.filter((f) => f.rule === rule).reduce((a, f) => a + f.nodes, 0);
  console.log(`S10 axe-core: ${SCREENS.length} screens × ${THEMES.length} themes; ${findings.length} findings, ${serious.length} serious or critical (WCAG 2.2 A/AA, contrast by APCA Bronze)`);
  console.log(`  contrast: APCA Bronze ${count("color-contrast-apca-bronze")} elements below; Silver+ ${count("color-contrast-apca-silver")}; WCAG fallback ${count("color-contrast")}; ${unmeasured} couldn't be measured`);
  for (const [rule, list] of [...byRule].sort()) {
    const where = [...new Set(list.map((f) => `${f.screen}/${f.theme}`))];
    console.log(`  ${rule}: ${list.reduce((a, f) => a + f.nodes, 0)} elements on ${where.length} screen states, e.g. ${list[0].selector} (${where.slice(0, 3).join("; ")})`);
  }
  const out = opt("--out");
  if (out) fs.writeFileSync(out, JSON.stringify({ screens, findings, unmeasured, unmeasuredWhy }, null, 2));
  return serious.length ? 1 : 0;
}

main().then(
  (code) => process.exit(code),
  (e) => {
    console.error(`S10: ${e.message}`);
    process.exit(2);
  },
);
