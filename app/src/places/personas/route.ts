// Personas: `/personas` with the persona open. Until 2026-11 it was a section of Settings, and
// that address still lands here (places/settings/route.ts).
import { layers, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/personas";

export type Search = { persona?: string } & Layers;

export const validateSearch = (s: Raw): Search => ({ persona: str(s.persona), ...layers(s) });
