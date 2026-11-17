// A draft gathered from local knowledge (Stage L item L1.7, SY-03): `/draft?id=<gathering>`.
// It sits under Knowledge. `topic` and `kind` fill the form when no gathering is open yet.
import { layers, oneOf, str, text, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/draft";

export const KINDS = ["note", "skill"] as const;

export type Search = { id?: string; topic?: string; kind?: (typeof KINDS)[number] } & Layers;

export const validateSearch = (s: Raw): Search => ({ id: str(s.id), topic: text(s.topic), kind: oneOf(s.kind, KINDS), ...layers(s) });
