// Sources: `/sources` (Stage L item L2.9, D247; SY-20 to SY-25). `tab` is the view: the list of
// sources (no `tab`), the order of preference, the overlaps, or the listener's inbox. `source` opens
// one source's page (SY-22); `connect` opens the connect dialog over the list (SY-21). The
// listener's notification links to `sy-app://sources?tab=listener`.
import { flag, layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";
import { INBOX_SHOWS, ORDER_KINDS, SHOWS, type InboxShow, type OrderKind, type Show } from "../../lib/sources.ts";

export const PATH = "/sources";

export const TABS = ["sources", "order", "overlaps", "listener"] as const;
export type Tab = (typeof TABS)[number];

export type Search = {
  tab?: Exclude<Tab, "sources">;
  /** One source's page, by its id. */
  source?: string;
  /** The list's filter. */
  show?: Show;
  /** The order's kind; skills when none. */
  kind?: OrderKind;
  /** One overlap, by its id; the first open one when none. */
  overlap?: string;
  /** One inbox entry, by its id. */
  entry?: string;
  /** The inbox's filter. */
  inbox?: InboxShow;
  /** The connect dialog is open. */
  connect?: true;
} & Layers;

export function validateSearch(s: Raw): Search {
  const tab = oneOf(s.tab, TABS);
  return {
    tab: tab === "sources" ? undefined : tab,
    source: str(s.source),
    show: oneOf(s.show, SHOWS),
    kind: oneOf(s.kind, ORDER_KINDS),
    overlap: str(s.overlap),
    entry: str(s.entry),
    inbox: oneOf(s.inbox, INBOX_SHOWS),
    connect: flag(s.connect),
    ...layers(s),
  };
}
