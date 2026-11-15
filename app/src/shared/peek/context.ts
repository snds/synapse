// What a peek tells the content drawn in it (the briefs' Y-03, rule 4), and what the page under
// it needs to know. No registry here, so a place can read these without loading every peek.
import { createContext, useContext } from "react";

export type PeekFrame = {
  kind: string;
  id: string;
  /** The kind in words, the peek's overline ("Check"). */
  label: string;
  /** The item's own section ("Checks"), for "Open in Checks". */
  section: string;
  /** The item's own address, as a link the hash router reads. */
  href: string;
  /** The same address in parts, for Copy link. */
  to: string;
  search: Record<string, string>;
  close: () => void;
  /** The way back, when this peek was opened from another. */
  back: (() => void) | null;
};

export const PeekContext = createContext<PeekFrame | null>(null);

/** The peek the content is drawn in, or null on a page. */
export const usePeekFrame = () => useContext(PeekContext);

/** Whether a peek lies over the page, so the detail under it steps back (⌘⇧C answers for the peek). */
export const PeekOpenContext = createContext(false);
