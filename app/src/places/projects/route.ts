// Projects: `/projects` with the project open. `item` is a baton field (`next-action`) or a
// status-page item (`test-c8`) a link lands on (D107). `resume` opens the Resume dialog for the
// project (the command menu's ⌘↵), then clears itself.
import { flag, layers, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/projects";

export type Search = { project?: string; resume?: true; item?: string } & Layers;

export const validateSearch = (s: Raw): Search => ({ project: str(s.project), resume: flag(s.resume), item: str(s.item), ...layers(s) });
