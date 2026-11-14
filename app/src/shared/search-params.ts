// What every place's address shares (plan 17, section 7; the briefs' Y-03): the readers each
// place's `route.ts` builds its own parameters from, and the two layers any place can show over
// itself: a peek (`peek=<kind>:<id>`) and focus (`focus=1`).
//
// No imports and no React, so `npm test` runs it and each route's test directly.

/** An address's parameters as the router parsed them, before a place has checked them. */
export type Raw = Record<string, unknown>;

/** A text parameter as it was written, or nothing. */
export const str = (v: unknown): string | undefined => (typeof v === "string" ? v : undefined);

/**
 * Words a person typed, such as a search. The router reads `q=42` as a number and `q=true` as a
 * yes, so those come back as the words they were.
 */
export const text = (v: unknown): string | undefined =>
  typeof v === "string" ? v : typeof v === "number" || typeof v === "boolean" ? String(v) : undefined;

/** A switch that is on (`true`, `"true"` or `1`), or nothing: an address never carries "off". */
export const flag = (v: unknown): true | undefined => (v === true || v === "true" || v === 1 || v === "1" ? true : undefined);

/** One of a fixed set of words, or nothing. */
export const oneOf = <T extends string>(v: unknown, allowed: readonly T[]): T | undefined =>
  typeof v === "string" && (allowed as readonly string[]).includes(v) ? (v as T) : undefined;

/** An item of another section, open over the place you're in (Y-03, rule 4). */
export type Peek = { kind: string; id: string };

/** A peek's kind: a lowercase word, so each place can add its own (`check`, `fixrun`, `load-set`). */
const KIND = /^[a-z][a-z0-9-]*$/;

/** `check:links.resolve:a.md` as a kind and an id (the id may hold colons), or null when it isn't one. */
export function parsePeek(v: unknown): Peek | null {
  if (typeof v !== "string") return null;
  const at = v.indexOf(":");
  if (at <= 0) return null;
  const kind = v.slice(0, at);
  const id = v.slice(at + 1);
  return KIND.test(kind) && id !== "" ? { kind, id } : null;
}

/** A peek as the address writes it. Throws on a kind the parser would refuse, so a typo fails where it's made. */
export function formatPeek(kind: string, id: string): string {
  if (!KIND.test(kind)) throw new Error(`a peek's kind is a lowercase word, not "${kind}"`);
  if (id === "") throw new Error("a peek needs the id of what it shows");
  return `${kind}:${id}`;
}

/** The `peek` parameter, kept only when it reads as `<kind>:<id>`. */
export const peekParam = (v: unknown): string | undefined => (parsePeek(v) ? (v as string) : undefined);

/** The layers every place inside the shell can show: a peek over it, and focus (the list hidden). */
export type Layers = { peek?: string; focus?: true };

/** Reads `peek` and `focus` from an address. */
export const layers = (s: Raw): Layers => ({ peek: peekParam(s.peek), focus: flag(s.focus) });

/** Where an old or early address lands instead: the path, and the parameters carried over. */
export type Moved = { to: string; search: Record<string, string | boolean | undefined> };

/** An address's parameters as a link may write them: every value a string, a switch `true`. */
export const carried = (search: Record<string, string | boolean | undefined>): Record<string, string | boolean> =>
  Object.fromEntries(Object.entries(search).filter(([, v]) => v !== undefined && v !== "")) as Record<string, string | boolean>;
