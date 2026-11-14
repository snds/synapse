// Settings: every section. Three entries keep the names of sections that are places now
// (Personas, Agent apps): their old addresses must still land, so they stay here.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Settings: general", route: "/settings" },
  { name: "Settings: an agent app's sheet", route: "/settings?section=apps&app=claude-code" },
  { name: "Settings: a section for later", route: "/settings?section=plugins" },
  { name: "Settings: Personas & access", route: "/settings?section=personas" },
  { name: "Settings: Identities & access, identities", route: "/settings?section=access" },
  { name: "Settings: Identities & access, rules and the tester", route: "/settings?section=access&tab=rules" },
  { name: "Settings: Identities & access, activity", route: "/settings?section=access&tab=activity" },
  { name: "Settings: Workspace setup", route: "/settings?section=setup" },
  { name: "Settings: About", route: "/settings?section=about" },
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
];
