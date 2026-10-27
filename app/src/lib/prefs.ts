/**
 * Preferences with a scope (D149). Every setting is one list, the same on every device: each entry
 * names its key, where it applies, and its value. A device picks, for each key, the most specific
 * entry that matches it, so settings sync whole and each device and surface still knows which ones
 * are its own. Nothing here is split into "personal" and "work" copies; a persona is one more scope.
 */

/** Where a Synapse runs. A surface can differ from another on the same device (the tray is not the window). */
export type Surface = "desktop" | "tray" | "cli" | "web" | "mobile";

export type Scope =
  | { kind: "everywhere" }
  | { kind: "persona"; id: string }
  | { kind: "device"; id: string }
  | { kind: "surface"; id: Surface };

export type PrefEntry = { key: string; scope: Scope; value: unknown; device?: string; at?: number };

/** Who is reading: this device, this surface, and the persona in focus. */
export type PrefContext = { device: string; surface: Surface; persona: string | null };

/** Most specific first. A device's own choice wins over its surface's, a persona's and everywhere's. */
const ORDER: Scope["kind"][] = ["device", "surface", "persona", "everywhere"];

export const sameScope = (a: Scope, b: Scope) => a.kind === b.kind && ("id" in a ? a.id : "") === ("id" in b ? b.id : "");

function matches(s: Scope, ctx: PrefContext): boolean {
  switch (s.kind) {
    case "everywhere": return true;
    case "device": return s.id === ctx.device;
    case "surface": return s.id === ctx.surface;
    case "persona": return s.id === ctx.persona;
  }
}

export type Resolved<T> = { value: T; from: Scope | null; overrides: PrefEntry[] };

/**
 * The value this context sees for `key`, and where it comes from (null: the default). `overrides`
 * are the entries for the key in other scopes, so a screen can say "Dark on your work laptop".
 */
export function resolve<T>(entries: PrefEntry[], key: string, ctx: PrefContext, fallback: T): Resolved<T> {
  const mine = entries.filter((e) => e.key === key);
  for (const kind of ORDER) {
    const hit = mine.find((e) => e.scope.kind === kind && matches(e.scope, ctx));
    if (hit) return { value: hit.value as T, from: hit.scope, overrides: mine.filter((e) => e !== hit) };
  }
  return { value: fallback, from: null, overrides: mine };
}

/** The entry for exactly this key and scope, if any. */
export function entryAt(entries: PrefEntry[], key: string, scope: Scope): PrefEntry | undefined {
  return entries.find((e) => e.key === key && sameScope(e.scope, scope));
}

/** A new list with one entry set or (value undefined) cleared: the same change the service makes. */
export function putEntry(entries: PrefEntry[], key: string, scope: Scope, value: unknown, device?: string): PrefEntry[] {
  const rest = entries.filter((e) => !(e.key === key && sameScope(e.scope, scope)));
  return value === undefined ? rest : [...rest, { key, scope, value, device, at: Math.floor(Date.now() / 1000) }];
}

/** Names for scopes, in the words the screen uses. `names` turns persona and device ids into labels. */
export function scopeLabel(s: Scope | null, names: { persona?: (id: string) => string; device?: (id: string) => string } = {}): string {
  if (!s) return "Default";
  switch (s.kind) {
    case "everywhere": return "Everywhere";
    case "persona": return names.persona?.(s.id) ?? s.id;
    case "device": return names.device?.(s.id) ?? s.id;
    case "surface": return SURFACE_LABEL[s.id];
  }
}

export const SURFACE_LABEL: Record<Surface, string> = {
  desktop: "The desktop app",
  tray: "The menu bar",
  cli: "The command line",
  web: "The web",
  mobile: "Phones and tablets",
};

/** Which scopes each setting may take. Some only make sense on one device (start at login). */
export type ScopeKinds = Scope["kind"][];
export const ANY_SCOPE: ScopeKinds = ["everywhere", "persona", "device", "surface"];
export const DEVICE_ONLY: ScopeKinds = ["device"];
