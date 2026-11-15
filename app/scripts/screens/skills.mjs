// Skills (drawn Mobile / 05, Mobile / 06 and Desktop / 04): chips, the list, and the skill beside it.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Domains & skills: a skill's sheet", route: "/skills?skill=03-skills%2Fuid-color-for-ui%2FSKILL.md", sean: { area: "skills", screen: "detail", drawn: ["phone", "desktop"] } },
  { name: "A skill's page", route: "/skill?path=03-skills%2Fdesign-foundations%2FSKILL.md" },
  // Screens the list didn't have until the screenshots needed them (2026-11-13).
  { name: "Domains & skills", route: "/skills", sean: { area: "skills", screen: "list", drawn: ["phone", "desktop"] } },
  { name: "Skills: hubs", route: "/skills?show=hub", sean: { area: "skills", screen: "hubs" } },
];
