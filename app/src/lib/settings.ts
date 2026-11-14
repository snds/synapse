import type { IconName } from "@unicron/ui";

export type SettingsSection =
  | "profile" | "personas" | "region" | "appearance" | "notifications"
  | "workspaces" | "rules" | "upkeep"
  | "accounts" | "access" | "integrations" | "apps" | "costs" | "plugins"
  | "device" | "about";

/**
 * Settings' sections (D150), by what a person is looking for rather than where a value is stored:
 * you, the workspace, what connects to it, and this device. Where each value applies (everywhere,
 * a persona, this device, this app) is shown on the value itself (D149), not by splitting pages.
 */
export const SETTINGS_SECTIONS: { group: string; items: { id: SettingsSection; label: string; icon: IconName; keywords: string }[] }[] = [
  { group: "You", items: [
    { id: "profile", label: "Profile", icon: "user", keywords: "name email persona focus" },
    { id: "personas", label: "Personas", icon: "user--avatar", keywords: "work personal employer client identity commit walls" },
    { id: "region", label: "Region & language", icon: "language", keywords: "locale formats date time zone currency units week clock" },
    { id: "appearance", label: "Appearance", icon: "color-palette", keywords: "theme dark light motion" },
    { id: "notifications", label: "Notifications", icon: "notification", keywords: "alerts quiet hours" },
  ] },
  { group: "Workspace", items: [
    { id: "workspaces", label: "Workspaces", icon: "folder", keywords: "switch open create import" },
    { id: "rules", label: "Rules & instructions", icon: "test-tool", keywords: "agents claude cursor codex markdown memory instructions" },
    { id: "upkeep", label: "Upkeep", icon: "health-cross", keywords: "setup installers scan maintenance doctor schedule" },
  ] },
  { group: "Connections", items: [
    { id: "accounts", label: "Accounts & repos", icon: "password", keywords: "github gitlab bitbucket git login access" },
    { id: "access", label: "Identities & access", icon: "group--security", keywords: "identities rules walls tester explain activity audit log policy tokens credentials" },
    { id: "integrations", label: "Integrations", icon: "plug", keywords: "mcp servers api" },
    { id: "apps", label: "Agent apps", icon: "bot", keywords: "claude cursor codex agents" },
    { id: "costs", label: "Agent costs", icon: "money", keywords: "cost limit budget spend tokens dollars price" },
    { id: "plugins", label: "Plugins", icon: "extensions", keywords: "extensions" },
  ] },
  { group: "This device", items: [
    { id: "device", label: "Device & security", icon: "laptop", keywords: "start login lock touch id" },
    { id: "about", label: "About", icon: "information", keywords: "version update updates check restart reload build channel" },
  ] },
];

/** Older addresses still land on the section that took their place. */
const MOVED: Record<string, SettingsSection> = { general: "profile", security: "device", setup: "upkeep", agents: "apps" };

const SECTION_IDS = new Set<string>(SETTINGS_SECTIONS.flatMap((g) => g.items.map((i) => i.id)));
export const settingsSection = (s: unknown): SettingsSection | undefined =>
  typeof s !== "string" ? undefined : SECTION_IDS.has(s) ? (s as SettingsSection) : MOVED[s];
export const isSettingsSection = (s: unknown): s is SettingsSection => typeof s === "string" && SECTION_IDS.has(s);
