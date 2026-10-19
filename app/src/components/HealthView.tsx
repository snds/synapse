import { useQuery } from "@tanstack/react-query";
import { Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, Tabs, TabsList, TabsTrigger, ToggleGroup, ToggleGroupItem, type IconName, cn } from "@unicron/ui";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { IssueDetails, ProposalDetails } from "@/components/Inspector";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { SEVERITIES, SeverityBadge } from "@/components/Status";
import { historyQuery, issuePlace, overviewQuery, proposalsQuery, severityCounts, type Run } from "@/lib/engine";
import type { Severity } from "@/mock/data";

/**
 * Critical and high issues over the last runs, oldest to newest, as a small line. The same
 * numbers are in its label, so it never rests on the picture alone.
 */
function Trend({ runs }: { runs: Run[] }) {
  const points = [...runs].reverse().map((r) => r.critical + r.high);
  if (points.length < 2) return null;
  const max = Math.max(...points, 1);
  const w = 120, h = 24;
  const xy = points.map((v, i) => `${((i / (points.length - 1)) * w).toFixed(1)},${(h - (v / max) * (h - 2) - 1).toFixed(1)}`);
  const label = `Critical and high issues over the last ${points.length} runs: from ${points[0]} to ${points[points.length - 1]}`;
  return (
    <span className="flex items-center gap-2 text-xs text-muted-foreground" title={label}>
      <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} role="img" aria-label={label} className="text-warning-text">
        <polyline points={xy.join(" ")} fill="none" stroke="currentColor" strokeWidth="1.5" />
      </svg>
      <span aria-hidden className="tabular-nums">{points[points.length - 1]}</span>
    </span>
  );
}

/** Proposals: waiting ones first, then what was applied, undone or rejected. */
function Fixes({ selected, onSelect }: { selected?: string; onSelect: (id: string) => void }) {
  const proposals = useQuery(proposalsQuery);
  const order = { proposed: 0, applied: 1, undone: 2, dismissed: 3 };
  const list = [...(proposals.data ?? [])].sort((a, b) => order[a.state] - order[b.state] || b.id.localeCompare(a.id));
  if (proposals.isPending) return <Notice icon="hourglass_top" title="Reading the proposals…" />;
  if (list.length === 0)
    return (
      <Notice icon="check_circle" title="No fixes waiting">
        <EmptyDescription>When a changed file has a mechanical fix, it appears here as a diff to accept or reject.</EmptyDescription>
      </Notice>
    );
  return (
    <ul className="min-h-0 flex-1 divide-y overflow-y-auto" aria-label="Fixes">
      {list.map((p) => (
        <li key={p.id}>
          <button
            type="button"
            aria-current={selected === p.id ? "true" : undefined}
            onClick={() => onSelect(p.id)}
            className={cn(
              "grid w-full grid-cols-[96px_minmax(0,1fr)] items-center gap-3 px-6 py-3 text-left outline-none focus-visible:bg-accent",
              selected === p.id ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
            )}
          >
            <span className="text-xs font-medium capitalize">{p.state === "proposed" ? "Waiting" : p.state}</span>
            <span className="min-w-0">
              <span className="block truncate text-sm font-medium">{p.title}</span>
              <span className="block truncate font-mono text-[11px] text-muted-foreground">{p.files.join(", ")}</span>
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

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
  const { issue, severity, tab, fix } = useSearch({ from: "/health" });
  const navigate = useNavigate({ from: "/health" });
  const overview = useQuery(overviewQuery);
  const history = useQuery(historyQuery);
  const proposals = useQuery(proposalsQuery);
  const all = overview.data?.issues ?? [];
  const rows = all.filter((i) => !severity || i.severity === severity);
  // Nothing is selected until you pick a row: the sheet opens with the selection (F1).
  const selected = all.find((i) => i.id === issue);
  const counts = severityCounts(all);
  const waiting = (proposals.data ?? []).filter((p) => p.state === "proposed");
  const fixes = tab === "fixes";
  const chosenFix = (proposals.data ?? []).find((p) => p.id === fix);

  return (
    <Page place="health">
      {fixes ? (
        <ProposalDetails proposal={chosenFix} onClose={() => navigate({ search: (prev) => ({ ...prev, fix: undefined }), replace: true })} />
      ) : (
        <IssueDetails issue={selected} onClose={() => navigate({ search: (prev) => ({ ...prev, issue: undefined }), replace: true })} />
      )}
      <PaneBar className="items-stretch gap-3 px-6">
        <Tabs
          value={fixes ? "fixes" : "issues"}
          onValueChange={(v) => navigate({ search: (prev) => ({ ...prev, tab: v === "fixes" ? "fixes" : undefined }), replace: true })}
        >
          <TabsList variant="line" size="fill">
            <TabsTrigger value="issues">
              Issues <span className="tabular-nums">{all.length}</span>
            </TabsTrigger>
            <TabsTrigger value="fixes">
              Waiting fixes <span className="tabular-nums">{waiting.length}</span>
            </TabsTrigger>
          </TabsList>
        </Tabs>
        <div className="flex-1" />
        <div className="self-center">
          <Trend runs={history.data ?? []} />
        </div>
      </PaneBar>
      {fixes ? (
        <Fixes selected={chosenFix?.id} onSelect={(id) => navigate({ search: (prev) => ({ ...prev, fix: id }), replace: true })} />
      ) : (
      <>
      <PaneBar className="h-auto min-h-12 flex-wrap gap-1.5 px-6 py-1.5">
        {/* One filter at a time; pressing the active one again clears it back to all. */}
        <ToggleGroup
          variant="outline"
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
            <ToggleGroupItem key={s} value={s}>
              {s[0].toUpperCase() + s.slice(1)}
              <span className="tabular-nums">{s === "all" ? all.length : counts[s]}</span>
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <div className="flex-1" />
        {overview.data?.source === "sample" && <SampleTag />}
      </PaneBar>

      {overview.isPending ? (
        <Notice icon="hourglass_top" title="Reading the workspace…" />
      ) : overview.isError ? (
        <Notice icon="error" title="Couldn't read the workspace">
          <EmptyDescription>{String(overview.error)}</EmptyDescription>
          <Button variant="outline" onClick={() => overview.refetch()}>Try again</Button>
        </Notice>
      ) : rows.length === 0 ? (
        <Notice icon="check_circle" title={severity ? `No ${severity} issues` : "No issues"}>
          <EmptyDescription>The index found nothing at this level.</EmptyDescription>
        </Notice>
      ) : (
        <ul className="min-h-0 flex-1 divide-y overflow-y-auto" aria-label="Issues">
          {rows.map((i) => (
            <li key={i.id}>
              <button
                type="button"
                aria-current={selected?.id === i.id ? "true" : undefined}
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
      </>
      )}
    </Page>
  );
}
