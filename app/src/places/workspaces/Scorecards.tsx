// Scorecards (Stage 3 item 7): every write's scorecard, newest first, each beside the failed-gate
// count of its source's write before it. A row opens its import. They were a view of Checks
// ("Create and import") until 2026-11; they belong with the imports that made them (the briefs'
// Y-23), so they are a section of Imports now, and the old address lands here.
import { useQuery } from "@tanstack/react-query";
import { Badge, Banner, ListRow, SectionHeader, Skeleton } from "@unicron/ui";
import { importScoresQuery } from "@/lib/engine";
import { withTrend } from "@/lib/imports";
import { counted } from "@/lib/remedy";
import { hrefTo } from "@/shell/nav";
import { ClockTime } from "@/shared/ClockTime";

/** How a write's failed gates compare with the write before it from the same source. */
function change(failed: number, before: number | undefined): string | undefined {
  if (before === undefined) return undefined;
  const fewer = before - failed;
  return fewer > 0 ? `${fewer} fewer failing than before` : fewer < 0 ? `${-fewer} more failing than before` : "no change from before";
}

export function Scorecards() {
  const scores = useQuery(importScoresQuery);
  const rows = withTrend(scores.data ?? []);
  // Nothing written yet: no section, as an import that hasn't reached its last step shows none.
  if (!scores.isPending && !scores.isError && rows.length === 0) return null;
  return (
    <section data-item="scorecards" aria-label="Scorecards" className="flex flex-col gap-3 pb-8">
      <SectionHeader title="Scorecards" count={scores.data ? rows.length : undefined} />
      <p className="type-caption text-text-label">Each workspace an import writes is scored against its source: coverage, edges, checks, routing, cost and repeatability.</p>
      {scores.isPending ? (
        <div className="flex flex-col gap-5" aria-busy aria-label="Reading the scorecards">
          <Skeleton variant="row" />
          <Skeleton variant="row" />
        </div>
      ) : scores.isError ? (
        <Banner tone="critical" title="Couldn't read the scorecards" body={scores.error instanceof Error ? scores.error.message : String(scores.error)} />
      ) : (
        <ul aria-label="Scorecards" className="flex flex-col">
          {rows.map((r) => {
            const failed = r.failed.length;
            const facts = [failed ? `Fails ${r.failed.join(", ")}` : `${counted(r.passed, "gate")} pass`, r.tracked > 0 && `${r.tracked} tracked`, change(failed, r.before)].filter(Boolean);
            return (
              <ListRow
                key={`${r.import} ${r.at}`}
                render={<li />}
                href={hrefTo("/import", { id: r.import })}
                title={r.name}
                meta={r.output}
                metaStyle="plain"
                detail={facts.join(". ")}
                status={<ClockTime at={r.at} />}
                badge={failed ? <Badge tone="critical">{`${failed} failed`}</Badge> : <Badge tone="success">All pass</Badge>}
              />
            );
          })}
        </ul>
      )}
    </section>
  );
}
