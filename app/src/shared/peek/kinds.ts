// A kind of thing a peek can show. Each place declares its own in `places/<place>/peek.tsx`
// (default export: a list of these), and the registry finds every such file by itself, so a lane
// adds a kind without touching shared code.
import type { ComponentType } from "react";

export type PeekKind = {
  /** The word in the address: `peek=<kind>:<id>`. One lowercase word. */
  kind: string;
  /** The kind in words, the peek's overline ("Check", "Tool run"). */
  label: string;
  /** The section the item belongs to ("Checks"), for "Open in Checks". */
  section: string;
  /** The item's own address: where "Open in …" and Copy link point. */
  to: (id: string) => { to: string; search: Record<string, string> };
  /**
   * What the peek shows. It draws a `Peek` (shared/peek), or content that still opens in a
   * `DetailSheet`, which stands in the peek by itself.
   */
  Body: ComponentType<{ id: string }>;
};

export const definePeeks = (kinds: PeekKind[]): PeekKind[] => kinds;
