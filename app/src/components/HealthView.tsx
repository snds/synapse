import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { Button } from "@/components/ui/button";
import { Icon } from "@/components/ui/icon";
import { cn } from "@/lib/utils";
import { IssueInspector } from "@/components/Inspector";
import { Page, SampleTag } from "@/components/Page";
import { SEVERITIES, SeverityBadge } from "@/components/Status";
import { overviewQuery, severityCounts } from "@/lib/engine";

function Notice({ icon, children }: { icon: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-2 p-6 text-center">
      <Icon name={icon} size={36} weight={300} className="text-muted-foreground" />
      {children}
    </div>
  );
}

/**
 * One issue list for the whole workspace (D84). Each row names the check that found it and where.
 * Today the index finds two kinds: frontmatter no YAML reader accepts, and separate projects
 * inside the workspace (D86). The checks engine (Stage 1) adds the rest.
 */
export function HealthView() {
  const { issue, severity } = useSearch({ from: "/health" });
  const navigate = useNavigate({ from: "/health" });
  const overview = useQuery(overviewQuery);
  const all = overview.data?.issues ?? [];
  const rows = all.filter((i) => !severity || i.severity === severity);
  const selected = all.find((i) => i.id === issue) ?? rows[0];
  const counts = severityCounts(all);

  return (
    <Page place="health" inspectorLabel="Issue" inspector={selected && <IssueInspector issue={selected} />}>
      <div className="flex flex-wrap items-center gap-1.5 border-b px-6 py-2.5" role="toolbar" aria-label="Filter by severity">
        {([undefined, ...SEVERITIES] as const).map((s) => (
          <button
            key={s ?? "all"}
            type="button"
            aria-pressed={severity === s}
            onClick={() => navigate({ search: (prev) => ({ ...prev, severity: s }), replace: true })}
            className={cn(
              "flex h-7 items-center gap-1.5 rounded-full border px-3 text-xs capitalize outline-none focus-visible:ring-2 focus-visible:ring-ring",
              severity === s ? "border-transparent bg-primary text-primary-foreground" : "hover:bg-muted",
            )}
          >
            {s ?? "all"}
            <span className="tabular-nums opacity-75">{s ? counts[s] : all.length}</span>
          </button>
        ))}
        <div className="flex-1" />
        {overview.data?.source === "sample" && <SampleTag />}
      </div>

      {overview.isPending ? (
        <Notice icon="hourglass_top"><p className="text-sm text-muted-foreground">Reading the workspace…</p></Notice>
      ) : overview.isError ? (
        <Notice icon="error">
          <p className="text-sm font-medium">Couldn't read the workspace</p>
          <p className="max-w-md text-xs text-muted-foreground">{String(overview.error)}</p>
          <Button size="sm" variant="outline" onClick={() => overview.refetch()}>Try again</Button>
        </Notice>
      ) : rows.length === 0 ? (
        <Notice icon="check_circle">
          <p className="text-sm font-medium">{severity ? `No ${severity} issues` : "No issues"}</p>
          <p className="text-xs text-muted-foreground">The index found nothing at this level.</p>
        </Notice>
      ) : (
        <ul className="min-h-0 flex-1 divide-y overflow-y-auto" role="listbox" aria-label="Issues">
          {rows.map((i) => (
            <li key={i.id} role="option" aria-selected={selected?.id === i.id}>
              <button
                type="button"
                onClick={() => navigate({ search: (prev) => ({ ...prev, issue: i.id }), replace: true })}
                className={cn(
                  "grid w-full grid-cols-[96px_minmax(0,1fr)] items-center gap-3 px-6 py-3 text-left outline-none focus-visible:bg-accent",
                  selected?.id === i.id ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
                )}
              >
                <SeverityBadge severity={i.severity} />
                <span className="min-w-0">
                  <span className="block truncate text-sm font-medium">{i.title}</span>
                  <span className="block truncate font-mono text-[11px] text-muted-foreground">
                    {i.check} · {i.path}
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Page>
  );
}
