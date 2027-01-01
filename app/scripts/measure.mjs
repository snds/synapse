#!/usr/bin/env node
// What the design harness compares the design with (workspace 02-shared-references/design-harness,
// "Validity, step 2"): the routes the code answers, every place a person can click to from Home,
// and each flow walked end to end. Written as plain JSON under .design-harness/measured/, stamped
// with the commit it measured. Same headless Chrome as a11y.mjs and shots.mjs (headless.mjs).
//
// Usage: node scripts/measure.mjs [--url <served app>] [--only routes|crawl|flows] [--size desktop|phone]
//   Without --url it builds the app and serves dist/ with `vite preview`.
//   CHROME=<path> picks the browser.
//
// The crawl presses links, buttons, tabs and menu items, not only links: places in this app open
// from buttons (the command palette, Settings). A press that changes only the address's
// parameters opens a layer over the same place, so it isn't a new place. Presses whose label reads
// as destructive (delete, remove, archive, reset) are skipped: the sample would change under the
// rest of the crawl.
//
// What a press opens in place (a tab, a dialog, a menu, a row's details) is read too, and kept
// beside the place in `opened`, apart from what the place shows by itself: a check can then tell
// "not there" from "one press away". The crawl runs at two sizes, each in a browser of its own:
// crawl.json is the desktop, crawl.phone.json (the same shape, with "size": "phone") is a phone.

import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build, preview } from "vite";
import { arrive, findChrome, go, launch, resize, sleep } from "./headless.mjs";
import { INTERRUPTIONS } from "./screens.mjs";
import { FLOWS } from "./measure-flows.mjs";

const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const REPO = path.resolve(APP, "..");
const OUT = path.join(REPO, ".design-harness", "measured");
/** The sizes the crawl shows the app at. The phone's is the one shots.mjs pictures. */
const SIZES = [
  { file: "crawl.json", width: 1280, height: 800 },
  { file: "crawl.phone.json", width: 390, height: 844, size: "phone" },
];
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
    return { i, role, name, visible, disabled: el.disabled || el.getAttribute("aria-disabled") === "true", menu: el.getAttribute("aria-haspopup") === "menu", in: el.closest("main") ? "place" : "frame", layer: !!el.closest("[role=dialog]") };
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
/** The blank address the crawl passes through, so each press starts from a fresh place. */
const RESET = "/__measure_reset__";
const BACK = /^(back|close|cancel|done|home|overview)\b/i;

async function press(browser, i) {
  return browser.evaluate(`(() => { const el = document.querySelector('[data-measure="${i}"]'); if (!el) return false; el.click(); return true; })()`);
}

/**
 * What the page shows once it has stopped changing for 400 ms, 2.4 s at most. React can hold back a
 * newly loaded part for 300 ms, so a shorter quiet can read a layer half drawn.
 */
async function readStill(browser) {
  let last = await browser.evaluate(READ);
  for (let i = 0, quiet = 0; i < 12 && quiet < 2; i++) {
    await sleep(200);
    const next = await browser.evaluate(READ);
    quiet = next.text === last.text && next.names.join() === last.names.join() ? quiet + 1 : 0;
    last = next;
  }
  return last;
}

/**
 * What `now` shows that no reading in `before` did: the names and the lines of text a press added. Null when
 * it added nothing.
 */
export function added(before, now) {
  const names = new Set(before.flatMap((b) => b.names));
  const lines = new Set(before.flatMap((b) => b.text.split("\n").map((l) => l.trim())));
  const more = {
    names: now.names.filter((n) => !names.has(n)),
    text: [...new Set(now.text.split("\n").map((l) => l.trim()))].filter((l) => l && !lines.has(l)).join("\n"),
  };
  return more.names.length || more.text ? more : null;
}

/**
 * Puts the window back on `route` with nothing open over it. Lighter than headless.mjs's `go`,
 * which waits for every animation (made for pictures): here the router being idle is enough.
 * `full` waits the whole way, before a place is read.
 */
async function reset(browser, route, full = false) {
  await browser.evaluate(`document.activeElement?.blur?.(); document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))`);
  await browser.evaluate(`void (location.hash = "#${RESET}")`);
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
 * fewest presses that reach it (a menu or a dialog and the press inside it count as one). Places
 * the presses never reach are opened by address afterwards, so what they show and what they open
 * can still be compared with their brief; their depth stays null.
 */
async function crawl(browser, url, all, size) {
  await arrive(browser, url, { route: "/" }, INTERRUPTIONS);
  const pages = new Map();
  const queue = [["/", 0]];
  const edges = new Map();
  // Presses that opened something in place, kept for a second look (`inside`).
  const layers = [];
  const tried = new Set();

  const controlsOn = () => browser.evaluate(CONTROLS);
  /** Presses a control by its role and name; false when it isn't there. */
  const pressNamed = async (c) => {
    const now = (await controlsOn()).find((x) => x.role === c.role && x.name === c.name);
    if (!now || !(await press(browser, now.i))) return false;
    await sleep(200);
    return true;
  };

  function record(page, to, label, deep = false) {
    if (to === RESET) {
      // Back through the window's history lands on the crawl's own blank address: a way back.
      if (BACK.test(label)) page.way_back = true;
      return;
    }
    page.leads_to.push({ control: label, to, ...(deep ? { deep } : {}) });
    // A place only an address opens doesn't make the places it leads to reachable.
    if (page.depth === null) return;
    if (!edges.has(to)) edges.set(to, page.route);
    if (!pages.has(to)) queue.push([to, page.depth + 1]);
  }

  async function visit(route, depth) {
    await reset(browser, route, true);
    const seen = await browser.evaluate(READ);
    const page = { route, url: `#${route}`, depth, way_back: route === "/", names: seen.names, text: seen.text, leads_to: [], opened: [] };
    pages.set(route, page);
    console.log(`  ${size} ${route} (${depth === null ? "no press reaches it; opened by address" : `depth ${depth}`})`);
    const controls = (await controlsOn()).filter((c) => !DESTRUCTIVE.test(c.name))
      // Links first (they are what lead to other places), then the rest, up to 150 presses a place.
      .sort((a, b) => (a.role === "link" ? 0 : 1) - (b.role === "link" ? 0 : 1)).slice(0, 150);
    const base = controls.map((c) => `${c.role} ${c.name}`);
    for (const c of controls) {
      await reset(browser, route);
      // An earlier press can outlast the reset (the sidebar stays open, a count changes), so what
      // this one adds is measured against the page as it stands now, as well as as it arrived.
      const before = await browser.evaluate(READ);
      if (!(await pressNamed(c))) continue;
      const to = await browser.evaluate(HERE);
      if (to !== route) {
        record(page, to, c.name);
        continue;
      }
      if (BACK.test(c.name)) page.way_back = true;
      // Opened in place: keep what the press added. `in` says whether the control is the place's own
      // or the app's frame around it (the sidebar, the phone's bar).
      const more = added([seen, before], await readStill(browser));
      if (!more) continue;
      page.opened.push({ by: `${c.role} ${c.name}`, in: c.in, ...more });
      // A menu: press each of its items in turn, opening it again before each.
      if (await browser.evaluate(`!!document.querySelector("[role=menu]")`)) {
        const items = (await controlsOn()).filter((x) => x.role === "menuitem" && !DESTRUCTIVE.test(x.name));
        for (const it of items) {
          await reset(browser, route);
          if (!(await pressNamed(c))) break;
          if (!(await pressNamed(it))) continue;
          const dest = await browser.evaluate(HERE);
          if (dest !== route) record(page, dest, `${c.name} › ${it.name}`);
        }
      } else layers.push({ page, c, base });
    }
  }

  /**
   * What something opened in place leads to, for the places no press has reached yet. On a desktop
   * that's what a dialog holds, and new links. On a phone an opened item takes the whole screen, so
   * it's every new control, and the items of a menu there (drawn as a sheet). Each control name is tried once a crawl.
   * Run after every reached place has been read, since a press here can change the sample.
   */
  async function inside({ page, c, base }) {
    const open = async () => {
      await reset(browser, page.route);
      return (await pressNamed(c)) && (await browser.evaluate(HERE)) === page.route;
    };
    const fresh = (x) => {
      const key = `${x.role} ${x.name}`;
      if (base.includes(key) || tried.has(key) || DESTRUCTIVE.test(x.name) || BACK.test(x.name)) return false;
      return tried.add(key);
    };
    if (!(await open())) return;
    const inner = (await controlsOn()).filter((x) => (size === "phone" || x.layer || x.role === "link") && fresh(x));
    for (const it of inner) {
      if (!(await open())) return;
      if (!(await pressNamed(it))) continue;
      const dest = await browser.evaluate(HERE);
      if (dest !== page.route) {
        record(page, dest, `${c.name} › ${it.name}`, true);
        continue;
      }
      if (size !== "phone") continue;
      for (const m of (await controlsOn()).filter((x) => (x.role === "menuitem" || x.layer) && fresh(x))) {
        if (!(await open()) || !(await pressNamed(it)) || !(await pressNamed(m))) continue;
        const to = await browser.evaluate(HERE);
        if (to !== page.route) record(page, to, `${c.name} › ${it.name} › ${m.name}`, true);
      }
    }
  }

  for (;;) {
    while (queue.length) {
      const [route, depth] = queue.shift();
      if (!pages.has(route)) await visit(route, depth);
    }
    if (!layers.length || all.every((r) => pages.has(r))) break;
    await inside(layers.shift());
  }
  for (const route of all) if (!pages.has(route)) await visit(route, null);
  // A way back: a press on the place itself that leads to where it was reached from, or to Home. One
  // that first needs something opened (an Exit on the next step) isn't on the place (`deep`).
  for (const page of pages.values()) {
    const parent = edges.get(page.route);
    if (page.leads_to.some((l) => !l.deep && (l.to === "/" || (parent && l.to === parent)))) page.way_back = true;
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

/** Crawls the served app at one size, in a browser of its own, and writes the pages to `file`. */
async function crawlAt(chrome, url, all, base, { file, width, height, size }) {
  const browser = await launch(chrome, { width, height, profile: "sy-measure-" });
  try {
    if (size === "phone") {
      await resize(browser, { width, height, deviceScaleFactor: 1, mobile: true });
      await browser.page("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
    }
    const pages = await crawl(browser, url, all, size ?? "desktop");
    fs.writeFileSync(path.join(OUT, file), JSON.stringify({ ...base, ...(size ? { size } : {}), start: "/", pages }, null, 2));
  } finally {
    await browser.close();
  }
}

async function serve() {
  // Always a fresh build: an old dist/ would be measured as if it were this commit.
  await build({ root: APP, logLevel: "error" });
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
  try {
    if (!only || only === "crawl") {
      console.log("crawl:");
      // Both at once, and both to their end: one that fails doesn't leave the other's browser open.
      const at = opt("--size");
      const done = await Promise.allSettled(SIZES.filter((s) => !at || (s.size ?? "desktop") === at).map((s) => crawlAt(chrome, served.url, all, base, s)));
      const failed = done.find((d) => d.status === "rejected");
      if (failed) throw failed.reason;
    }
    if (!only || only === "flows") {
      console.log("flows:");
      const browser = await launch(chrome, { width: 1280, height: 800, profile: "sy-measure-" });
      try {
        await flows(browser, served.url, base);
      } finally {
        await browser.close();
      }
    }
  } finally {
    await served.stop();
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(e);
    process.exit(1);
  });
}
