// The headless browser that a11y.mjs and shots.mjs drive: the Chrome or Chromium already on the
// machine, over its DevTools protocol. No browser is downloaded and no test framework is needed.
// CHROME=<path> picks the browser.

import { AsyncLocalStorage } from "node:async_hooks";
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Which screen's turn a piece of work belongs to (walk); see `page` in `launch`. */
const turn = new AsyncLocalStorage();

/** How long one screen may take before it's given up on, in ms (SCREEN_MS overrides). */
export const SCREEN_MS = Number(process.env.SCREEN_MS) || 45_000;
/**
 * The extra a fresh window gets: it waits for the sample's interruptions (the last comes 10 s
 * in) and for their toasts to leave before the screen itself starts.
 */
export const ARRIVE_MS = Number(process.env.ARRIVE_MS) || 45_000;

/** Rejects with `what` once `ms` have passed, unless `work` settles first. */
function limit(work, ms, what) {
  let timer;
  const out = new Promise((_, reject) => {
    timer = setTimeout(() => reject(Object.assign(new Error(what), { timedOut: true })), ms);
  });
  return Promise.race([work, out]).finally(() => clearTimeout(timer));
}

// Script for the page, as text: what a screen's `open` and an interruption's steps are written with.

/** Script that presses the first `selector` element (the one reading `label`, when given); false when there's none. */
export const press = (selector, label) =>
  `(() => { const b = [...document.querySelectorAll(${JSON.stringify(selector)})].find((x) => ${label === undefined} || x.textContent.trim() === ${JSON.stringify(label ?? "")}); if (!b) return false; b.click(); return true; })()`;
/**
 * Script that presses `selector` inside the sheet titled `title` (its close button, say); false when
 * there's none. A screen can have a sheet of its own open under the one being answered.
 */
export const pressInSheet = (title, selector) =>
  `(() => { const sheet = [...document.querySelectorAll("[data-slot=sheet-content]")].find((d) => [...d.querySelectorAll("[data-slot=sheet-title]")].some((t) => t.textContent.trim() === ${JSON.stringify(title)})); const b = sheet?.querySelector(${JSON.stringify(selector)}); if (!b) return false; b.click(); return true; })()`;
/** Script that's true while a `selector` element reading `label` is there. */
export const has = (selector, label) =>
  `[...document.querySelectorAll(${JSON.stringify(selector)})].some((x) => x.textContent.trim() === ${JSON.stringify(label)})`;

/**
 * Script that sets the sample case (src/mock/cases.ts) and starts every read again, with no
 * reload; with no name, back to the ordinary sample. It throws where the page has no sample
 * (the app itself, where the service answers).
 */
export const sample = (name) =>
  `(() => { if (!window.syDev) throw new Error("this page has no sample cases (window.syDev): it isn't the browser build"); return window.syDev.sample(${JSON.stringify(name ?? null)}); })()`;

export function findChrome() {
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
export function waitFor(stream, re, ms) {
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

/** A minimal DevTools protocol client over Node's built-in WebSocket. */
export async function connect(wsUrl) {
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
      for (const l of [...listeners]) l(msg);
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
  /** Every event of one kind, until the returned function is called. */
  const on = (method, sessionId, fn) => {
    const l = (msg) => {
      if (msg.method === method && msg.sessionId === sessionId) fn(msg.params);
    };
    listeners.push(l);
    return () => listeners.splice(listeners.indexOf(l), 1);
  };
  return { send, once, on, close: () => ws.close() };
}

/**
 * Starts the browser with one blank page, `width` by `height`. `page(method, params)` sends that
 * page a DevTools command, `evaluate(expression)` runs script in it and returns the value, and
 * `close()` stops the browser and removes its temporary profile.
 */
export async function launch(chromePath, { width, height, profile: prefix }) {
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  const chrome = spawn(chromePath, [
    "--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`,
    "--no-first-run", "--no-default-browser-check", `--window-size=${width},${height}`,
    // WebGL in software, for the graph, where there's no GPU (CI).
    "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "about:blank",
  ]);
  let cdp;
  const browser = { turn: 0 };
  const close = async () => {
    cdp?.close();
    // Chrome writes to its profile while it shuts down: wait for it, then clean up, best effort.
    const exited = chrome.exitCode !== null ? Promise.resolve() : new Promise((r) => chrome.once("exit", r));
    chrome.kill();
    await Promise.race([exited, sleep(5000)]);
    try {
      fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    } catch {
      // A leftover temporary folder isn't a failed check.
    }
  };
  browser.close = close;
  try {
    const [, wsUrl] = await waitFor(chrome.stderr, /DevTools listening on (ws:\/\/\S+)/, 30_000);
    cdp = await connect(wsUrl);
    const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
    const { sessionId } = await cdp.send("Target.attachToTarget", { targetId, flatten: true });
    // A screen given up on (walk's time limit) may still have script waiting on the page. Each
    // screen's work runs under its own turn number (`turn`); a call from an earlier turn is refused,
    // so what was left behind can't act on the screens after it.
    const page = (method, params) => {
      const mine = turn.getStore();
      if (mine !== undefined && mine !== browser.turn) return Promise.reject(new Error("abandoned: this screen ran out of time"));
      if (process.env.SY_TRACE) console.log(`    cdp ${method} ${String(params?.expression ?? params?.url ?? "").replace(/\s+/g, " ").slice(0, 110)}`);
      return cdp.send(method, params, sessionId);
    };
    await page("Page.enable");
    await page("Runtime.enable");
    const evaluate = async (expression) => {
      const r = await page("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
      return r.result.value;
    };
    browser.cdp = cdp;
    browser.sessionId = sessionId;
    browser.page = page;
    browser.evaluate = evaluate;
    await resize(browser, { width, height, deviceScaleFactor: 1, mobile: false });
    return browser;
  } catch (e) {
    await close();
    throw e;
  }
}

/**
 * Sets the window's size, its pixel density and whether it reports a phone. The browser remembers
 * it (`browser.metrics`), so an entry with a size of its own (`viewport`) can be shown at that size
 * and the window put back after.
 */
export async function resize(browser, metrics) {
  browser.metrics = metrics;
  await browser.page("Emulation.setDeviceMetricsOverride", metrics);
}

/**
 * Opens one screen of the served app in a new document and waits until it's at rest (`settle`).
 */
export async function show(browser, baseUrl, screen) {
  const { cdp, sessionId, page } = browser;
  // A new document per screen, so each starts clean. (A query string before the hash would
  // reach the router as part of the route's own parameters.)
  let loaded = cdp.once("Page.loadEventFired", sessionId);
  await page("Page.navigate", { url: "about:blank" });
  await loaded;
  loaded = cdp.once("Page.loadEventFired", sessionId);
  await page("Page.navigate", { url: `${baseUrl}/#${screen.route}` });
  await loaded;
  await settle(browser, screen);
}

/**
 * Moves the open app to another screen the way a link inside it does: the same document, a new
 * address. What the page holds in memory stays (an answer already given, data already read).
 * Then waits until it's at rest.
 */
export async function go(browser, screen) {
  const { evaluate } = browser;
  // A screen's sample case is set before its address, so it loads under the case from the start.
  if (screen.sample) await evaluate(sample(screen.sample));
  await evaluate(`void (location.hash = ${JSON.stringify(`#${screen.route}`)})`);
  // The router (TanStack's, which names itself on the window) says when the new place has loaded;
  // a lazy place (the Library, the graph) loads its code first.
  for (let i = 0; i < 80; i++) {
    await sleep(50);
    const there = await evaluate(`(() => { const r = window.__TSR_ROUTER__; return !r || (r.state.status === "idle" && !r.state.isLoading); })()`);
    if (there) break;
  }
  await settle(browser, screen);
}

/**
 * Waits until the screen on show is at rest: its sample data rendered, fonts in, whatever
 * `screen.open` opens open, and no finite animation still running.
 */
export async function settle({ evaluate }, screen) {
  // Let lazy screens load and sample data render.
  for (let i = 0; i < 40; i++) {
    const busy = await evaluate(`!document.querySelector("main") || !!document.querySelector("[data-slot=spinner], .animate-spin")`);
    if (!busy) break;
    await sleep(100);
  }
  // Text is measured and judged in its own font: check what a person sees, with the fonts in.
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
}

/** True while a dialog keeps the app's own page out of reach, as a modal one does. */
export const COVERED = `(() => { const m = document.querySelector("main"); return !m || !!m.closest("[inert], [aria-hidden='true']"); })()`;

/**
 * Opens the app at `screen` in a new document, then deals with what the sample workspace puts
 * in front of it (screens.mjs, INTERRUPTIONS), each once and in order, as a person would.
 * `each(interruption)` runs while each is on show, before its answer. Returns the names of any
 * that never showed. Throws if the app is still covered afterwards: the screens can't be reached.
 */
export async function arrive(browser, baseUrl, screen, interruptions, each = async () => {}) {
  const { evaluate } = browser;
  await show(browser, baseUrl, { route: screen.route });
  const missing = [];
  for (const it of interruptions) {
    let there = false;
    for (let waited = 0; waited <= it.within && !(there = await evaluate(it.ready)); waited += 100) await sleep(100);
    if (!there) {
      missing.push(it.name);
      continue;
    }
    if (it.open) await evaluate(it.open);
    await settle(browser, {});
    await each(it);
    for (const step of it.answer) {
      if (!(await evaluate(step))) throw new Error(`"${it.name}" changed: a step of its answer found nothing to press`);
      await sleep(200);
    }
  }
  // Each answer is confirmed by a toast; wait for them to leave, and for the page to be in reach.
  const busy = `${COVERED} || !!document.querySelector("[data-sonner-toast]")`;
  for (let waited = 0; await evaluate(busy); waited += 100) {
    if (waited > 15_000) {
      const what = await evaluate(`[...document.querySelectorAll("[role=dialog], [role=alertdialog], [data-sonner-toast]")].map((d) => d.textContent.trim().slice(0, 60)).join(" | ")`);
      throw new Error(`something still covers the app after the sample's questions were answered: ${what || "no dialog or toast found"}`);
    }
    await sleep(100);
  }
  // A new document starts on the ordinary sample; the screen's own case is set once the
  // sample's questions are answered, so they are asked and answered as they always are.
  if (screen.sample) await evaluate(sample(screen.sample));
  await settle(browser, screen);
  return missing;
}

/**
 * Walks `screens` in one window, the way a11y.mjs and shots.mjs both see the app: it opens once
 * (`arrive`, so the sample's interruptions are on show and then answered), and each next screen is
 * reached by its address in that same window (`go`). A screen that opens something over the app
 * (`open`, the command palette), and a screen that failed, are followed by a fresh window.
 * A screen with a sample case (`sample`) is shown under it, and the case is cleared after.
 *
 * `at.interruption(it, screen)` runs while an interruption is on show over the window opened for
 * `screen`, the first time each one shows; `at.screen(screen)` once a screen is on show and in
 * reach; `at.failed(screen, error)` when it couldn't be reached; `at.missing(name)` for an
 * interruption that never showed.
 *
 * Every screen has a time limit (`SCREEN_MS`, plus `ARRIVE_MS` when it opens a fresh window). A
 * screen that runs out of time is a failure that names it, the script still running on its page
 * is stopped, and the walk goes on in a fresh window. `opts.deadline` (a Date.now() time) is the
 * whole run's cap: a screen not started by then is a failure too. `opts.label` starts each line
 * the walk prints: every screen's name as it starts and as it ends, with how long it took.
 */
export async function walk(browser, baseUrl, screens, interruptions, at, opts = {}) {
  const { evaluate } = browser;
  const label = opts.label ? `${opts.label} ` : "";
  const deadline = opts.deadline ?? Infinity;
  const seen = new Set();
  let fresh = true;
  let n = 0;
  for (const screen of screens) {
    n++;
    const where = `${label}[${n}/${screens.length}] ${screen.name}`;
    const left = deadline - Date.now();
    if (left <= 0) {
      console.log(`${where}: not started, the run's time cap was reached`);
      await at.failed(screen, new Error("not checked: the run's time cap was reached before this screen"));
      continue;
    }
    // An entry with a size of its own is shown at that size, and the window goes back after.
    const home = browser.metrics;
    const started = Date.now();
    const ms = Math.min(left, SCREEN_MS + (fresh ? ARRIVE_MS : 0));
    console.log(`${where}: start`);
    const mine = ++browser.turn;
    const work = turn.run(mine, async () => {
      if (screen.viewport) await resize(browser, { ...home, ...screen.viewport });
      if (fresh) {
        fresh = false;
        const missing = await arrive(browser, baseUrl, screen, interruptions, async (it) => {
          if (seen.has(it.name)) return;
          seen.add(it.name);
          await at.interruption?.(it, screen);
        });
        for (const name of missing) await at.missing?.(name);
      } else await go(browser, screen);
      if (!(await evaluate(`!!document.querySelector("main")`))) throw new Error("the screen never rendered (no <main>)");
      if (!screen.open && (await evaluate(COVERED))) throw new Error("a dialog covers the screen, so what's behind it can't be seen or checked");
      await at.screen(screen);
    });
    let outcome = "done";
    try {
      await limit(work, ms, `timed out after ${Math.round(ms / 1000)} s (the screen's time limit); it hung while opening or checking`);
    } catch (e) {
      fresh = true;
      outcome = `FAILED (${e.message})`;
      if (e.timedOut) {
        // Turn the walk's page over: what the screen left waiting is refused from here on, and
        // script still running on the page (a loop that never ends) is stopped.
        browser.turn++;
        work.catch(() => {});
        await limit(browser.page("Runtime.terminateExecution"), 5000, "").catch(() => {});
      }
      await at.failed(screen, e);
    }
    console.log(`${where}: ${outcome} in ${((Date.now() - started) / 1000).toFixed(1)} s`);
    const after = ++browser.turn;
    await turn.run(after, async () => {
      if (screen.viewport) await limit(resize(browser, home), 5000, "").catch(() => {});
      // Back to the ordinary sample for the screens after it (a fresh window starts there anyway).
      if (screen.sample) await limit(evaluate(sample()), 5000, "").catch(() => {});
    });
    if (screen.open) fresh = true;
  }
}
