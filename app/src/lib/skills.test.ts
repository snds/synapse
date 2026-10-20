// Domains & skills as a structure (F23): foundations, hubs holding their spokes, then the rest.
// Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Skill } from "../generated/Skill.ts";
import { domainTree, makeup, NO_DOMAIN } from "./skills.ts";

const skill = (name: string, tier: string | null, domain: string | null, hub: string | null = null): Skill => ({
  path: `03-skills/${name}/SKILL.md`, name, description: "", tier, hub, domain, triggers: 1,
});

test("spokes nest in their hub, foundations come first, and the rest last", () => {
  const t = domainTree([
    skill("uid-color", "spoke", "design", "lead-ui"),
    skill("lead-ui", "hub", "design"),
    skill("found-color", "foundation", "design"),
    skill("uid-type", "spoke", "design", "lead-ui"),
    skill("qa", "cross-cutting", null),
    skill("eng-hub", null, "engineering"),
    skill("eng-api", null, "engineering", "eng-hub"),
    skill("design-api", "spoke", "design", "eng-hub"),
    skill("orphan", "spoke", "design", "no-such-hub"),
    skill("loose", null, "design"),
  ]);
  assert.deepEqual(t.map((d) => d.domain), ["design", "engineering", NO_DOMAIN]);
  const design = t[0];
  assert.deepEqual(design.foundations.map((s) => s.name), ["found-color"]);
  assert.deepEqual(design.hubs.map((h) => [h.hub.name, h.spokes.map((s) => s.name)]), [["lead-ui", ["uid-color", "uid-type"]]]);
  assert.deepEqual(design.other.map((s) => s.name), ["loose", "orphan"], "a hub that names nothing here leaves its spoke with the rest");
  // A skill others name as their hub is one, and holds its spokes from any domain.
  assert.deepEqual(t[1].hubs.map((h) => [h.hub.name, h.spokes.map((s) => s.name)]), [["eng-hub", ["design-api", "eng-api"]]]);
  assert.equal(design.total, 6, "the cross-domain spoke is shown inside its hub, not twice");
  assert.equal(makeup(design), "1 foundation · 1 hub with 2 spokes · 2 other");
  assert.equal(makeup(t[2]), "1 cross-cutting");
});
