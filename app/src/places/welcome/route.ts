// First run: `/welcome`, a full screen outside the shell ("Connect your agents.", Y-35). This
// place also holds the address with no place (`/$place`): a name the app doesn't know, or a place
// without a screen of its own.
import type { Raw } from "../../shared/search-params.ts";

export const PATH = "/welcome";
/** Any one-word address no other place takes. */
export const NOWHERE_PATH = "/$place";

export type Search = Record<string, never>;

export const validateSearch = (_s: Raw): Search => ({});
