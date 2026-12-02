// Knowledge (the Library today): `/library` with the file open and the heading or anchor a link
// lands on. `view` picks the list, the folders or the memory records; the graph has its own address (places/graph).
import { layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/library";

export const VIEWS = ["list", "folders", "memory"] as const;
export type View = (typeof VIEWS)[number];

export type Search = { file?: string; item?: string; view?: View; folder?: string } & Layers;

export const validateSearch = (s: Raw): Search => ({ file: str(s.file), item: str(s.item), view: oneOf(s.view, VIEWS), folder: str(s.folder), ...layers(s) });
