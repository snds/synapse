/**
 * A stored preference in the words the screen uses (cross-app decisions §5): the themes by name
 * (System, Stone, Graphite; light and dark only in a tooltip), a language or a region by its display
 * name, and a scope as "Only for {persona}" or "Only on this device", never a machine id.
 * Settings' rows and the preferences question both read these, so one setting reads one way.
 */
import { languageName } from "./region.ts";
import { SURFACE_LABEL, type PrefEntry, type Scope } from "./prefs.ts";

/** The theme choices' names. The stored values stay `system`, `light` and `dark`. */
export const THEME_WORDS: Record<string, string> = { system: "System", light: "Stone", dark: "Graphite" };

/**
 * A persona's colour by its swatch's own name (Synapse 11). The stored values stay `blue`, `green`,
 * `amber`, `violet` and `rose`; each is drawn with a Unicron swatch (app-extension.css), and the
 * menu names the swatch: blue 09, green 05, orange 02, violet 10, plum 11.
 */
export const PERSONA_COLOR_WORDS: Record<string, string> = { blue: "Blue", green: "Green", amber: "Orange", violet: "Violet", rose: "Plum" };

/** Keys whose value is a language or locale tag. */
const TAGS = new Set(["region.language", "region.formats"]);

/** A setting's value as words. */
export function valueWords(key: string, value: unknown): string {
  if (typeof value === "boolean") return value ? "On" : "Off";
  if (key === "appearance.theme" && typeof value === "string") return THEME_WORDS[value] ?? value;
  if (TAGS.has(key) && typeof value === "string") return languageName(value);
  if (typeof value === "string") return value;
  return JSON.stringify(value);
}

/** Who a scope's ids name, as the screen knows them. */
export type ScopeNames = { persona?: (id: string) => string | undefined; device?: string };

/** Where a setting applies, as a short phrase: "Everywhere", "Only for Work", "Only on this device". */
export function scopeWords(s: Scope, names: ScopeNames = {}): string {
  switch (s.kind) {
    case "everywhere":
      return "Everywhere";
    case "persona": {
      const name = names.persona?.(s.id);
      return name ? `Only for ${name}` : "Only for one persona";
    }
    case "device":
      return s.id === names.device ? "Only on this device" : "Only on another device";
    case "surface":
      return `Only in ${SURFACE_LABEL[s.id].replace(/^The /, "the ")}`;
  }
}

/** An entry's value and scope, together. */
export const entryWords = (e: PrefEntry, names: ScopeNames = {}) => ({ value: valueWords(e.key, e.value), where: scopeWords(e.scope, names) });
