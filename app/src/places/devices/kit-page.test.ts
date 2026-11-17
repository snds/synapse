import assert from "node:assert/strict";
import { test } from "node:test";
import { kitPage, madeDay } from "./kit-page.ts";

const words = Array.from({ length: 24 }, (_, i) => ["amber", "anchor", "apple", "arch"][i % 4]);
const input = {
  app: "App",
  workspace: "snds/<workspace>",
  words,
  link: "https://relay.example/restore#1.AAAA.d3M",
  qrSvg: "<svg viewBox=\"0 0 10 10\"><path d=\"M0 0h1v1H0z\"/></svg>",
  relay: "https://relay.example",
  relayWorkspace: "ws-0042",
  made: "2026-11-16",
};

test("the printed kit holds the QR, the 24 words in order, and where the workspace lives", () => {
  const html = kitPage(input);
  assert.ok(html.startsWith("<!doctype html>"));
  assert.ok(html.includes(input.qrSvg));
  // The words read in order once the markup is gone, as the phone's file upload reads them.
  const text = html.replace(/<[^>]*>/g, " ").replace(/\b\d\d\b/g, " ");
  assert.ok(text.replace(/\s+/g, " ").includes(words.join(" ")));
  assert.ok(html.includes("ws-0042") && html.includes("https://relay.example"));
  // The link rides in a meta tag, for the phone's restore page.
  assert.match(html, /<meta name="sy-recovery-kit" content="https:\/\/relay\.example\/restore#1\.AAAA\.d3M">/);
  // Names are escaped.
  assert.ok(html.includes("snds/&lt;workspace&gt;"));
  assert.ok(!html.includes("snds/<workspace>"));
  // Nothing is fetched: no script, no outside link.
  assert.ok(!/<script|<link |src="http/.test(html));
});

test("a kit with the wrong number of words isn't printed", () => {
  assert.throws(() => kitPage({ ...input, words: words.slice(1) }));
});

test("the day a kit was made", () => {
  assert.equal(madeDay(null), "");
  assert.match(madeDay(1_763_251_200), /^2025-11-1[56]$/);
});
