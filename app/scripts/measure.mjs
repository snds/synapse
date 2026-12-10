#!/usr/bin/env node
// What the design harness compares the design with (workspace 02-shared-references/design-harness,
// "Validity, step 2"): the routes the code answers, every place a person can click to from Home,
// and each flow walked end to end. Written as plain JSON under .design-harness/measured/, stamped
// with the commit it measured. Same headless Chrome as a11y.mjs and shots.mjs (headless.mjs).
//
// Usage: node scripts/measure.mjs [--url <served app>] [--only routes|crawl|flows]
//   Without --url it builds the app if needed and serves dist/ with `vite preview`.
//   CHROME=<path> picks the browser.
//
// The crawl presses links, buttons, tabs and menu items, not only links: places in this app open
// from buttons (the command palette, Settings). A press that changes only the address's
// parameters opens a layer over the same place, so it isn't a new place. Presses whose label reads
// as destructive (delete, remove, archive, reset) are skipped: the sample would change under the
// rest of the crawl.

import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build, preview } from "vite";
import { arrive, findChrome, go, launch, sleep } from "./headless.mjs";
import { INTERRUPTIONS } from "./screens.mjs";
import { FLOWS } from "./measure-flows.mjs";

const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const REPO = path.resolve(APP, "..");
const OUT = path.join(REPO, ".design-harness", "measured");
const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};

/** The commit measured, and whether the app's code differs from it. */
function stamp() {
  const commit = execSync("git rev-parse HEAD", { cwd: REPO, encoding: "utf8" }).trim();
  const dirty = execSync("git status --porcelain -- app/src app/index.html", { cwd: REPO, encoding: "utf8" }).trim() !== "";
  return { commit, dirty, measured_at: new Date().toISOString() };
}

/**
 * Every address the router answers with a screen of its own, read from router.tsx and each
 * place's route.ts. Addresses that only send you elsewhere (an old name) and the catch-all
 * "nowhere" page aren't places.
 */
export function routes() {
  const src = fs.readFileSync(path.join(APP, "src", "router.tsx"), "utf8");
  const alias = Object.fromEntries([...src.matchAll(/import \* as (\w+) from "@\/places\/([\w-]+)"/g)].map((m) => [m[1], m[2]]));
  const consts = (place) => {
    const dir = path.join(APP, "src", "places", place);
    const text = fs.readdirSync(dir).filter((f) => /^route.*\.ts$/.test(f) && !f.includes(".test.")).map((f) => fs.readFileSync(path.join(dir, f), "utf8")).join("\n");
    return Object.fromEntries([...text.matchAll(/export const (\w*PATH) = "([^"]+)"/g)].map((m) => [m[1], m[2]]));
  };
  const out = new Set();
  // One createRoute(...) call per route; a call with a component is a screen.
  for (const call of src.split("createRoute(").slice(1)) {
    const body = call.split(/\n\s*createRoute\(|\n\];/)[0];
    const m = /path: (\w+)\.(\w+)/.exec(body);
    if (!m || !/component:/.test(body)) continue;
    const p = consts(alias[m[1]])[m[2]];
    if (p && !p.includes("$")) out.add(p);
  }
  return [...out].sort();
}

/** The path part of the page's hash address. */
const HERE = `location.hash.replace(/^#/, "").split("?")[0] || "/"`;

/** Script: the controls a person can press on the page, each with a role and a name. */
const CONTROLS = `(() => {
  const sel = "a[href], button, [role=button], [role=link], [role=tab], [role=menuitem], [role=option], summary";
  const seen = new Set();
  return [...document.querySelectorAll(sel)].map((el, i) => {
    el.setAttribute("data-measure", String(i));
    const r = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    const visible = r.width > 0 && r.height > 0 && style.visibility !== "hidden" && !el.closest("[inert], [aria-hidden=true]");
    const name = (el.getAttribute("aria-label") || el.innerText || el.textContent || el.getAttribute("title") || "").trim().replace(/\\s+/g, " ").slice(0, 80);
    const role = el.getAttribute("role") || (el.tagName === "A" ? "link" : el.tagName === "SUMMARY" ? "button" : "button");
    return { i, role, name, visible, disabled: el.disabled || el.getAttribute("aria-disabled") === "true", menu: el.getAttribute("aria-haspopup") === "menu" };
  }).filter((c) => c.visible && !c.disabled && c.name).filter((c) => {
    // One press per visible control name: a hidden copy (the phone's chrome) never stands in for it.
    const key = c.role + " " + c.name;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
})()`;

/** Script: what a person can see and a screen reader can name on the page. */
const READ = `(() => {
  const names = [];
  const name = (el) => (el.getAttribute("aria-label") || el.innerText || el.textContent || el.getAttribute("placeholder") || el.getAttribute("title") || "").trim().replace(/\\s+/g, " ").slice(0, 100);
  for (const el of document.querySelectorAll("h1, h2, h3, h4, [role=heading]")) names.push("heading " + name(el));
  for (const el of document.querySelectorAll("button, [role=button]")) names.push("button " + name(el));
  for (const el of document.querySelectorAll("a[href], [role=link]")) names.push("link " + name(el));
  for (const el of document.querySelectorAll("[role=tab]")) names.push("tab " + name(el));
  for (const el of document.querySelectorAll("input, textarea, [role=searchbox], [role=combobox]")) {
    const label = el.labels?.[0]?.innerText || el.getAttribute("aria-label") || el.getAttribute("placeholder") || "";
    names.push((el.getAttribute("role") || "textbox") + " " + label.trim());
  }
  for (const el of document.querySelectorAll("[role=region][aria-label], nav[aria-label], [role=dialog]")) names.push((el.getAttribute("role") || "navigation") + " " + (el.getAttribute("aria-label") || name(el).slice(0, 40)));
  return { names: [...new Set(names.filter((n) => n.split(" ").length > 1 && n.trim().split(" ").slice(1).join(" ")))], text: document.body.innerText.slice(0, 20000) };
})()`;

const DESTRUCTIVE = /\b(delete|remove|archive|retire|reset|discard|sign out|log out|quit|uninstall|forget|revoke|deny all)\b/i;
const BACK = /^(back|close|cancel|done|home|overview)\b/i;

async function press(browser, i) {
  return browser.evaluate(`(() => { const el = document.querySelector('[data-measure="${i}"]'); if (!el) return false; el.click(); return true; })()`);
}

/**
 * Puts the window back on `route` with nothing open over it. Lighter than headless.mjs's `go`,
 * which waits for every animation (made for pictures): here the router being idle is enough.
 * `full` waits the whole way, before a place is read.
 */
async function reset(browser, route, full = false) {
  await browser.evaluate(`document.activeElement?.blur?.(); document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))`);
  await browser.evaluate(`void (location.hash = "#/__measure_reset__")`);
  await sleep(30);
  if (full) return go(browser, { route });
  await browser.evaluate(`void (location.hash = ${JSON.stringify("#" + route)})`);
  for (let i = 0; i < 40; i++) {
    await sleep(25);
    if (await browser.evaluate(`(() => { const r = window.__TSR_ROUTER__; return !r || (r.state.status === "idle" && !r.state.isLoading); })() && !!document.querySelector("main")`)) break;
  }
}

/**
 * From Home, press every control on every place reached, breadth first: a place's depth is the
 * fewest presses that reach it. Places the presses never reach are opened by address afterwards,
 * so their text can still be compared with their brief; their depth stays null.
 */
async function crawl(browser, url, all) {
  await arrive(browser, url, { route: "/" }, INTERRUPTIONS);
  const pages = new Map();
  const queue = [["/", 0]];
  const edges = new Map();
  while (queue.length) {
    const [route, depth] = queue.shift();
    if (pages.has(route)) continue;
    await reset(browser, route, true);
    const seen = await browser.evaluate(READ);
    const page = { route, url: `#${route}`, depth, way_back: route === "/", names: seen.names, text: seen.text, leads_to: [] };
    pages.set(route, page);
    console.log(`  ${route} (depth ${depth})`);
    const controls = (await browser.evaluate(CONTROLS)).filter((c) => !DESTRUCTIVE.test(c.name))
      // Links first (they are what lead to other places), then the rest, up to 150 presses a place.
      .sort((a, b) => (a.role === "link" ? 0 : 1) - (b.role === "link" ? 0 : 1)).slice(0, 150);
    for (const c of controls) {
      await reset(browser, route);
      const now = (await browser.evaluate(CONTROLS)).find((x) => x.role === c.role && x.name === c.name);
      if (!now || !(await press(browser, now.i))) continue;
      await sleep(200);
      let to = await browser.evaluate(HERE);
      // A menu: press each of its items in turn, opening it again before each.
      if (to === route && (await browser.evaluate(`!!document.querySelector("[role=menu]")`))) {
        const items = (await browser.evaluate(CONTROLS)).filter((x) => x.role === "menuitem" && !DESTRUCTIVE.test(x.name));
        for (const it of items) {
          await reset(browser, route);
          const again = (await browser.evaluate(CONTROLS)).find((x) => x.role === c.role && x.name === c.name);
          if (!again || !(await press(browser, again.i))) break;
          await sleep(200);
          const item = (await browser.evaluate(CONTROLS)).find((x) => x.role === "menuitem" && x.name === it.name);
          if (!item || !(await press(browser, item.i))) continue;
          await sleep(200);
          const dest = await browser.evaluate(HERE);
          if (dest !== route) record(dest, `${c.name} › ${it.name}`);
        }
        continue;
      }
      if (to !== route) record(to, c.name);
      else if (BACK.test(c.name)) page.way_back = true;
    }
    function record(to, label) {
      if (to === "/__measure_reset__") return;
      page.leads_to.push({ control: label, to });
      if (!edges.has(to)) edges.set(to, route);
      if (!pages.has(to)) queue.push([to, depth + 1]);
    }
  }
  // A way back: a press that leads to the place it was reached from, or to Home.
  for (const page of pages.values()) {
    const parent = edges.get(page.route);
    if (page.leads_to.some((l) => l.to === parent || l.to === "/")) page.way_back = true;
  }
  for (const route of all) {
    if (pages.has(route)) continue;
    await reset(browser, route, true);
    const seen = await browser.evaluate(READ);
    pages.set(route, { route, url: `#${route}`, depth: null, way_back: false, names: seen.names, text: seen.text, leads_to: [] });
    console.log(`  ${route} (no press reaches it; opened by address)`);
  }
  return [...pages.values()];
}

/** Each flow in measure-flows.mjs walked end to end, and each failure it lists. */
async function flows(browser, url, base) {
  fs.rmSync(path.join(OUT, "flows"), { recursive: true, force: true });
  fs.mkdirSync(path.join(OUT, "flows"), { recursive: true });
  for (const flow of FLOWS) {
    for (const run of [{ kind: "walk" }, ...(flow.failures ?? []).map((f) => ({ kind: "failure", ...f }))]) {
      const rec = { ...base, flow: flow.id, kind: run.kind, ...(run.step ? { step: run.step } : {}), steps: 0, reached: [], jumps: [] };
      const t = { browser, rec, sleep, here: () => browser.evaluate(HERE) };
      try {
        await arrive(browser, url, { route: flow.start ?? "/" }, INTERRUPTIONS);
        await (run.kind === "walk" ? flow.walk(t) : run.walk(t));
        rec.status = "passed";
      } catch (e) {
        rec.status = "failed";
        rec.error = String(e.message ?? e).slice(0, 300);
      }
      const name = run.kind === "walk" ? `${flow.id}.json` : `${flow.id}.failure.${run.step}.json`;
      fs.writeFileSync(path.join(OUT, "flows", name), JSON.stringify(rec, null, 2));
      console.log(`  ${name}: ${rec.status}${rec.error ? ` (${rec.error})` : ""}`);
    }
  }
}

async function serve() {
  if (!fs.existsSync(path.join(APP, "dist", "index.html"))) await build({ root: APP, logLevel: "error" });
  const port = 4300 + Math.floor(Math.random() * 500);
  const server = await preview({ root: APP, logLevel: "error", preview: { port, strictPort: false } });
  const url = server.resolvedUrls?.local[0]?.replace(/\/$/, "");
  if (!url) throw new Error("vite preview didn't start");
  return { url, stop: () => new Promise((r) => server.httpServer.close(() => r())) };
}

async function main() {
  const only = opt("--only");
  const base = stamp();
  fs.mkdirSync(OUT, { recursive: true });
  const all = routes();
  if (!only || only === "routes") {
    fs.writeFileSync(path.join(OUT, "routes.json"), JSON.stringify({ ...base, routes: all }, null, 2));
    console.log(`routes: ${all.length}`);
    if (only) return;
  }
  const chrome = findChrome();
  if (!chrome) throw new Error("no Chrome or Chromium found: set CHROME=<path>");
  const served = opt("--url") ? { url: opt("--url"), stop: async () => {} } : await serve();
  const browser = await launch(chrome, { width: 1280, height: 800, profile: "sy-measure-" });
  try {
    if (!only || only === "crawl") {
      console.log("crawl:");
      const pages = await crawl(browser, served.url, all);
      fs.writeFileSync(path.join(OUT, "crawl.json"), JSON.stringify({ ...base, start: "/", pages }, null, 2));
    }
    if (!only || only === "flows") {
      console.log("flows:");
      await flows(browser, served.url, base);
    }
  } finally {
    await browser.close();
    await served.stop();
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}
