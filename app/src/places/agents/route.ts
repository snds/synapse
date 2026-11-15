// Agents (agent apps): `/agents` with the app open. Two older addresses land here: `/apps`, and
// Settings' section (places/settings/route.ts).
import { carried, layers, str, type Layers, type Moved, type Raw } from "../../shared/search-params.ts";

export const PATH = "/agents";
/** Where agent apps lived before Settings held them (F4); it still lands here. */
export const OLD_PATH = "/apps";

export type Search = { app?: string } & Layers;

export const validateSearch = (s: Raw): Search => ({ app: str(s.app), ...layers(s) });

/** `/apps?app=` goes to `/agents?app=`. */
export const moved = (s: Raw): Moved => ({ to: PATH, search: carried({ app: str(s.app) }) });
