import { useQuery } from "@tanstack/react-query";
import { Empty, EmptyHeader, EmptyMedia, EmptyTitle, Icon, cn } from "@unicron/ui";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { changedOn, ProjectInspector } from "@/components/Inspector";
import { Page, SampleTag } from "@/components/Page";
import { projectsQuery, SOURCE } from "@/lib/engine";

/** Days after which a baton counts as stale. */
const STALE_DAYS = 14;

/**
 * Projects: a board of batons (D57). Each card shows the focus, the next action, open decisions and
 * what it's blocked on, straight from the project's Live handoff.
 */
export function ProjectsView() {
  const { project } = useSearch({ from: "/projects" });
  const navigate = useNavigate({ from: "/projects" });
  const batons = useQuery(projectsQuery);
  const list = batons.data ?? [];
  const selected = list.find((p) => p.path === project) ?? list[0];
  const now = Date.now() / 1000;
  return (
    <Page place="projects" inspectorLabel="Project" inspector={selected && <ProjectInspector project={selected} />}>
      <div className="flex items-center gap-2 border-b px-6 py-2.5 text-xs text-muted-foreground">
        <span className="tabular-nums">{list.length}</span> batons, newest first
        <div className="flex-1" />
        {SOURCE === "sample" && <SampleTag />}
      </div>
      {list.length === 0 ? (
        <Empty>
          <EmptyHeader>
            <EmptyMedia variant="icon"><Icon name={batons.isPending ? "hourglass_top" : "view_kanban"} /></EmptyMedia>
            <EmptyTitle>{batons.isPending ? "Reading the batons…" : "No baton found in this workspace"}</EmptyTitle>
          </EmptyHeader>
        </Empty>
      ) : (
        <ul className="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3 p-6" aria-label="Projects">
          {list.map((p) => {
            const stale = now - p.modified > STALE_DAYS * 86400;
            return (
              <li key={p.path}>
                <button
                  type="button"
                  aria-current={selected?.path === p.path ? "true" : undefined}
                  onClick={() => navigate({ search: { project: p.path }, replace: true })}
                  className={cn(
                    "flex h-full w-full flex-col gap-2 rounded-lg border bg-card p-4 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    selected?.path === p.path ? "border-primary" : "hover:bg-muted/60",
                  )}
                >
                  <span className="flex items-center gap-2">
                    <span className="flex-1 truncate text-sm font-semibold">{p.title}</span>
                    <span className={cn("text-xs tabular-nums", stale ? "text-warning-text" : "text-muted-foreground")}>
                      {stale && <span className="sr-only">Stale: </span>}
                      {changedOn(p.modified)}
                    </span>
                  </span>
                  {p.fields.current_focus && <span className="line-clamp-2 text-xs text-muted-foreground">{p.fields.current_focus}</span>}
                  {p.fields.next_action && (
                    <span className="line-clamp-3 text-sm">
                      <span className="font-medium">Next: </span>
                      {p.fields.next_action}
                    </span>
                  )}
                  {stale && (
                    <span className="flex items-center gap-1 text-xs text-warning-text">
                      <Icon name="schedule" /> Not updated for {STALE_DAYS}+ days
                    </span>
                  )}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </Page>
  );
}
