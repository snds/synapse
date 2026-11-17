// Devices: `/devices`. Its views: pairing a phone (SY-73, item L5.13) and the recovery kit
// (`?view=recovery`, SY-74, L5.15); the device list
// (SY-70) and sync (SY-71) join it with device removal (L5.18).
import { layers, oneOf, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/devices";

export const VIEWS = ["pair", "recovery"] as const;
export type View = (typeof VIEWS)[number];

export type Search = { view?: View } & Layers;

export const validateSearch = (s: Raw): Search => ({ view: oneOf(s.view, VIEWS), ...layers(s) });
