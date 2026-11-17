// Devices: `/devices`. Its views: the device list with removal (SY-70, item L5.18) by default,
// pairing a phone (`?view=pair`, SY-73, L5.13) and the recovery kit (`?view=recovery`, SY-74,
// L5.15). Sync and transport (`?view=sync`, SY-71) and the home server (`?view=server`, SY-72)
// join it with L5.19.
import { layers, oneOf, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/devices";

export const VIEWS = ["pair", "recovery", "sync", "server"] as const;

/** No view named: the device list (SY-70). */
export type View = (typeof VIEWS)[number];

export type Search = { view?: View } & Layers;

export const validateSearch = (s: Raw): Search => ({ view: oneOf(s.view, VIEWS), ...layers(s) });
