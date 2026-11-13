// The app's screens, as a headless browser reaches them: one list for the accessibility gate
// (a11y.mjs) and the screenshots (shots.mjs). A new screen, or a new state that opens over one,
// goes here once and gets both.
//
// `route` is the hash address. `open`, when present, is script that runs once the screen has
// loaded, to open something an address can't (the command palette).

/** Script that presses the first `selector` element (the one reading `label`, when given); false when there's none. */
const press = (selector, label) =>
  `(() => { const b = [...document.querySelectorAll(${JSON.stringify(selector)})].find((x) => ${label === undefined} || x.textContent.trim() === ${JSON.stringify(label ?? "")}); if (!b) return false; b.click(); return true; })()`;
/**
 * Script that presses `selector` inside the sheet titled `title` (its close button, say); false when
 * there's none. A screen can have a sheet of its own open under the one being answered.
 */
const pressInSheet = (title, selector) =>
  `(() => { const sheet = [...document.querySelectorAll("[data-slot=sheet-content]")].find((d) => [...d.querySelectorAll("[data-slot=sheet-title]")].some((t) => t.textContent.trim() === ${JSON.stringify(title)})); const b = sheet?.querySelector(${JSON.stringify(selector)}); if (!b) return false; b.click(); return true; })()`;
/** Script that's true while a `selector` element reading `label` is there. */
const has = (selector, label) =>
  `[...document.querySelectorAll(${JSON.stringify(selector)})].some((x) => x.textContent.trim() === ${JSON.stringify(label)})`;

/**
 * What the sample workspace puts in front of the app on every page load, in the order it comes.
 * A person deals with each once and then uses the app, so the tools do the same before they walk
 * the screens: until the first is answered, a dialog covers every screen and nothing behind it
 * can be checked or seen. Each is a state of its own too, checked and pictured before its answer.
 *
 * `ready` is true once it's on show (waited for up to `within` ms), `open` brings its full view
 * up, and `answer` is the steps that put it away with the answer that changes least: this app's
 * own preferences kept, and the agent's call denied (what no answer does after two minutes).
 */
export const INTERRUPTIONS = [
  {
    // src/mock/settings.ts (D149): the workspace's backup differs from this app's preferences.
    name: "The workspace's preferences question",
    within: 3000,
    ready: has("[role=dialog] button", "Keep this app's"),
    answer: [press("[role=dialog] button", "Keep this app's")],
  },
  {
    // src/mock/approvals.ts (D199): four seconds in, an agent asks first. Denied, then closed.
    name: "Ask first: an agent's call waiting",
    within: 8000,
    ready: has("[data-sonner-toast] button", "Review"),
    open: press("[data-sonner-toast] button", "Review"),
    answer: [press("[role=dialog] button", "Deny"), pressInSheet("Waiting for your answer", "[data-slot=sheet-close]")],
  },
];

/** Every screen, and the states that open over one. */
export const SCREENS = [
  { name: "Home", route: "/" },
  { name: "Health: issues", route: "/health" },
  { name: "Health: an issue's sheet", route: "/health?issue=frontmatter.portable%3A07-projects%2F18-bootstrap-generator%2FSPEC.md" },
  { name: "Health: a waiting fix's sheet", route: "/health?tab=fixes&fix=001-fix-1-issue-in-1-file" },
  { name: "Health: tools", route: "/health?tab=tools" },
  { name: "Health: a tool run's sheet", route: "/health?tab=tools&run=run-2" },
  { name: "Health: create and import", route: "/health?tab=scores" },
  { name: "Harnesses", route: "/harnesses" },
  { name: "Harnesses: a harness's sheet", route: "/harnesses?harness=visual-qa.literal" },
  // The sample's run that waits for a person's call (src/mock/harnesses.ts). Until 2026-11-13 this
  // named a run the sample no longer has, so the screen was Harnesses with nothing open.
  { name: "Harnesses: a run waiting for a person", route: "/harnesses?run=run-c517c0ba11a5a24b" },
  { name: "History", route: "/history" },
  { name: "History: an override's sheet", route: "/history?override=ovr-20261029-1a2b3c" },
  { name: "Library", route: "/library" },
  { name: "Library: a file open", route: "/library?file=03-skills%2Fuid-color-for-ui%2FSKILL.md" },
  { name: "Graph", route: "/graph" },
  { name: "Graph: a node's sheet", route: "/graph?node=03-skills%2Flead-ui-designer%2FSKILL.md" },
  { name: "Graph: the list", route: "/graph?view=list" },
  { name: "Projects", route: "/projects" },
  { name: "Projects: a link to a status-page item", route: "/projects?item=test-c8" },
  { name: "Library: a link to a heading", route: "/library?file=03-skills%2Fuid-color-for-ui%2FSKILL.md&item=contrast" },
  { name: "Domains & skills: a skill's sheet", route: "/skills?skill=03-skills%2Fuid-color-for-ui%2FSKILL.md" },
  { name: "A skill's page", route: "/skill?path=03-skills%2Fdesign-foundations%2FSKILL.md" },
  { name: "Settings: general", route: "/settings" },
  { name: "Settings: an agent app's sheet", route: "/settings?section=apps&app=claude-code" },
  { name: "Settings: a section for later", route: "/settings?section=plugins" },
  { name: "Settings: Personas & access", route: "/settings?section=personas" },
  { name: "Settings: Identities & access, identities", route: "/settings?section=access" },
  { name: "Settings: Identities & access, rules and the tester", route: "/settings?section=access&tab=rules" },
  { name: "Settings: Identities & access, activity", route: "/settings?section=access&tab=activity" },
  { name: "Settings: Workspace setup", route: "/settings?section=setup" },
  { name: "Settings: About", route: "/settings?section=about" },
  { name: "Import: ready to scan", route: "/import?id=imp-sample-2" },
  { name: "Import: the review", route: "/import?id=imp-sample-1" },
  { name: "Import: a finding's sheet", route: "/import?id=imp-sample-1&finding=f-imp-sample-1-0003" },
  { name: "Import into this workspace", route: "/merge" },
  { name: "Create: the first step", route: "/create" },
  // Screens the list didn't have until the screenshots needed them (2026-11-13).
  { name: "Domains & skills", route: "/skills" },
  { name: "Health: waiting fixes", route: "/health?tab=fixes" },
  { name: "Harnesses: recent runs", route: "/harnesses?tab=runs" },
  { name: "Harnesses: checks", route: "/harnesses?tab=checks" },
  { name: "Harnesses: gates", route: "/harnesses?tab=gates" },
  { name: "Settings: Region & language", route: "/settings?section=region" },
  { name: "Settings: Appearance", route: "/settings?section=appearance" },
  { name: "Settings: Notifications", route: "/settings?section=notifications" },
  { name: "Settings: Workspaces", route: "/settings?section=workspaces" },
  { name: "Settings: Rules & instructions", route: "/settings?section=rules" },
  { name: "Settings: Accounts & repos", route: "/settings?section=accounts" },
  { name: "Settings: Integrations", route: "/settings?section=integrations" },
  { name: "Settings: Agent apps", route: "/settings?section=apps" },
  { name: "Settings: Agent costs", route: "/settings?section=costs" },
  { name: "Settings: Device & security", route: "/settings?section=device" },
  { name: "An address with no place", route: "/nowhere" },
  {
    name: "Command palette",
    route: "/",
    open: `document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", metaKey: true, ctrlKey: true, bubbles: true }))`,
  },
];

/** The app follows the system's light or dark setting until someone picks one, so the browser's is set. */
export const THEMES = ["light", "dark"];
