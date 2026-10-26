import type { IconName } from "@unicron/ui";

export type SettingsSection = "general" | "security" | "setup" | "personas" | "integrations" | "apps" | "agents" | "plugins";

/**
 * Settings' sections (F4): this device's own settings, then what connects the workspace to
 * accounts, apps, agents and plugins, which the rail's Connect and Build groups used to hold.
 */
export const SETTINGS_SECTIONS: { group: string; items: { id: SettingsSection; label: string; icon: IconName }[] }[] = [
  { group: "This device", items: [
    { id: "general", label: "General", icon: "tune" },
    { id: "security", label: "Security", icon: "lock" },
    { id: "setup", label: "Workspace setup", icon: "build" },
  ] },
  { group: "Connections", items: [
    { id: "personas", label: "Personas & access", icon: "shield_person" },
    { id: "integrations", label: "Integrations", icon: "cable" },
    { id: "apps", label: "Agent apps", icon: "apps" },
    { id: "agents", label: "Agents", icon: "smart_toy" },
    { id: "plugins", label: "Plugins", icon: "extension" },
  ] },
];
const SECTION_IDS = new Set<string>(SETTINGS_SECTIONS.flatMap((g) => g.items.map((i) => i.id)));
export const isSettingsSection = (s: unknown): s is SettingsSection => typeof s === "string" && SECTION_IDS.has(s);
