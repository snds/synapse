// History (the brief's Y-22): one record of what happened in this workspace and who allowed it.
// Your gate overrides, runs of agent fixes, runs of workspace tools and runs of the checks, merged
// by time (shared/activity.ts), newest first under a day heading, beside the one chosen (pushed on
// a phone and at medium width). Chips narrow it to one kind. Nothing new is asked of the service:
// the four lists come from calls that exist.
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameInset, Badge, CodeBlock, FieldRow, FieldRowAction, FieldRowValue, FilterChip, FilterChipGroup, ListRow, SectionHeader, toast, useAppFrame } from "@unicron/ui";
import { useWhen } from "@/components/settings/region-prefs";
import type { Override } from "@/generated/Override";
import type { Run } from "@/generated/Run";
import { type AgentFixJob, IN_APP, agentFixJobsQuery, historyQuery, openUrl, overridesQuery, toolJobsQuery } from "@/lib/engine";
import { confirmWords, gateLabel, whoLine } from "@/lib/overrides";
import { counted } from "@/lib/remedy";
import { HEALTH_TOOLS, outcome, type ToolJob } from "@/lib/tools";
import { count3 } from "@/places/checks/model";
import type { Kind } from "@/places/history/route";
import { hrefTo } from "@/shell/nav";
import { usePlaceFact } from "@/shell/Shell";
import { type Activity, activityCounts, byDay } from "@/shared/activity";
import { useActivity } from "@/shared/hooks";
import { DetailColumn, ListDetail, NothingChosen, useBlockInHead } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";

type Row = Activity<Override, AgentFixJob, ToolJob, Run>;

/** A day's heading ("Thu, Oct 29"). */
const dayOf = (ms: number) => new Date(ms).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" });
/** The time in a row's leading column. */
const timeOf = (ms: number) => new Date(ms).toLocaleTimeString("en-US", { hour: "2-digit", minute: "2-digit", hour12: false });
const toolName = (j: ToolJob) => HEALTH_TOOLS.find((h) => h.tool === j.tool && h.run === j.run)?.label ?? `${j.tool} ${j.run}`;
const SEVERITY_ORDER = ["critical", "high", "medium", "low", "info"] as const;

const CHIPS: { id: "all" | Kind; label: string }[] = [
  { id: "all", label: "All" },
  { id: "overrides", label: "Overrides" },
  { id: "runs", label: "Runs" },
  { id: "checks", label: "Checks" },
];

/** A row of the merged list, by its kind (Y-22's table). */
function rowParts(r: Row): { title: string; meta?: string; status?: string; badge?: React.ReactNode; tone?: "live" } {
  switch (r.kind) {
    case "override": {
      const o = r.override;
      return {
        title: o.reason,
        meta: [gateLabel(o.gate), `${count3(o.items.length)} files`, o.device, o.surface].join(" // "),
        status: o.verified ? "Signed" : undefined,
        badge: o.verified ? undefined : <Badge tone="critical">Not verified</Badge>,
      };
    }
    case "fix": {
      const j = r.job;
      const live = j.state === "running" || j.state === "stopping";
      return {
        title: `Agent fixes: ${counted(j.files, "file")}`,
        meta: j.error ?? (j.drafted ? `${count3(j.drafted)} drafted` : undefined),
        status: live ? undefined : j.state === "done" ? "Done" : j.state === "failed" ? "Failed" : "Stopped",
        badge: live ? <Badge tone="live">Running</Badge> : undefined,
        tone: live ? "live" : undefined,
      };
    }
    case "tool": {
      const j = r.job;
      const live = j.state === "running";
      return {
        title: toolName(j),
        meta: live ? undefined : outcome(j),
        status: live ? undefined : j.passed ? "Passed" : "Failed",
        badge: live ? <Badge tone="live">Running</Badge> : undefined,
        tone: live ? "live" : undefined,
      };
    }
    case "check": {
      const c = r.run;
      return { title: "Checks ran", meta: SEVERITY_ORDER.map((k) => `${count3(c[k])} ${k}`).join(" // ") };
    }
  }
}

export function HistoryView() {
  const { override, run, kind } = useSearch({ from: "/history" });
  const navigate = useNavigate({ from: "/history" });
  const frame = useAppFrame();
  const queries = useQueryClient();
  const all = useActivity();
  const rows = all.rows as Row[];
  const counts = activityCounts(rows);
  const shown = kind ? rows.filter((r) => (kind === "overrides" ? r.kind === "override" : kind === "runs" ? r.kind === "fix" || r.kind === "tool" : r.kind === "check")) : rows;
  const open = rows.find((r) => (r.kind === "override" ? r.override.id === override : r.id === run));
  const blockHere = useBlockInHead();
  // The status line's fact: when the newest record happened (Y-22).
  usePlaceFact(rows[0] ? `Newest // ${timeOf(rows[0].at)}` : null);
  const pick = (r: Row) =>
    void navigate({
      search: (prev) => ({ ...prev, override: r.kind === "override" ? r.override.id : undefined, run: r.kind === "override" ? undefined : r.id }),
      replace: frame.split,
    });
  // The merged read: pending until every list has answered once, failed when one could not be read.
  const read = {
    isPending: all.reading,
    isError: !!all.error,
    error: all.error,
    data: all.reading ? undefined : rows,
    refetch: () => Promise.all([overridesQuery, agentFixJobsQuery, toolJobsQuery, historyQuery].map((q) => queries.invalidateQueries({ queryKey: q.queryKey }))),
  };

  const listPart = (
    <>
      <PlaceHead overline={all.reading ? "History" : `History // ${count3(rows.length)}`} title="History" waiting={blockHere} />
      {!all.reading && rows.length > 0 && (
        <AppFrameInset>
          <div className="pb-6">
            <FilterChipGroup label="Show" scroll value={kind ?? "all"} onValueChange={(v) => void navigate({ search: (prev) => ({ ...prev, kind: v === "all" ? undefined : (v as Kind) }), replace: true })}>
              {CHIPS.map((c) => (
                <FilterChip key={c.id} value={c.id} count={counts[c.id]}>{c.label}</FilterChip>
              ))}
            </FilterChipGroup>
          </div>
        </AppFrameInset>
      )}
      <ListRead
        name="History"
        loadingLabel="Reading the history"
        read={read}
        empty={shown.length === 0}
        emptyWords={
          kind === "overrides"
            ? { title: "No overrides yet.", body: "When you let an agent past a gate, it is recorded here with your reason." }
            : { title: "Nothing yet.", body: "Runs, check results and the times you let an agent past a gate are recorded here." }
        }
        failedTitle="Couldn't read the history"
      >
        <div className="flex flex-col gap-6 pb-8">
          {byDay(shown).map(({ day, rows: dayRows }) => (
            <section key={day} aria-label={dayOf(day)} className="flex flex-col">
              <SectionHeader title={dayOf(day)} count={dayRows.length} inset />
              <ul className="flex flex-col">
                {dayRows.map((r) => {
                  const p = rowParts(r);
                  return (
                    <ListRow
                      key={r.id}
                      render={<li />}
                      index={timeOf(r.at)}
                      title={p.title}
                      meta={p.meta}
                      metaStyle="label"
                      status={p.status}
                      badge={p.badge}
                      tone={p.tone}
                      selected={frame.split && open?.id === r.id}
                      onClick={() => pick(r)}
                    />
                  );
                })}
              </ul>
            </section>
          ))}
        </div>
      </ListRead>
    </>
  );

  return (
    <ListDetail
      label="History"
      thing="a record"
      list={listPart}
      detail={open ? <RecordDetail key={open.id} r={open} /> : <AppFrameInset><NothingChosen section="History" thing="a record" /></AppFrameInset>}
      open={!!open}
      onBack={() => void navigate({ search: (prev) => ({ ...prev, override: undefined, run: undefined }) })}
    />
  );
}

function RecordDetail({ r }: { r: Row }) {
  switch (r.kind) {
    case "override":
      return <OverrideDetail o={r.override} />;
    case "fix":
      return <FixRunDetail j={r.job} id={r.id} />;
    case "tool":
      return <ToolRunDetail j={r.job} id={r.id} />;
    case "check":
      return <CheckRunDetail c={r.run} id={r.id} />;
  }
}

/** A run of agent fixes: what it covered, what it drafted, what it cost; its proposal one press away. */
function FixRunDetail({ j, id }: { j: AgentFixJob; id: string }) {
  const when = useWhen();
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const live = j.state === "running" || j.state === "stopping";
  return (
    <DetailColumn
      overline={["Agent fixes", j.id, when(j.started)].join(" // ")}
      title={`Agent fixes: ${counted(j.files, "file")}`}
      status={live ? <Badge tone="live">Running</Badge> : undefined}
      link={{ to: "/history", search: { run: id } }}
      secondary={j.proposal ? [{ label: "Open the proposal", icon: "document", href: hrefTo("/health", { tab: "fixes", fix: j.proposal.id }) }] : undefined}
    >
      <div className="flex flex-col">
        <FieldRow size={size} label="State">{live ? "Running" : j.state === "done" ? "Done" : j.state === "failed" ? "Failed" : j.state === "interrupted" ? "Interrupted" : "Stopped"}</FieldRow>
        <FieldRow size={size} label="Drafted">{`${count3(j.drafted)} of ${count3(j.files)}`}</FieldRow>
        {j.cost_usd > 0 && <FieldRow size={size} label="Cost">{`$${j.cost_usd.toFixed(2)}`}</FieldRow>}
        {j.commit && <FieldRow size={size} label="Commit">{j.commit.slice(0, 12)}</FieldRow>}
        {j.error && <FieldRow size={size} label="Error"><FieldRowValue truncate="wrap">{j.error}</FieldRowValue></FieldRow>}
      </div>
    </DetailColumn>
  );
}

/** A run of a workspace tool: how it went, and its output. Its own page is in Checks › Tools (Y-10). */
function ToolRunDetail({ j, id }: { j: ToolJob; id: string }) {
  const when = useWhen();
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const live = j.state === "running";
  const out = [j.stdout, j.stderr].filter((t) => t.trim()).join("\n");
  return (
    <DetailColumn
      overline={["Tool run", j.tool, when(j.started)].join(" // ")}
      title={toolName(j)}
      status={live ? <Badge tone="live">Running</Badge> : undefined}
      link={{ to: "/history", search: { run: id } }}
      secondary={[{ label: "Open in Checks", icon: "launch", href: hrefTo("/health", { tab: "tools", run: j.id }) }]}
    >
      <div className="flex flex-col gap-8">
        <div className="flex flex-col">
          <FieldRow size={size} label="Result"><FieldRowValue truncate="wrap">{outcome(j)}</FieldRowValue></FieldRow>
          <FieldRow size={size} label="Network">{j.network ? "Used the network" : "No network"}</FieldRow>
          {j.issues.length > 0 && <FieldRow size={size} label="Found">{counted(j.issues.length, "issue")}</FieldRow>}
        </div>
        {out && (
          <section aria-labelledby="tool-run-output" className="flex flex-col gap-3">
            <SectionHeader id="tool-run-output" title="Output" />
            <CodeBlock code={out} wrap />
          </section>
        )}
      </div>
    </DetailColumn>
  );
}

/** A run of the checks: what it found, by severity, and the way to Checks. */
function CheckRunDetail({ c, id }: { c: Run; id: string }) {
  const when = useWhen();
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  return (
    <DetailColumn
      overline={["Checks ran", when(c.at)].join(" // ")}
      title="Checks ran"
      link={{ to: "/history", search: { run: id } }}
      secondary={[{ label: "Open Checks", icon: "checkmark--outline", href: hrefTo("/health", {}) }]}
    >
      <div className="flex flex-col">
        {SEVERITY_ORDER.map((k) => (
          <FieldRow key={k} size={size} label={k}>{count3(c[k])}</FieldRow>
        ))}
      </div>
    </DetailColumn>
  );
}

/** One override: why, how you confirmed it, where, its commit, its signature, and what went in. */
function OverrideDetail({ o }: { o: Override }) {
  const when = useWhen();
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const url = o.commit?.url;
  return (
    <DetailColumn
      overline={["Override", o.gate, o.at ? when(o.at) : undefined].filter(Boolean).join(" // ")}
      title={`Let past the ${gateLabel(o.gate)}`}
      status={o.verified ? undefined : <Badge tone="critical">Not verified</Badge>}
      link={{ to: "/history", search: { override: o.id } }}
    >
      <div className="flex flex-col gap-8">
        <div className="flex flex-col">
          <FieldRow size="stacked" label="Why, in your words" description={o.reason_masked ? "An employer reference is masked, so the record itself passes the scan." : undefined}>
            <FieldRowValue truncate="wrap">{o.reason}</FieldRowValue>
          </FieldRow>
          <FieldRow size={size} label="How you confirmed it"><FieldRowValue truncate="wrap">{confirmWords(o)}</FieldRowValue></FieldRow>
          <FieldRow size={size} label="Where"><FieldRowValue truncate="wrap">{whoLine(o).replace(/ · /g, " // ")}</FieldRowValue></FieldRow>
          <FieldRow
            size={size}
            label="Commit"
            description={o.commit?.subject ?? undefined}
            action={url ? (
              <FieldRowAction href={url} onClick={(e: React.MouseEvent) => {
                if (!IN_APP) return;
                e.preventDefault();
                void openUrl(url).catch((err) => toast.error(String(err)));
              }}>Open</FieldRowAction>
            ) : undefined}
          >
            {o.commit ? o.commit.sha.slice(0, 12) : "Not committed yet"}
          </FieldRow>
          <FieldRow size={size} label="Signature" description={o.verified ? undefined : `${o.verify_note}. The checks don't count this line.`}>
            {o.verified ? "Signed" : "Not verified"}
          </FieldRow>
        </div>
        {o.items.length > 0 && (
          <section aria-labelledby="override-items" className="flex flex-col">
            <SectionHeader id="override-items" title="What went in" count={o.items.length} />
            <ul className="flex flex-col">
              {o.items.map((i, n) => (
                <ListRow key={`${i.path}-${n}`} render={<li />} title={<span className="font-mono break-all">{i.path}</span>} meta={i.rule} metaStyle="label" status={`+${i.count}`} />
              ))}
            </ul>
          </section>
        )}
      </div>
    </DetailColumn>
  );
}
