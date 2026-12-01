// Projects: `/projects` with the project open. `item` is a baton field (`next-action`) or a
// status-page item (`test-c8`) a link lands on (D107). `resume` opens the Resume dialog for the
// project (the command menu's ⌘↵), then clears itself. `tab` is the project's view: Brains (no
// parameter), Files or History (canvas v66).
import { flag, layers, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/projects";

export const TABS = ["files", "history"] as const;
export type Tab = (typeof TABS)[number];

export type Search = { project?: string; resume?: true; item?: string; tab?: Tab } & Layers;

const tabOf = (v: unknown): Tab | undefined => (TABS as readonly unknown[]).includes(v) ? (v as Tab) : undefined;

export const validateSearch = (s: Raw): Search => ({ project: str(s.project), resume: flag(s.resume), item: str(s.item), tab: tabOf(s.tab), ...layers(s) });
