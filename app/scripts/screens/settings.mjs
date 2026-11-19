// Settings: every section. Three entries keep the names of sections that are places now
// (Personas, Agent apps): their old addresses must still land, so they stay here.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

/** Script that waits until `test` (script text) is true, at most three seconds, and says whether it was. */
const until = (test) => `(async () => { for (let i = 0; i < 60; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;
/** A row of Settings' section list reading `words`, on show. */
const row = (words) => `[...document.querySelectorAll("[data-slot=settings-frame] button, [data-slot=settings-frame] a")].some((b) => b.offsetParent !== null && b.textContent.trim() === ${JSON.stringify(words)})`;

export default [
  // On a phone, Personas and Agents are reached from Settings, the top-right button's screen
  // (cross-app decisions §8; Y-29): the walk fails if either row is missing.
  { name: "Phone: Settings reaches Personas and Agents", route: "/settings", maxWidth: 599, open: `(async () => { if (!(await ${until(`${row("Personas")} && ${row("Agents")}`)})) throw new Error("Settings on a phone has no Personas or no Agents row"); return true; })()` },
  // The frame (Y-29): the section list beside one section; on a phone the list, each section pushed.
  // On a desktop it opens on Workspace, the drawn Settings screen; on a phone the drawn Sources rows stand above the list.
  { name: "Settings: general", route: "/settings", sean: { area: "settings", screen: "frame", drawn: ["phone", "desktop"] } },
  // Inside a section (second pass): on a phone each is pushed, and its rows stack. Profile is the
  // first section; Region and language and Agent tools and costs hold the widest controls.
  { name: "Settings: Profile", route: "/settings?section=profile", sean: { area: "settings", screen: "profile" } },
  { name: "Settings: an agent app's sheet", route: "/settings?section=apps&app=claude-code" },
  { name: "Settings: a section for later", route: "/settings?section=plugins" },
  { name: "Settings: Personas & access", route: "/settings?section=personas" },
  { name: "Settings: Identities & access, identities", route: "/settings?section=access" },
  { name: "Settings: Identities & access, rules and the tester", route: "/settings?section=access&tab=rules" },
  { name: "Settings: Identities & access, activity", route: "/settings?section=access&tab=activity" },
  { name: "Settings: Workspace setup", route: "/settings?section=setup", sean: { area: "settings", screen: "upkeep" } },
  { name: "Settings: About", route: "/settings?section=about" },
  { name: "Settings: Region & language", route: "/settings?section=region", sean: { area: "settings", screen: "region-and-language" } },
  { name: "Settings: Appearance", route: "/settings?section=appearance", sean: { area: "settings", screen: "appearance" } },
  { name: "Settings: Notifications", route: "/settings?section=notifications" },
  // Its switches, off and disabled, on both grounds.
  { name: "Settings: Device and security", route: "/settings?section=device" },
  { name: "Settings: Workspaces", route: "/settings?section=workspaces", sean: { area: "settings", screen: "workspace" } },
  { name: "Settings: Rules & instructions", route: "/settings?section=rules" },
  { name: "Settings: Accounts & repos", route: "/settings?section=accounts" },
  { name: "Settings: Integrations", route: "/settings?section=integrations" },
  { name: "Settings: Agent apps", route: "/settings?section=apps" },
  { name: "Settings: Agent costs", route: "/settings?section=costs", sean: { area: "settings", screen: "agent-tools-and-costs" } },
  { name: "Settings: Device & security", route: "/settings?section=device" },
];
