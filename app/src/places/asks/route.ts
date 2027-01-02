// Agents ask: `/asks?ask=<kind>:<id>`. It sits under the Overview, whose one row opens it.
import { layers, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/asks";

export type Search = { ask?: string } & Layers;

export const validateSearch = (s: Raw): Search => ({ ask: str(s.ask), ...layers(s) });
