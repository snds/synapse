// Skills (drawn Mobile / 05, Mobile / 06 and Desktop / 04): chips, the list, and the skill beside it.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

/** Script that waits until `test` (script text) is true, at most three seconds, and says whether it was. */
const until = (test) => `(async () => { for (let i = 0; i < 60; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;
/** Script that runs each step in turn, and throws when one finds nothing, so the entry fails instead of picturing the wrong state. */
const steps = (...all) => `(async () => { let n = 0; for (const step of [${all.map((s) => `async () => (${s})`).join(", ")}]) { n++; if (!(await step())) throw new Error("step " + n + " of this entry's open script found nothing"); } return true; })()`;
/**
 * Opens New skill the way a person does: the sidebar's "New skill" on a desktop, the create button
 * on the Skills tab on a phone (a tap runs the tab's own create).
 */
const OPEN_NEW_SKILL = `(() => { const b = [...document.querySelectorAll("button, a")].find((x) => x.offsetParent !== null && (x.getAttribute("aria-label") ?? x.textContent.trim()) === "New skill") ?? document.querySelector("button[aria-label='Create']"); if (!b) return false; b.click(); return true; })()`;
const FORM_OPEN = `[...document.querySelectorAll("[role=dialog]")].some((d) => d.textContent.includes("Words that load this skill."))`;
/** Types `value` into the dialog's field labelled `label`, as a person does (React reads the input event). */
const type = (label, value) => `(() => { const l = [...document.querySelectorAll("[role=dialog] label")].find((x) => x.textContent.trim() === ${JSON.stringify(label)}); const i = l && (document.getElementById(l.htmlFor) ?? l.parentElement.querySelector("input")); if (!i) return false; const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set; set.call(i, ${JSON.stringify(value)}); i.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`;
const AT_REST = `(async () => { await new Promise((r) => setTimeout(r, 400)); document.activeElement?.blur(); return true; })()`;

export default [
  { name: "Domains & skills: a skill's sheet", route: "/skills?skill=03-skills%2Fuid-color-for-ui%2FSKILL.md", sean: { area: "skills", screen: "detail", drawn: ["phone", "desktop"] } },
  { name: "A skill's page", route: "/skill?path=03-skills%2Fdesign-foundations%2FSKILL.md" },
  // Screens the list didn't have until the screenshots needed them (2026-11-13).
  { name: "Domains & skills", route: "/skills", sean: { area: "skills", screen: "list", drawn: ["phone", "desktop"] } },
  { name: "Skills: hubs", route: "/skills?show=hub", sean: { area: "skills", screen: "hubs" } },
  // New skill (drawn Mobile / 07 and Desktop / 05; third pass): the form, and the writer's refusal
  // of a trigger another skill has, under the field. Only the sample answers it (gap 6).
  { name: "Skills: New skill", route: "/skills", open: steps(OPEN_NEW_SKILL, until(FORM_OPEN), type("Name", "release-notes"), type("Hub", "lead-ui-designer"), type("Triggers", "release notes, changelog, what shipped"), AT_REST), sean: { area: "skills", screen: "new", drawn: ["phone", "desktop"] } },
  {
    name: "Skills: New skill, a trigger another skill has",
    route: "/skills",
    open: steps(OPEN_NEW_SKILL, until(FORM_OPEN), type("Name", "brand-colour"), type("Triggers", "palette"), `(() => { const b = [...document.querySelectorAll("[role=dialog] button")].find((x) => x.textContent.trim() === "Create skill"); if (!b) return false; b.click(); return true; })()`, until(`[...document.querySelectorAll("[role=dialog]")].some((d) => d.textContent.includes("already loads"))`), AT_REST),
    sean: { area: "skills", screen: "new-refused" },
  },
];
