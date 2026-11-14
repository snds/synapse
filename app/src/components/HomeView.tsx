import { useQuery } from "@tanstack/react-query";
import { forYou } from "@/lib/remedy";
import { Button, buttonVariants, Icon, type IconName, cn } from "@unicron/ui";
import { Link } from "@tanstack/react-router";
import { changedOn } from "@/components/Inspector";
import { Page, SampleTag } from "@/components/Page";
import { useOpenInPlace } from "@/components/InPlace";
import { AgentFix, AgentFixStatus, DraftAutomatic, TONE_INK, useRemedyContext, useReview } from "@/components/Remedies";
import { Lead, Rich } from "@/components/Rich";
import { agentFixJobsQuery, overviewQuery, profileQuery, projectsQuery, proposalsQuery, severityCounts, SOURCE, toolJobsQuery, type OverviewData, type Project, type SavedProposal } from "@/lib/engine";
import { dollars } from "@/lib/imports";
import { byRemedy, counted, type Remedy, REMEDY } from "@/lib/remedy";
import { ago, says } from "@/lib/resume";
import { lead, ownerKind, plain, steps } from "@/lib/rich";
import { HEALTH_TOOLS } from "@/lib/tools";
import type { HealthSearch } from "@/router";

/** A Home section: its heading (an overline over a title when it has one), a sample tag, an action. */
function Section({ id, overline, title, sample, action, children }: {
  id: string;
  overline?: string;
  title: React.ReactNode;
  sample?: boolean;
  action?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section aria-labelledby={id} className="flex flex-col gap-3">
      <div className="flex flex-col gap-0.5">
        {overline && <p className="type-overline text-muted-foreground">{overline}</p>}
        {/* The action shares the title's row, centred on it. */}
        <div className="flex min-h-8 items-center gap-2">
          <h2 id={id} className="type-section-title flex min-w-0 flex-1 items-center gap-2">
            <span className="truncate">{title}</span>
            {sample && <SampleTag />}
          </h2>
          {action}
        </div>
      </div>
      {children}
    </section>
  );
}

/** Who a step is for, as a small tag: you, an agent, or whoever the baton names. */
function Owner({ owner, kind }: { owner?: string; kind: "you" | "agent" | "other" }) {
  if (!owner) return <span aria-hidden className="type-meta text-muted-foreground">·</span>;
  return (
    <span
      className={cn(
        "type-meta inline-flex max-w-40 items-center gap-1 truncate rounded-sm px-1.5 py-px font-medium",
        kind === "you" ? "bg-brand-surface text-brand-text" : "bg-accent text-muted-foreground",
      )}
      title={owner}
    >
      {kind === "agent" && <Icon name="bot" />}
      {kind === "you" ? "You" : owner}
    </span>
  );
}

/**
 * The last session (F18): what happened as a lead sentence with the rest a click away, then the
 * next action as steps, each tagged with who it's for, instead of two blocks of text.
 */
function LastSession({ project, person }: { project: Project; person: string }) {
  const f = project.fields;
  const next = says(f.next_action) ? steps(f.next_action) : [];
  return (
    <div className="flex flex-col gap-4 rounded-lg border bg-card p-4">
      {says(f.last_action) && (
        <div className="flex flex-col gap-1">
          <p className="type-overline text-muted-foreground">What happened</p>
          <Lead text={f.last_action} />
        </div>
      )}
      {next.length > 0 && (
        <div className="flex flex-col gap-2">
          <p className="type-overline text-muted-foreground">Next</p>
          <ol className="flex flex-col gap-2">
            {next.map((s, n) => (
              <li key={n} className="grid grid-cols-[auto_minmax(0,1fr)] items-baseline gap-2">
                <Owner owner={s.owner} kind={ownerKind(s.owner, person)} />
                <Lead text={s.text} max={160} />
              </li>
            ))}
          </ol>
        </div>
      )}
      {!says(f.last_action) && next.length === 0 && <p className="type-support">This baton has no last or next action.</p>}
    </div>
  );
}

/** One thing for you to do: where it's from, what it is, and the button that does it. */
type Step = { key: string; icon: IconName; from: string; text: string; action: React.ReactNode };

function linkTo(p: Project, item: string, label = "Open") {
  return (
    <Link to="/projects" search={{ project: p.path, item }} className={cn(buttonVariants({ variant: "outline"}))}>
      {label} <Icon name="chevron--right" />
    </Link>
  );
}

/**
 * Your next steps (F19), ranked: drafted fixes to review first (an agent or the app did the work;
 * it waits on your OK), then the steps batons give you, then what's blocked, then decisions. Each
 * has its action, and the text is the lead sentence, never the whole field.
 */
function nextSteps(projects: Project[], waiting: SavedProposal[], person: string, review: (id: string) => void): Step[] {
  const out: Step[] = waiting.map((p) => ({
    key: `review ${p.id}`,
    icon: "test-tool",
    from: `Drafted ${ago(p.created)} · ${counted(p.files.length, "file")}`,
    text: `Review: ${p.title}`,
    action: (
      <Button onClick={() => review(p.id)}>
        <Icon name="test-tool" /> Review
      </Button>
    ),
  }));
  for (const p of projects.slice(0, 6)) {
    const f = p.fields;
    for (const [n, s] of (says(f.next_action) ? steps(f.next_action) : []).entries())
      if (ownerKind(s.owner, person) === "you") out.push({ key: `${p.path} next ${n}`, icon: "arrow--right", from: p.title, text: plain(lead(s.text, 140).lead), action: linkTo(p, "next-action") });
    if (says(f.blocked_on)) out.push({ key: `${p.path} blocked`, icon: "error", from: `Blocked · ${p.title}`, text: plain(lead(f.blocked_on, 140).lead), action: linkTo(p, "blocked-on") });
    if (says(f.open_decisions)) out.push({ key: `${p.path} decide`, icon: "help", from: `Open decisions · ${p.title}`, text: plain(lead(f.open_decisions, 140).lead), action: linkTo(p, "open-decisions", "Decide") });
  }
  return out;
}

const SHOWN = 7;

function NextSteps({ list }: { list: Step[] }) {
  if (list.length === 0) return <p className="type-support">Nothing waits for you.</p>;
  return (
    <>
      <ol className="divide-y rounded-lg border bg-card" aria-label="Your next steps">
        {list.slice(0, SHOWN).map((s) => (
          <li key={s.key} className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-3 px-4 py-3">
            <span className="flex self-start pt-0.5 text-muted-foreground"><Icon name={s.icon} /></span>
            <div className="flex min-w-0 flex-col gap-0.5">
              <p className="type-meta truncate text-muted-foreground">{s.from}</p>
              <p className="type-body-strong line-clamp-2">{s.text}</p>
            </div>
            {s.action}
          </li>
        ))}
      </ol>
      {list.length > SHOWN && (
        <p className="type-support">
          And {counted(list.length - SHOWN, "more step")} in <Link to="/projects" className="text-primary-text underline-offset-2 hover:underline">Projects</Link>.
        </p>
      )}
    </>
  );
}

/** Each remedy as a line on Home. */
const LINE: Record<Remedy, (n: number) => string> = {
  waiting: (n) => `${counted(n, "issue")} with a drafted fix to review`,
  automatic: (n) => `${counted(n, "issue")} the app can fix`,
  agent: (n) => `${counted(n, "issue")} Claude can fix`,
  decision: (n) => `${counted(n, "issue")} ${n === 1 ? "needs" : "need"} your decision`,
  migration: (n) => `${counted(n, "issue")} ${n === 1 ? "waits" : "wait"} on the migration`,
  upkeep: (n) => `${counted(n, "issue")} Synapse is looking after`,
};

/**
 * Health in words (F20): whether the workspace is healthy, then its issues by what fixes them, each
 * with its action. The coverage line says how much of the workspace the index read.
 */
function HealthCard({ data }: { data: OverviewData }) {
  const review = useReview();
  const { waiting, ctx } = useRemedyContext();
  const openInPlace = useOpenInPlace();
  // Upkeep is Synapse's to look after (D193): it isn't counted here, or shown as yours.
  const yours = forYou(data.issues, data);
  const c = severityCounts(yours);
  const serious = c.critical + c.high;
  const sections = byRemedy(yours, data, ctx);
  const action = (r: Remedy, checks: string[]) =>
    r === "waiting" ? (
      <Button onClick={() => review(waiting[0]?.id)}>Review</Button>
    ) : r === "automatic" ? (
      <DraftAutomatic checks={checks} variant="outline" label="Draft" />
    ) : r === "agent" ? (
      <AgentFix scope={{ checks }} variant="outline" />
    ) : r === "decision" ? (
      <Button variant="outline" onClick={() => openInPlace({ kind: "decisions" })}>See them</Button>
    ) : null;
  const { files, typed, excluded, unknown } = data.coverage;
  return (
    <div className="flex flex-col gap-3 rounded-lg border bg-card p-4">
      <div className="flex items-start gap-2">
        <span className={cn("mt-0.5 flex", serious ? "text-danger-text" : "text-positive-text")}>
          <Icon name={serious ? "warning" : "checkmark--outline"} />
        </span>
        <div className="flex min-w-0 flex-col gap-0.5">
          <p className="type-group-title">{serious ? "Not healthy yet" : data.issues.length ? "Healthy, with small things" : "Healthy"}</p>
          <p className="type-support">
            {serious
              ? [c.critical && `${c.critical} critical`, c.high && `${c.high} high`].filter(Boolean).join(" and ") + ` ${serious === 1 ? "issue" : "issues"}, of ${yours.length} in all.`
              : data.issues.length
                ? `No critical or high issues; ${counted(data.issues.length, "smaller one")}.`
                : "The checks found nothing."}
          </p>
        </div>
      </div>
      {sections.length > 0 && (
        <ul className="flex flex-col divide-y border-t" aria-label="What fixes them">
          {sections.map(({ remedy, groups, count }) => (
            <li key={remedy} className="flex items-center gap-3 py-2">
              <span className={cn("flex", TONE_INK[REMEDY[remedy].tone])}><Icon name={REMEDY[remedy].icon} /></span>
              <span className="type-body flex-1">{LINE[remedy](count)}</span>
              {action(remedy, groups.map((g) => g.check))}
            </li>
          ))}
        </ul>
      )}
      <AgentFixStatus />
      <p className="type-meta text-muted-foreground">
        {files.toLocaleString()} files{typed + excluded + unknown === files && ", all accounted for"} ({typed.toLocaleString()} typed, {excluded.toLocaleString()} excluded,{" "}
        {unknown.toLocaleString()} unclassified), read in {(data.report.millis / 1000).toFixed(2)} s
      </p>
    </div>
  );
}

/**
 * Recent runs: agent fixes and the workspace's tools, newest first. Each row opens its details
 * (mercury-flows rec 9): a tool run's output and issues, an agent fix's proposal. A fix run that
 * left no proposal has nothing more to open.
 */
function RecentRuns() {
  const fixes = useQuery(agentFixJobsQuery);
  const tools = useQuery(toolJobsQuery);
  const rows: { key: string; icon: IconName; name: string; at: string; detail: string; open?: HealthSearch }[] = [
    ...(fixes.data ?? []).map((j) => ({
      key: j.id, icon: "bot" as IconName, name: "Agent fixes", at: j.started,
      detail: j.state === "running" ? `drafting ${counted(j.files, "file")}` : `${j.drafted} of ${counted(j.files, "file")} drafted · ${dollars(j.cost_usd)}`,
      open: j.proposal ? ({ tab: "fixes", fix: j.proposal.id } as HealthSearch) : undefined,
    })),
    ...(tools.data ?? []).map((j) => ({
      key: j.id, icon: "tools" as IconName, name: HEALTH_TOOLS.find((h) => h.tool === j.tool && h.run === j.run)?.label ?? `${j.tool} ${j.run}`, at: j.started,
      detail: j.state === "running" ? "running" : j.passed ? "passed" : "failed",
      open: { tab: "tools", run: j.id } as HealthSearch,
    })),
  ].sort((a, b) => b.at.localeCompare(a.at)).slice(0, 5);
  if (rows.length === 0) return <p className="type-support">No runs yet. Agent fixes and the workspace tools you run show here.</p>;
  const cells = (r: (typeof rows)[number]) => (
    <>
      <span className="flex text-muted-foreground"><Icon name={r.icon} /></span>
      <span className="min-w-0">
        <span className="type-body-strong block truncate">{r.name}</span>
        <span className="type-meta block truncate text-muted-foreground">{r.detail}</span>
      </span>
      <span className="type-meta text-muted-foreground">{ago(r.at)}</span>
      {r.open && <span className="flex text-muted-foreground"><Icon name="chevron--right" /></span>}
    </>
  );
  const grid = "grid grid-cols-[auto_minmax(0,1fr)_auto_auto] items-center gap-3 px-4 py-2.5";
  return (
    <ul className="divide-y overflow-hidden rounded-lg border bg-card">
      {rows.map((r) => (
        <li key={r.key}>
          {r.open ? (
            <Link to="/health" search={r.open} className={cn(grid, "w-full text-left outline-none hover:bg-state-hover focus-visible:bg-accent")}>
              {cells(r)}
            </Link>
          ) : (
            <div className={grid}>{cells(r)}</div>
          )}
        </li>
      ))}
    </ul>
  );
}

/**
 * Home is the session card as a page (D84): what happened, what's next for you, and how healthy
 * the workspace is, each with something to do about it (Sean's UI review round 2, F18–F20). It has
 * no sheet (F1): a project opens in Projects, an issue in Health.
 */
export function HomeView() {
  const overview = useQuery(overviewQuery);
  const batons = useQuery(projectsQuery);
  const proposals = useQuery(proposalsQuery);
  const profile = useQuery(profileQuery);
  const review = useReview();
  const list = batons.data ?? [];
  const latest = list[0];
  const person = profile.data?.name.split(" ")[0] ?? "";
  const waiting = (proposals.data ?? []).filter((p) => p.state === "proposed");
  const sample = SOURCE === "sample";
  return (
    <Page place="home">
      <div className="mx-auto grid w-full max-w-6xl gap-8 p-6 lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
        <div className="flex min-w-0 flex-col gap-8">
          <Section id="home-next" title="Your next steps" sample={sample}>
            <NextSteps list={nextSteps(list, waiting, person, review)} />
          </Section>

          <Section
            id="home-last"
            overline={latest ? `Last session · ${changedOn(latest.modified)}` : "Last session"}
            title={latest?.title ?? "No baton yet"}
            sample={sample}
            action={
              latest && (
                <Link to="/projects" search={{ project: latest.path }} className={cn(buttonVariants({ variant: "ghost"}))}>
                  Open <Icon name="chevron--right" />
                </Link>
              )
            }
          >
            {latest ? (
              <LastSession project={latest} person={person} />
            ) : (
              <p className="type-support">{batons.isPending ? "Reading the batons…" : "No baton found in this workspace."}</p>
            )}
          </Section>

          <Section id="home-projects" title="Projects" sample={sample} action={<span className="type-meta text-muted-foreground tabular-nums">{counted(list.length, "baton")}</span>}>
            <ul className="divide-y rounded-lg border bg-card" aria-label="Projects">
              {list.map((p) => (
                <li key={p.path}>
                  <Link
                    to="/projects"
                    search={{ project: p.path }}
                    className="grid w-full grid-cols-[minmax(0,1fr)_auto] items-center gap-3 px-4 py-2.5 text-left outline-none hover:bg-state-hover focus-visible:bg-accent"
                  >
                    <span className="min-w-0">
                      <span className="type-body-strong block truncate">{p.title}</span>
                      {(p.fields.current_focus ?? p.fields.next_action) && (
                        <span className="type-support block truncate">
                          <Rich text={lead(p.fields.current_focus ?? p.fields.next_action ?? "", 140).lead} />
                        </span>
                      )}
                    </span>
                    <span className="type-meta text-muted-foreground tabular-nums">{changedOn(p.modified)}</span>
                  </Link>
                </li>
              ))}
            </ul>
          </Section>
        </div>

        <div className="flex min-w-0 flex-col gap-8">
          <Section
            id="home-health"
            title="Health"
            sample={overview.data?.source === "sample"}
            action={
              <Link to="/health" className={cn(buttonVariants({ variant: "ghost"}))}>
                Open Health <Icon name="chevron--right" />
              </Link>
            }
          >
            {overview.isPending ? (
              <p className="type-support text-muted-foreground">Reading the workspace…</p>
            ) : overview.isError ? (
              <div className="flex items-start gap-2 rounded-md bg-danger-surface px-3 py-2 text-danger-text">
                <span className="mt-0.5 flex"><Icon name="warning" /></span>
                <span className="type-body flex-1">Couldn't read the workspace: {String(overview.error)}</span>
                <Button variant="outline" onClick={() => overview.refetch()}>Try again</Button>
              </div>
            ) : (
              <HealthCard data={overview.data} />
            )}
          </Section>

          <Section id="home-runs" title="Recent runs">
            <RecentRuns />
          </Section>
        </div>
      </div>
    </Page>
  );
}
