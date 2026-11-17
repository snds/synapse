import assert from "node:assert/strict";
import { test } from "node:test";
import {
  EMPTY, added, agentMayRead, budgetLine, consentLine, droppedLine, extraOf, filled, footerLine, keepLabel, keptOf, linksIn, load, ran, save, sourceLine, startLinks, toggle,
} from "./research.ts";
import type { ResearchFinding } from "../generated/ResearchFinding.ts";

const finding = (id: string, sure: boolean, template: string | null = id): ResearchFinding => ({
  id, fact: `Fact ${id}`, source: "https://github.com/snds/workspace", shown: "github.com/snds/workspace", place: "description", sure, template, by: template ? "synapse" : "agent",
});
const none = { no_source: 0, private: 0, copied: 0 };

test("The links start from the interview's answer, or one blank field", () => {
  assert.deepEqual(linksIn("Sure: https://github.com/snds, and (https://snds.dev/work). Also github.com/x"), ["https://github.com/snds", "https://snds.dev/work"]);
  assert.deepEqual(startLinks(EMPTY, "skip"), [""]);
  assert.deepEqual(startLinks(EMPTY, "https://a.example/"), ["https://a.example/"]);
  assert.deepEqual(startLinks({ ...EMPTY, links: ["github.com/snds"] }, "https://a.example/"), ["github.com/snds"]);
  assert.deepEqual(filled([" github.com/snds ", "", "  "]), ["github.com/snds"]);
});

test("Sure findings start kept, unsure ones rejected, and only kept ones reach the setup", () => {
  let s = ran({ ...EMPTY, links: ["github.com/snds"] }, { id: "r1", findings: [finding("a", true), finding("b", true), finding("c", false)], dropped: none });
  assert.deepEqual(s.kept, ["a", "b"]);
  assert.equal(footerLine(s), "Step 2 of 4 · optional · 2 of 3 results kept");
  assert.equal(keepLabel(s), "Keep 2 results");
  s = toggle(s, "b", false);
  s = toggle(s, "c", true);
  assert.deepEqual(keptOf(s).map((k) => k.fact), ["Fact a", "Fact c"]);
  assert.deepEqual(extraOf(s), {}, "nothing reaches the setup until the person continues");
  assert.deepEqual(extraOf({ ...s, done: "kept" }).found?.length, 2);
  assert.deepEqual(extraOf({ ...s, done: "skipped" }), {});
  assert.equal(keepLabel({ ...s, kept: [] }), "Continue with none");
});

test("The agent's findings are added unticked, and its drops counted", () => {
  const s = ran(EMPTY, { id: "r1", findings: [finding("a", true)], dropped: none });
  const more = added(s, [finding("agent-1", false, null), { ...finding("dup", false, null), fact: "fact a" }], { no_source: 1, private: 0, copied: 1 });
  assert.equal(more.run?.findings.length, 2);
  assert.equal(more.run?.findings[1].id, "r1:agent-1");
  assert.deepEqual(more.kept, ["a"]);
  assert.equal(droppedLine(more.run?.dropped), "Dropped: 1 guess with no source · 1 result copied word for word");
  assert.equal(droppedLine(none), null);
  assert.equal(droppedLine({ no_source: 2, private: 1, copied: 0 }), "Dropped: 2 guesses with no source · 1 result with private details");
});

test("A pasted bio stands in for the links", () => {
  const s = { ...EMPTY, mode: "bio" as const, bio: "  I write essays.  ", done: "bio" as const };
  assert.deepEqual(extraOf(s), { bio: "I write essays." });
  assert.equal(keepLabel(s), "Use this bio");
  assert.equal(footerLine(s), "Step 2 of 4 · optional · a short bio instead");
});

test("Each finding names its page and place; the limits are stated", () => {
  assert.equal(sourceLine(finding("a", true)), "Source: github.com/snds/workspace · description");
  assert.equal(sourceLine(finding("a", false)), "Source: github.com/snds/workspace · description · unsure");
  assert.equal(budgetLine({ pages: 12, pages_per_link: 4, bytes: 2_000_000, page_bytes: 500_000, seconds: 30 }), "Up to 12 pages, 2 MB and 30 seconds. No sign-in, no cookies. Follows each site's robots.txt.");
});

test("The step is kept in storage and survives a bad value", () => {
  const box = new Map<string, string>();
  const st = { getItem: (k: string) => box.get(k) ?? null, setItem: (k: string, v: string) => void box.set(k, v), removeItem: (k: string) => void box.delete(k) };
  const s = { ...EMPTY, links: ["github.com/snds"], kept: ["a"] };
  save(st, s);
  assert.deepEqual(load(st), s);
  box.set("sy.research", "{bad");
  assert.deepEqual(load(st), EMPTY);
});

test("The agent reads the pages only after the person ticks it", () => {
  assert.equal(EMPTY.agent, false, "off by default");
  assert.equal(agentMayRead(EMPTY, true), false);
  assert.equal(agentMayRead({ ...EMPTY, agent: true }, false), false, "no agent app connected");
  assert.equal(agentMayRead({ ...EMPTY, agent: true }, true), true);
  assert.equal(consentLine("Claude Code"), "The page text, without contact details, goes to Claude Code.");
  const box = new Map<string, string>([["sy.research", JSON.stringify({ links: [], kept: [], agent: "yes" })]]);
  assert.equal(load({ getItem: (k: string) => box.get(k) ?? null }).agent, false, "only a real tick counts");
});
