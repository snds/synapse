// Devices: `/devices`. Its views: the device list with removal (SY-70, item L5.18) by default,
// pairing a phone (`?view=pair`, SY-73, L5.13) and the recovery kit (`?view=recovery`, SY-74,
// L5.15). Sync (SY-71) joins it with L5.19.
import { layers, oneOf, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/devices";

export const VIEWS = ["pair", "recovery"] as const;

/** No view named: the device list (SY-70). */
export type View = (typeof VIEWS)[number];

export type Search = { view?: View } & Layers;

export const validateSearch = (s: Raw): Search => ({ view: oneOf(s.view, VIEWS), ...layers(s) });
