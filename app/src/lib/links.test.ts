// Links to items (D107): an app link opens only what a place shows, never an action; the web link
// is the file at its anchor or line; Copy link copies both. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { anchorOffset, appLink, fieldItem, fieldKey, fieldLine, linkText, parseAppLink, slug, webLink } from "./links.ts";

test("an app link opens its place with what it shows", () => {
  assert.deepEqual(parseAppLink("sy-app://health?issue=batons.size%3A07-projects%2Fx%2FSESSION-STATE.md"), {
    to: "/health",
    search: { issue: "batons.size:07-projects/x/SESSION-STATE.md" },
  });
  assert.deepEqual(parseAppLink("sy-app://projects?project=07-projects/26-app/SESSION-STATE.md&item=next-action"), {
    to: "/projects",
    search: { project: "07-projects/26-app/SESSION-STATE.md", item: "next-action" },
  });
  assert.deepEqual(parseAppLink("sy-app://home"), { to: "/", search: {} });
  assert.deepEqual(parseAppLink("sy-app:graph?node=a.md&flat=true"), { to: "/graph", search: { node: "a.md", flat: true } });
});

test("a link never starts anything, and other links aren't the app's", () => {
  assert.deepEqual(parseAppLink("sy-app://projects?project=p&resume=true")?.search, { project: "p" }, "resume opens a dialog: dropped");
  assert.equal(parseAppLink("sy-app://shutdown"), null, "no such place");
  assert.deepEqual(parseAppLink("sy-app://harnesses?tab=review&proposal=p-1"), { to: "/harnesses", search: { tab: "review", proposal: "p-1" } });
  assert.equal(parseAppLink("sy://gh-personal/token"), null, "a secret reference isn't a link");
  // A check's row and the chip it is under are part of a link since 2026-11.
  assert.deepEqual(parseAppLink("sy-app://health?check=links.resolve&show=upkeep"), { to: "/health", search: { check: "links.resolve", show: "upkeep" } });
  assert.equal(appLink("/health", { check: "links.resolve", peek: "file:a.md" }), "sy-app://health?check=links.resolve");
  assert.equal(parseAppLink("https://example.com/health?issue=x"), null);
  assert.equal(parseAppLink("not a link"), null);
});

test("the app link is the place and its item, and reads back the same", () => {
  const link = appLink("/import", { id: "scan-1", finding: "f-scan-1-0007", filter: "pending", junk: "x" });
  assert.equal(link, "sy-app://import?id=scan-1&finding=f-scan-1-0007&filter=pending");
  assert.deepEqual(parseAppLink(link), { to: "/import", search: { id: "scan-1", finding: "f-scan-1-0007", filter: "pending" } });
  assert.equal(appLink("/", {}), "sy-app://home");
  assert.equal(appLink("/projects", { project: "p", resume: true }), "sy-app://projects?project=p");
});

test("the web link is the file at its anchor or line", () => {
  const base = { blob: "https://github.com/acme/widget/blob/", branch: "main", commit: "c1eb660" };
  assert.equal(webLink(base, "docs/plan/decisions.md", { anchor: "d107" }), `${base.blob}main/docs/plan/decisions.md#d107`);
  assert.equal(webLink(base, "07-projects/26-app/SESSION-STATE.md", { line: 15 }), `${base.blob}c1eb660/07-projects/26-app/SESSION-STATE.md?plain=1#L15`, "a line is pinned to a commit");
  assert.equal(webLink({ ...base, commit: null }, "a.md", { line: 3 }), `${base.blob}main/a.md?plain=1#L3`, "never fetched: the branch");
  assert.equal(webLink(base, "a b/c#d.md"), `${base.blob}main/a%20b/c%23d.md`);
  assert.equal(webLink(null, "x.md"), undefined, "no GitHub remote: no web link");
  assert.equal(linkText("sy-app://home", "https://x"), "In the app: sy-app://home\nOn the web: https://x");
  assert.equal(linkText("sy-app://home"), "In the app: sy-app://home");
});

test("an item's anchor is found as GitHub would write it", () => {
  assert.equal(slug("Links to every item"), "links-to-every-item");
  assert.equal(slug("🤝 Live handoff (the baton)"), "-live-handoff-the-baton");
  const text = "# Log\n\n| D106 <a name=\"d106\"></a> | x |\n| D107 <a name=\"d107\"></a> | y |\n## Links to every item\nbody\n";
  assert.equal(text.slice(anchorOffset(text, "d107")).split("\n")[0], "| D107 <a name=\"d107\"></a> | y |");
  assert.equal(text.slice(anchorOffset(text, "links-to-every-item")).split("\n")[0], "## Links to every item");
  assert.equal(anchorOffset(text, "d108"), -1);
});

test("a baton field's link names it, and its line is found", () => {
  assert.equal(fieldKey("next-action"), "next_action");
  assert.equal(fieldItem("open_decisions"), "open-decisions");
  const baton = "# S\n\n### Live handoff\n\n- **TL;DR (for future agent)**: x\n- **Current focus**: y\n- **Next action**: z\n";
  assert.equal(fieldLine(baton, "next_action"), 7);
  assert.equal(fieldLine(baton, "current_focus"), 6);
  assert.equal(fieldLine(baton, "blocked_on"), undefined);
  assert.equal(fieldLine(baton, "tldr"), 5, "the service's names: TL;DR is tldr");
  assert.equal(fieldLine("- **In-flight / do-not-touch**: x\n", "in_flight"), 1);
});
