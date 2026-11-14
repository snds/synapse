// Overview (Home today): `/`. Nothing is selected here; a project opens in Projects (F1).
import { layers, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/";

export type Search = Layers;

export const validateSearch = (s: Raw): Search => ({ ...layers(s) });
