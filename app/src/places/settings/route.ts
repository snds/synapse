// Settings: `/settings` with the section open and, inside a section, its own tab (Identities,
// Rules or Activity in Identities & access). Two sections became places in 2026-11, and their
// addresses land there: Personas (`/personas`) and Agent apps (`/agents`, with the app open).
import { settingsDetails, settingsPlace, settingsSection, type ForwardSection, type SettingsDetails, type SettingsSection } from "../../lib/settings.ts";
import { carried, layers, str, type Layers, type Moved, type Raw } from "../../shared/search-params.ts";

export const PATH = "/settings";

export type Search = { section?: SettingsSection; tab?: string; details?: SettingsDetails } & Layers;

/** What a link may say: a section by its id today, or by the name it takes when Settings is rebuilt. */
export type LinkSearch = Omit<Search, "section"> & { section?: SettingsSection | ForwardSection };

export const validateSearch = (s: Raw): Search => ({
  // An older section's name (general, setup) still lands on the one that replaced it.
  section: settingsSection(s.section, s.details),
  tab: str(s.tab),
  details: settingsDetails(s.details),
  ...layers(s),
});

/** Where an address for a section that is now a place goes, with the agent app it had open; null for the rest. */
export function moved(s: Raw): Moved | null {
  const to = settingsPlace(s.section);
  if (!to) return null;
  return { to, search: to === "/agents" ? carried({ app: str(s.app) }) : {} };
}
