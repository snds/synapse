import type { IconName } from "@unicron/ui";

export type SettingsSection =
  | "profile" | "region" | "appearance" | "notifications"
  | "workspaces" | "rules" | "upkeep"
  | "connected" | "accounts" | "signins" | "access" | "integrations" | "costs" | "plugins"
  | "device" | "helper" | "about";

/**
 * Settings' sections (D150), by what a person is looking for rather than where a value is stored:
 * you, the workspace, what connects to it, and this device. Where each value applies (everywhere,
 * one kind of workspace, this device, this app) is shown on the value itself (D149), not by splitting pages.
 * Agent apps were a section until 2026-11; they are a place now (`/agents`), and the old address
 * lands there (`settingsPlace`). Personas gave way to a setting on each workspace (D278), so that
 * address lands on Workspace.
 */
export const SETTINGS_SECTIONS: { group: string; items: { id: SettingsSection; label: string; icon: IconName; keywords: string }[] }[] = [
  { group: "You", items: [
    { id: "profile", label: "Profile", icon: "user", keywords: "name email" },
    { id: "region", label: "Region and language", icon: "language", keywords: "locale formats date time zone currency units week clock" },
    { id: "appearance", label: "Appearance", icon: "color-palette", keywords: "theme dark light motion" },
    { id: "notifications", label: "Notifications", icon: "notification", keywords: "alerts quiet hours" },
  ] },
  { group: "Workspace", items: [
    { id: "workspaces", label: "Workspace", icon: "folder", keywords: "workspaces sources folder git switch open create import personal employer work publish pull request commit" },
    { id: "rules", label: "Rules and instructions", icon: "test-tool", keywords: "agents claude cursor codex markdown memory instructions" },
    { id: "upkeep", label: "Upkeep", icon: "health-cross", keywords: "setup installers scan maintenance doctor schedule" },
  ] },
  { group: "Connections", items: [
    { id: "connected", label: "Connected apps", icon: "link", keywords: "warpcore apps together pair" },
    { id: "accounts", label: "Accounts and repos", icon: "password", keywords: "github gitlab bitbucket git login access" },
    { id: "signins", label: "Agent sign-ins", icon: "login", keywords: "claude code codex cursor gemini copilot sign in login connect writer suggestions haiku" },
    { id: "access", label: "Identities and access", icon: "group--security", keywords: "identities rules walls tester explain activity audit log policy tokens credentials" },
    { id: "integrations", label: "Integrations", icon: "plug", keywords: "mcp servers api" },
    { id: "costs", label: "Agent tools and costs", icon: "money", keywords: "cost limit budget spend tokens dollars price" },
    { id: "plugins", label: "Plugins", icon: "extensions", keywords: "extensions" },
  ] },
  { group: "This device", items: [
    { id: "device", label: "Device and security", icon: "laptop", keywords: "start login lock touch id sleep screen access" },
    { id: "helper", label: "Helper model", icon: "machine-learning-model", keywords: "local model ai download offline borrow cloud repair" },
    { id: "about", label: "About", icon: "information", keywords: "version update updates check restart reload build channel" },
  ] },
];

/** Older addresses still land on the section that took their place. */
const MOVED: Record<string, SettingsSection> = { general: "profile", security: "device", setup: "upkeep", personas: "workspaces" };

/**
 * The names two sections take when Settings is rebuilt (plan 17): Workspace, which holds today's
 * Workspaces and Upkeep, and Agent tools and costs. Links written to the new names land on
 * today's sections until then.
 */
export type ForwardSection = "workspace" | "agent-tools";
const FORWARD: Record<ForwardSection, SettingsSection> = { workspace: "workspaces", "agent-tools": "costs" };

/** A part of a section with a page of its own. Upkeep's will sit under Workspace. */
export type SettingsDetails = "upkeep";
export const settingsDetails = (d: unknown): SettingsDetails | undefined => (d === "upkeep" ? "upkeep" : undefined);

const SECTION_IDS = new Set<string>(SETTINGS_SECTIONS.flatMap((g) => g.items.map((i) => i.id)));

/**
 * The section an address names: its id, an older name, or one of the names to come. Workspace's
 * `details=upkeep` is today's Upkeep section. Nothing for a name Settings never had, and for the
 * section that is a place now (`settingsPlace`).
 */
export function settingsSection(s: unknown, details?: unknown): SettingsSection | undefined {
  const other: Record<string, SettingsSection> = { ...MOVED, ...FORWARD };
  const section = typeof s !== "string" ? undefined : SECTION_IDS.has(s) ? (s as SettingsSection) : Object.hasOwn(other, s) ? other[s] : undefined;
  if (settingsDetails(details) === "upkeep" && (section === undefined || section === "workspaces" || section === "upkeep")) return "upkeep";
  return section;
}
export const isSettingsSection = (s: unknown): s is SettingsSection => typeof s === "string" && SECTION_IDS.has(s);

/** The section that became a place, by every name it had as a section, and where it lives now. */
const PLACES: Record<string, "/agents"> = { apps: "/agents", agents: "/agents" };
export const settingsPlace = (s: unknown): "/agents" | undefined => (typeof s === "string" && Object.hasOwn(PLACES, s) ? PLACES[s] : undefined);
