// Settings' address: every section, every older name, the names to come, and the two sections
// that are places now. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { SETTINGS_SECTIONS, isSettingsSection, settingsPlace, settingsSection } from "../../lib/settings.ts";
import { PATH, moved, validateSearch } from "./route.ts";

const IDS = SETTINGS_SECTIONS.flatMap((g) => g.items.map((i) => i.id));

test("every section lands on itself", () => {
  assert.equal(PATH, "/settings");
  assert.deepEqual(IDS, ["profile", "region", "appearance", "notifications", "workspaces", "rules", "upkeep", "connected", "accounts", "signins", "access", "integrations", "costs", "plugins", "device", "helper", "about"]);
  for (const id of IDS) {
    assert.equal(validateSearch({ section: id }).section, id);
    assert.equal(moved({ section: id }), null);
    assert.ok(isSettingsSection(id));
  }
});

test("the sections keep their shape: a group, and an id, label, icon and keywords each", () => {
  assert.deepEqual(SETTINGS_SECTIONS.map((g) => g.group), ["You", "Workspace", "Connections", "This device"]);
  for (const g of SETTINGS_SECTIONS) for (const i of g.items) assert.deepEqual(Object.keys(i).sort(), ["icon", "id", "keywords", "label"]);
});

test("no section, or a name Settings never had, is the first section", () => {
  assert.equal(validateSearch({}).section, undefined);
  for (const section of ["nonsense", "constructor", "toString", 4, null]) {
    assert.equal(validateSearch({ section }).section, undefined, String(section));
    assert.equal(moved({ section }), null);
  }
});

test("every older name still lands on the section that took its place", () => {
  assert.equal(validateSearch({ section: "general" }).section, "profile");
  assert.equal(validateSearch({ section: "security" }).section, "device");
  assert.equal(validateSearch({ section: "setup" }).section, "upkeep");
});

test("a section's own tab is kept", () => {
  assert.deepEqual(validateSearch({ section: "access", tab: "rules" }), { section: "access", tab: "rules", details: undefined, peek: undefined, focus: undefined });
  assert.equal(validateSearch({ section: "access", tab: "activity" }).tab, "activity");
});

test("Personas is a place now: its section's address goes there", () => {
  assert.deepEqual(moved({ section: "personas" }), { to: "/personas", search: {} });
  // Nothing of the old address is carried: a persona was never in it.
  assert.deepEqual(moved({ section: "personas", app: "claude-code", tab: "x" }), { to: "/personas", search: {} });
  assert.equal(settingsPlace("personas"), "/personas");
  assert.equal(settingsSection("personas"), undefined);
  assert.equal(isSettingsSection("personas"), false);
});

test("Agent apps is a place now: `apps` and the older `agents` go there, with the app that was open", () => {
  assert.deepEqual(moved({ section: "apps" }), { to: "/agents", search: {} });
  assert.deepEqual(moved({ section: "apps", app: "claude-code" }), { to: "/agents", search: { app: "claude-code" } });
  assert.deepEqual(moved({ section: "agents", app: "cursor" }), { to: "/agents", search: { app: "cursor" } });
  assert.equal(settingsSection("apps"), undefined);
  assert.equal(settingsSection("agents"), undefined);
  assert.equal(isSettingsSection("apps"), false);
});

test("the names to come land on today's sections", () => {
  // Workspace will hold Workspaces and Upkeep; Agent tools and costs will hold Agent costs.
  assert.equal(validateSearch({ section: "workspace" }).section, "workspaces");
  assert.equal(validateSearch({ section: "agent-tools" }).section, "costs");
  assert.equal(moved({ section: "workspace" }), null);
  assert.equal(moved({ section: "agent-tools" }), null);
});

test("details=upkeep is today's Upkeep section", () => {
  assert.deepEqual(validateSearch({ section: "workspace", details: "upkeep" }), { section: "upkeep", tab: undefined, details: "upkeep", peek: undefined, focus: undefined });
  assert.equal(validateSearch({ section: "workspaces", details: "upkeep" }).section, "upkeep");
  assert.equal(validateSearch({ details: "upkeep" }).section, "upkeep");
  assert.equal(validateSearch({ section: "upkeep", details: "upkeep" }).section, "upkeep");
  // Details belong to Workspace; another section keeps its own page, and an unknown detail is nothing.
  assert.equal(validateSearch({ section: "about", details: "upkeep" }).section, "about");
  assert.equal(validateSearch({ section: "workspace", details: "nonsense" }).section, "workspaces");
  assert.equal(validateSearch({ section: "workspace", details: "nonsense" }).details, undefined);
});

test("a rule file opens as a peek over Settings", () => {
  assert.equal(validateSearch({ section: "rules", peek: "rule:AGENTS.md" }).peek, "rule:AGENTS.md");
});
