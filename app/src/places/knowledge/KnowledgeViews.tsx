// Knowledge's views row (Y-12, Y-15): List, Folders, Memory and Graph, the views row under the page head.
// List and Folders are `view` on Knowledge's own address; Graph has its own (`/graph`), so a
// press goes there and back. The row is the same on all three, so the Graph reads as one of
// Knowledge's views, not a place of its own.
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { ViewsRow } from "@/shared/list-detail";

type KnowledgeView = "list" | "folders" | "memory" | "graph";
const VIEWS = [
  { id: "list", label: "List" },
  { id: "folders", label: "Folders" },
  { id: "memory", label: "Memory" },
  { id: "graph", label: "Graph" },
] as const;

export function KnowledgeViews() {
  const navigate = useNavigate();
  const location = useRouterState({ select: (s) => s.location });
  const current: KnowledgeView = location.pathname === "/graph" ? "graph" : (location.search as { view?: string }).view === "folders" ? "folders"
    : (location.search as { view?: string }).view === "memory" ? "memory" : "list";
  const go = (next: KnowledgeView) => {
    if (next === "graph") return void navigate({ to: "/graph" });
    void navigate({ to: "/library", search: next === "list" ? {} : { view: next } });
  };
  return <ViewsRow label="Knowledge's views" param="view" views={VIEWS} value={current} onValueChange={go} />;
}
