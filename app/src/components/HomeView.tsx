import { useQuery } from "@tanstack/react-query";
import { Button, buttonVariants, Icon, cn, type IconName } from "@unicron/ui";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { changedOn, ProjectInspector } from "@/components/Inspector";
import { Page, SampleTag } from "@/components/Page";
import { SEVERITIES, SeverityBadge } from "@/components/Status";
import { overviewQuery, projectsQuery, proposalsQuery, severityCounts, SOURCE, type OverviewData, type Project } from "@/lib/engine";
import { recentJobs } from "@/mock/data";

/** Words that mean a baton field says nothing. */
const NOTHING = /^(none|nothing|n\/a|-|—)\.?$/i;
const says = (v?: string) => !!v && !NOTHING.test(v.trim());

function Section({ title, sample, action, children }: { title: string; sample?: boolean; action?: React.ReactNode; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <div className="flex items-center gap-2">
        <h2 className="text-[13px] font-semibold">{title}</h2>
        {sample && <SampleTag />}
        <div className="flex-1" />
        {action}
      </div>
      {children}
    </section>
  );
}

/** The index's own numbers: how much of the workspace it accounts for, and how fast it read it. */
function Coverage({ data }: { data: OverviewData }) {
  const { files, typed, excluded, unknown } = data.coverage;
  const all = typed + excluded + unknown === files;
  const seconds = (data.report.millis / 1000).toFixed(2);
  return (
    <p className="text-xs text-muted-foreground">
      <span className="tabular-nums">{files.toLocaleString()}</span> files
      {all && " · 100% accounted for"} (<span className="tabular-nums">{typed.toLocaleString()}</span> typed,{" "}
      <span className="tabular-nums">{excluded.toLocaleString()}</span> excluded,{" "}
      <span className="tabular-nums">{unknown.toLocaleString()}</span> unclassified) · read in{" "}
      <span className="tabular-nums">{seconds}</span> s
      <span className="block truncate font-mono text-[11px]">{data.workspace}</span>
    </p>
  );
}

function HealthSummary() {
  const overview = useQuery(overviewQuery);
  if (overview.isPending) return <p className="text-xs text-muted-foreground">Reading the workspace…</p>;
  if (overview.isError) {
    return (
      <div className="flex items-start gap-2 rounded-md bg-danger-surface px-3 py-2 text-sm text-danger-text">
        <span className="mt-0.5 flex text-[13px]"><Icon name="error" /></span>
        <span className="flex-1">Couldn't read the workspace: {String(overview.error)}</span>
        <Button size="xs" variant="outline" onClick={() => overview.refetch()}>Try again</Button>
      </div>
    );
  }
  const counts = severityCounts(overview.data.issues);
  return (
    <>
      <div className="flex flex-wrap gap-2">
        {SEVERITIES.map((s) => (
          <SeverityBadge key={s} severity={s} count={counts[s]} />
        ))}
      </div>
      <Coverage data={overview.data} />
    </>
  );
}

/** What needs you, gathered from the batons and the service: waiting fixes, blockers, open decisions. */
function needsYou(projects: Project[], waiting: number): { icon: IconName; text: string; detail: string }[] {
  const out: { icon: IconName; text: string; detail: string }[] = [];
  if (waiting > 0) out.push({ icon: "rule", text: `${waiting} ${waiting === 1 ? "fix waits" : "fixes wait"} for review`, detail: "Open Health to accept or reject them." });
  for (const p of projects) {
    if (says(p.fields.blocked_on)) out.push({ icon: "block", text: `${p.title} is blocked`, detail: p.fields.blocked_on });
    if (says(p.fields.open_decisions)) out.push({ icon: "help", text: `${p.title} has open decisions`, detail: p.fields.open_decisions });
  }
  return out;
}

/** Home is the session card as a page (D84): what happened, what needs you, what's next. */
export function HomeView() {
  const { project } = useSearch({ from: "/" });
  const navigate = useNavigate({ from: "/" });
  const overview = useQuery(overviewQuery);
  const batons = useQuery(projectsQuery);
  const proposals = useQuery(proposalsQuery);
  const list = batons.data ?? [];
  const selected = list.find((p) => p.path === project) ?? list[0];
  const latest = list[0];
  const waiting = (proposals.data ?? []).filter((p) => p.state === "proposed").length;
  const needs = needsYou(list, waiting);
  const sample = SOURCE === "sample";
  return (
    <Page place="home" inspectorLabel="Project" inspector={selected && <ProjectInspector project={selected} />}>
      <div className="mx-auto flex w-full max-w-3xl flex-col gap-7 p-6">
        <Section title="Last session" sample={sample}>
          {latest ? (
            <div className="rounded-lg border bg-card p-4">
              <p className="text-xs text-muted-foreground">
                {latest.title} · <span className="tabular-nums">{changedOn(latest.modified)}</span>
              </p>
              {says(latest.fields.last_action) && <p className="mt-1.5 line-clamp-4 text-sm">{latest.fields.last_action}</p>}
              {says(latest.fields.next_action) && (
                <div className="mt-3 flex items-start gap-2 rounded-md bg-brand-surface px-3 py-2 text-sm text-brand-text">
                  <Icon name="arrow_forward" />
                  <span className="line-clamp-4"><span className="font-medium">Next: </span>{latest.fields.next_action}</span>
                </div>
              )}
            </div>
          ) : (
            <p className="text-xs text-muted-foreground">{batons.isPending ? "Reading the batons…" : "No baton found in this workspace."}</p>
          )}
        </Section>

        <Section title="Needs you" sample={sample}>
          {needs.length ? (
            <ul className="divide-y rounded-lg border bg-card">
              {needs.map((n) => (
                <li key={n.text} className="flex items-start gap-3 px-4 py-2.5">
                  <span className="mt-0.5 text-muted-foreground"><Icon name={n.icon} /></span>
                  <div className="min-w-0">
                    <p className="text-sm font-medium">{n.text}</p>
                    <p className="line-clamp-2 text-xs text-muted-foreground">{n.detail}</p>
                  </div>
                </li>
              ))}
            </ul>
          ) : (
            <p className="text-xs text-muted-foreground">Nothing waits for you.</p>
          )}
        </Section>

        <Section title="Projects" sample={sample} action={<span className="text-xs text-muted-foreground tabular-nums">{list.length} batons</span>}>
          <ul className="divide-y rounded-lg border bg-card" aria-label="Projects">
            {list.map((p) => (
              <li key={p.path}>
                <button
                  type="button"
                  aria-current={selected?.path === p.path ? "true" : undefined}
                  onClick={() => navigate({ search: { project: p.path }, replace: true })}
                  className={cn(
                    "grid w-full grid-cols-[180px_1fr_auto] items-center gap-3 px-4 py-2.5 text-left outline-none focus-visible:bg-accent",
                    selected?.path === p.path ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
                  )}
                >
                  <span className="truncate text-sm font-medium">{p.title}</span>
                  <span className="truncate text-sm text-muted-foreground">{p.fields.next_action ?? p.fields.current_focus ?? ""}</span>
                  <span className="text-xs text-muted-foreground tabular-nums">{changedOn(p.modified)}</span>
                </button>
              </li>
            ))}
          </ul>
        </Section>

        <Section
          title="Health"
          sample={overview.data?.source === "sample"}
          action={
            <Link to="/health" className={buttonVariants({ variant: "ghost", size: "xs" })}>
              Open Health <Icon name="chevron_right" />
            </Link>
          }
        >
          <HealthSummary />
        </Section>

        <Section title="Recent agent jobs" sample>
          <ul className="divide-y rounded-lg border bg-card">
            {recentJobs.map((j) => (
              <li key={j.name} className="flex items-center gap-3 px-4 py-2.5">
                <span className="text-muted-foreground"><Icon name={j.icon} /></span>
                <span className="text-sm font-medium">{j.name}</span>
                <span className="flex-1 truncate text-xs text-muted-foreground">{j.detail}</span>
                <span className="text-xs text-muted-foreground">{j.when}</span>
              </li>
            ))}
          </ul>
        </Section>
      </div>
    </Page>
  );
}
