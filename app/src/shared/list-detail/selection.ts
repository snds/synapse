// What is open, kept in the address (D107; the briefs' Y-03): the selected item of a list, a peek
// over the place, and focus. Each is one parameter, so a reload or a link lands on the same view.
//
// Plain functions over an address's parameters. No React, so `npm test` runs them directly;
// useAddressSelection.ts and the peek's hooks turn them into navigation.
import { formatPeek, parsePeek, type Peek } from "../search-params.ts";

export type Params = Record<string, unknown>;

/**
 * The address with `key` naming `id`, or cleared when there is none. `drops` are the parameters
 * that belonged to the old selection (the item a link ringed inside it), which go with it.
 */
export function withSelection(search: Params, key: string, id: string | undefined, drops: readonly string[] = []): Params {
  const next: Params = { ...search };
  if (search[key] !== id) for (const d of drops) delete next[d];
  if (id === undefined || id === "") delete next[key];
  else next[key] = id;
  return next;
}

/** The address with a peek open over the place, or with none. Everything else stays: the peek lies over it. */
export function withPeek(search: Params, peek: Peek | null): Params {
  const next: Params = { ...search };
  if (peek) next.peek = formatPeek(peek.kind, peek.id);
  else delete next.peek;
  return next;
}

/** The address with focus on (the list hidden; `focus=1` in a link, which the router writes back as `focus=true`) or off. An address never carries "off". */
export function withFocus(search: Params, on: boolean): Params {
  const next: Params = { ...search };
  if (on) next.focus = true;
  else delete next.focus;
  return next;
}

/**
 * The peeks behind the one on show, oldest first: what a peek's back button returns to. A peek
 * opened from another joins the trail; the one before the last is a step back; none clears it.
 */
export function nextPeekTrail(trail: readonly string[], peek: string | undefined): string[] {
  if (!peek || !parsePeek(peek)) return [];
  if (trail[trail.length - 1] === peek) return [...trail];
  if (trail.length > 1 && trail[trail.length - 2] === peek) return trail.slice(0, -1);
  return [...trail, peek];
}

/** The peek a back button returns to, or null when this one was opened from the page. */
export const peekBehind = (trail: readonly string[]): string | null => (trail.length > 1 ? trail[trail.length - 2] : null);

/**
 * Whether a list should choose its first row by itself (4.0, "Nothing chosen"): only where the
 * list puts what needs you first, only beside the detail (never on a pushed screen, where it
 * would cover the list), and only when the address names nothing.
 */
export function choosesFirst(input: { needsFirst: boolean; split: boolean; selected: string | undefined; first: string | undefined }): string | undefined {
  if (!input.needsFirst || !input.split || input.selected) return undefined;
  return input.first;
}
