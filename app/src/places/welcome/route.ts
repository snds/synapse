// First run: `/welcome`, a full screen outside the shell. Until it is built the address goes to
// the Overview. This place also holds the address with no place (`/$place`): a name the app
// doesn't know, or a place without a screen of its own.
import type { Moved, Raw } from "../../shared/search-params.ts";

export const PATH = "/welcome";
/** Any one-word address no other place takes. */
export const NOWHERE_PATH = "/$place";

export type Search = Record<string, never>;

export const validateSearch = (_s: Raw): Search => ({});

/** Where `/welcome` goes while first run isn't built: the Overview, with nothing carried. */
export const moved = (): Moved => ({ to: "/", search: {} });
