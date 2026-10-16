import { useQuery } from "@tanstack/react-query";
import { Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, ToggleGroup, ToggleGroupItem, type IconName, cn } from "@unicron/ui";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { IssueInspector } from "@/components/Inspector";
import { Page, SampleTag } from "@/components/Page";
import { SEVERITIES, SeverityBadge } from "@/components/Status";
import { issuePlace, overviewQuery, severityCounts } from "@/lib/engine";
import type { Severity } from "@/mock/data";

function Notice({ icon, title, children }: { icon: IconName; title: string; children?: React.ReactNode }) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <Icon name={icon} />
        </EmptyMedia>
        <EmptyTitle>{title}</EmptyTitle>
        {children}
      </EmptyHeader>
    </Empty>
  );
}

/**
 * One issue list for the whole workspace (D84). Each row names the check that found it and where.
 * The issues come from the built-in checks (`sy-check`). Before migration, rules that only
 * model v1 has are one grouped item each (D88).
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
      <div className="flex flex-wrap items-center gap-1.5 border-b px-6 py-2.5">
        {/* One filter at a time; pressing the active one again clears it back to all. */}
        <ToggleGroup
          variant="outline"
          size="sm"
          aria-label="Filter by severity"
          value={[severity ?? "all"]}
          onValueChange={(v: string[]) => {
            const next = v.find((x) => x !== (severity ?? "all")) ?? "all";
            navigate({ search: (prev) => ({ ...prev, severity: next === "all" ? undefined : (next as Severity) }), replace: true });
          }}
        >
          {(["all", ...SEVERITIES] as const).map((s) => (
            // Pressed uses the primary fill: Unicron's muted fill is about 1.1:1 against the background,
            // under the 3:1 a state needs (WCAG 1.4.11). Proposed upstream as a toggle fix.
            <ToggleGroupItem key={s} value={s} className="capitalize data-pressed:bg-primary data-pressed:text-primary-foreground">
              {s}
              <span className="tabular-nums opacity-75">{s === "all" ? all.length : counts[s]}</span>
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <div className="flex-1" />
        {overview.data?.source === "sample" && <SampleTag />}
      </div>

      {overview.isPending ? (
        <Notice icon="hourglass_top" title="Reading the workspace…" />
      ) : overview.isError ? (
        <Notice icon="error" title="Couldn't read the workspace">
          <EmptyDescription>{String(overview.error)}</EmptyDescription>
          <Button size="sm" variant="outline" onClick={() => overview.refetch()}>Try again</Button>
        </Notice>
      ) : rows.length === 0 ? (
        <Notice icon="check_circle" title={severity ? `No ${severity} issues` : "No issues"}>
          <EmptyDescription>The index found nothing at this level.</EmptyDescription>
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
                  <span className="block truncate text-sm font-medium">{i.summary}</span>
                  <span className="block truncate font-mono text-[11px] text-muted-foreground">
                    {i.check} · {issuePlace(i)}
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
