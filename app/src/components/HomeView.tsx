import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { Button, buttonVariants } from "@/components/ui/button";
import { Icon } from "@/components/ui/icon";
import { cn } from "@/lib/utils";
import { ProjectInspector } from "@/components/Inspector";
import { Page, SampleTag } from "@/components/Page";
import { HealthLabel, SEVERITIES, SeverityBadge } from "@/components/Status";
import { overviewQuery, severityCounts, type OverviewData } from "@/lib/engine";
import { lastSession, needsYou, projects, recentJobs } from "@/mock/data";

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
        <Icon name="error" size={16} className="mt-0.5" />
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

/** Home is the session card as a page (D84): what happened, what needs you, what's next. */
export function HomeView() {
  const { project } = useSearch({ from: "/" });
  const navigate = useNavigate({ from: "/" });
  const overview = useQuery(overviewQuery);
  const selected = projects.find((p) => p.id === project) ?? projects[0];
  return (
    <Page place="home" inspectorLabel="Project" inspector={<ProjectInspector project={selected} />}>
      <div className="mx-auto flex w-full max-w-3xl flex-col gap-7 p-6">
        <Section title="Last session" sample>
          <div className="rounded-lg border bg-card p-4">
            <p className="text-xs text-muted-foreground">
              <span className="tabular-nums">{lastSession.date}</span> · {lastSession.who}
            </p>
            <p className="mt-1.5 text-sm">{lastSession.summary}</p>
            <div className="mt-3 flex items-start gap-2 rounded-md bg-brand-surface px-3 py-2 text-sm text-brand-text">
              <Icon name="arrow_forward" size={16} className="mt-0.5" />
              <span><span className="font-medium">Next: </span>{lastSession.next}</span>
            </div>
          </div>
        </Section>

        <Section title="Needs you" sample>
          <ul className="divide-y rounded-lg border bg-card">
            {needsYou.map((n) => (
              <li key={n.text} className="flex items-start gap-3 px-4 py-2.5">
                <Icon name={n.icon} size={18} className="mt-0.5 text-muted-foreground" />
                <div className="min-w-0">
                  <p className="text-sm font-medium">{n.text}</p>
                  <p className="text-xs text-muted-foreground">{n.detail}</p>
                </div>
              </li>
            ))}
          </ul>
        </Section>

        <Section title="Projects" sample action={<span className="text-xs text-muted-foreground tabular-nums">{projects.length} active</span>}>
          <ul className="divide-y rounded-lg border bg-card" role="listbox" aria-label="Projects">
            {projects.map((p) => (
              <li key={p.id} role="option" aria-selected={selected.id === p.id}>
                <button
                  type="button"
                  onClick={() => navigate({ search: { project: p.id }, replace: true })}
                  className={cn(
                    "grid w-full grid-cols-[140px_1fr_auto] items-center gap-3 px-4 py-2.5 text-left outline-none focus-visible:bg-accent",
                    selected.id === p.id ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
                  )}
                >
                  <span className="flex items-center gap-2 truncate text-sm font-medium">
                    <HealthLabel health={p.health} compact />
                    {p.name}
                  </span>
                  <span className="truncate text-sm text-muted-foreground">{p.next}</span>
                  <span className="text-xs text-muted-foreground tabular-nums">{p.updated.slice(5)}</span>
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
              Open Health <Icon name="chevron_right" size={14} />
            </Link>
          }
        >
          <HealthSummary />
        </Section>

        <Section title="Recent agent jobs" sample>
          <ul className="divide-y rounded-lg border bg-card">
            {recentJobs.map((j) => (
              <li key={j.name} className="flex items-center gap-3 px-4 py-2.5">
                <Icon name={j.icon} size={18} className="text-muted-foreground" />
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
