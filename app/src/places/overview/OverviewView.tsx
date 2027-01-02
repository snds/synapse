// Overview, as Sean approved it on 2027-01-01 (decision 10): what only you can settle, what agents
// ask, how the checks stand by how serious they are, and what the workspace holds; beside them
// today's activity and the projects. Only facts the app has read; no score the engine does not give.
import brand from "@brand/brand.json";
import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Button, EmptyState, Icon, ListRow, LogRow, SectionHeader, Skeleton, StatusLabel, StatusOrb, TruncatedText, formatPromptCountdown, useAppFrame,
  type IconName,
} from "@unicron/ui";
import { useRemedyContext } from "@/components/Remedies";
import { openApprovals, secondsLeft, serviceName } from "@/lib/approvals";
import { projectsQuery, severityCounts, skillsQuery, type OverviewData } from "@/lib/engine";
import { harnessesQuery } from "@/lib/harnesses";
import { counted, forYou, groupLine, groupTitle } from "@/lib/remedy";
import { says } from "@/lib/resume";
import { lead, plain, steps } from "@/lib/rich";
import { HEALTH_TOOLS } from "@/lib/tools";
import { asker } from "@/places/asks/AsksView";
import { since, startOfDay, type Activity } from "@/shared/activity";
import { useActivity, useAgentAsks, useOwnNeeds } from "@/shared/hooks";
import type { TimedNeed } from "@/shared/needs-you";
import { PlaceHead } from "@/shared/PlaceHead";
import { SeverityMark } from "@/shared/severity";
import { SEVERITIES, SEVERITY_MARK } from "@/shared/severity-marks";
import { hrefTo } from "@/shell/nav";
import { timedWords } from "@/shell/needs-you-words";
import { useNow } from "@/shell/phone/clock";
import { ClockTime } from "@/shared/ClockTime";

const clock = (at: number) => new Date(at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

export function OverviewView() {
  const frame = useAppFrame();
  const { overview } = useRemedyContext();
  const data = overview.data;
  const empty = !!data && data.coverage.files === 0;
  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <PlaceHead title="Overview" waiting={false} gap="sm" />
        {overview.isError && !data ? (
          <AppFrameInset>
            <EmptyState tone="critical" overline="Workspace · not read" title="Couldn't read the workspace." body={String(overview.error)} actionLabel="Try again" onAction={() => void overview.refetch()} />
          </AppFrameInset>
        ) : empty ? (
          <AppFrameInset>
            <EmptyState
              overline="Overview · not checked yet"
              title="Nothing to check yet."
              body={`Point ${brand.name} at a folder or a git repo. It reads the harness, finds the skills, and builds your checks.`}
              action={<Button variant="secondary" nativeButton={false} render={<Link to="/import" search={{ new: 1 } as never} />}>Import a folder</Button>}
            />
          </AppFrameInset>
        ) : null}
        {(overview.isError && !data) || empty ? null : frame.layout === "expanded" ? (
          <div className="grid grid-cols-[minmax(0,1fr)_--spacing(80)] gap-6">
            <Main data={data} phone={false} />
            <Side />
          </div>
        ) : (
          <div className="flex flex-col gap-8">
            <Main data={data} phone={frame.phone} />
            <Side />
          </div>
        )}
      </div>
    </AppFrameColumn>
  );
}

/** The main column: what only you can settle, what agents ask, how the checks stand, and what the workspace holds. */
function Main({ data, phone }: { data?: OverviewData; phone: boolean }) {
  return (
    <div className="flex min-w-0 flex-col gap-8">
      <NeedsYouList phone={phone} />
      <AgentsAsk phone={phone} />
      <Upkeep data={data} />
      <Workspace data={data} phone={phone} />
    </div>
  );
}

/** One section: its title, and its rows in a card. */
function Section({ id, title, count, action, children }: { id: string; title: string; count?: number; action?: ReactNode; children: ReactNode }) {
  return (
    <section aria-labelledby={id} className="flex flex-col gap-2">
      <AppFrameInset><SectionHeader id={id} title={title} count={count} action={action} /></AppFrameInset>
      <AppFrameInset>{children}</AppFrameInset>
    </section>
  );
}

const Card = ({ children }: { children: ReactNode }) => <ul className="rule-box flex flex-col *:rounded-none divide-y divide-line-rule overflow-hidden rounded-xl bg-surface-raised">{children}</ul>;

/** A row that opens something: on a desktop its button does too, on a phone a chevron says so. */
function NeedRow({ leading, title, line, phone, href, button, primary, time }: {
  leading: ReactNode;
  title: string;
  line: ReactNode;
  phone: boolean;
  /** Where it opens; the Ask first layer when there is no address. */
  href?: string;
  button: string;
  /** What runs out has the solid button. */
  primary?: boolean;
  time?: ReactNode;
}) {
  const variant = primary ? "default" : "secondary";
  return (
    <ListRow
      render={<li />}
      // A dot and a severity mark take the same width, so the titles line up.
      leading={<span className="inline-flex size-5 items-center justify-center">{leading}</span>}
      title={<TruncatedText lines={2}>{title}</TruncatedText>}
      detail={line}
      href={href}
      onClick={href ? undefined : openApprovals}
      action={
        <span className="flex items-center gap-3">
          {time && <span className="type-ui">{time}</span>}
          {phone ? <Icon name="chevron--right" />
          : href ? <Button variant={variant} nativeButton={false} aria-label={`${button}: ${title}`} render={<a href={href} />}>{button}</Button>
          : <Button variant={variant} aria-label={`${button}: ${title}`} onClick={openApprovals}>{button}</Button>}
        </span>
      }
    />
  );
}

/** How many checks Needs you names; the rest are a press away. */
const TOP = 3;

/**
 * Needs you: the app's own items. What runs out comes first (an agent's call, a paused write), then
 * the fixes the app drafted, then the worst checks with a choice only you can make. On a phone the
 * strip already shows the first thing that runs out, so it isn't said twice.
 */
function NeedsYouList({ phone }: { phone: boolean }) {
  const { timed: all, drafts, choices } = useOwnNeeds();
  const timed = phone ? all.slice(1) : all;
  const count = timed.reduce((n, t) => n + t.count, 0) + drafts.length + choices.length;
  if (count === 0) return null;
  const more = choices.length > TOP ? <Button variant="ghost" size="sm" nativeButton={false} render={<Link to="/health" search={{ remedy: "decision" }} />}>All</Button> : undefined;
  return (
    <Section id="overview-needs" title="Needs you" count={count} action={more}>
      <Card>
        {timed.map((need) => <TimedRow key={need.kind} need={need} phone={phone} />)}
        {drafts.length > 0 && (
          <NeedRow
            leading={<StatusOrb state="needs-you" />}
            title={drafts.length === 1 ? drafts[0].title : `${counted(drafts.length, "fix", "fixes")} to review`}
            line={drafts.length === 1 ? "Ready to review." : drafts.slice(0, 2).map((d) => d.title).join(" · ")}
            phone={phone}
            href={hrefTo("/health", drafts.length === 1 ? { tab: "fixes", fix: drafts[0].id } : { tab: "fixes" })}
            button="Review"
          />
        )}
        {choices.slice(0, TOP).map((row) => (
          <NeedRow key={row.key} leading={<SeverityMark severity={row.group.worst} />} title={groupTitle(row.group)} line={groupLine(row.group)} phone={phone} href={hrefTo("/health", { check: row.key })} button="Choose" />
        ))}
      </Card>
    </Section>
  );
}

/** Something that runs out: what it is, who waits, and how long is left. */
function TimedRow({ need, phone }: { need: TimedNeed; phone: boolean }) {
  const words = timedWords(need, serviceName);
  const clock = useNow(words.deadline !== undefined);
  const left = words.deadline === undefined ? undefined : `${formatPromptCountdown(secondsLeft(words.deadline, clock) * 1000)} left`;
  return <NeedRow leading={<StatusOrb state="needs-you" />} title={words.title} line={words.line} time={left} phone={phone} href={"ask" in words.go ? undefined : hrefTo(words.go.to, words.go.search)} button={words.button} primary />;
}

/** Agents ask: one row for all of it, showing the newest. It comes out when Warpcore takes requests over. */
function AgentsAsk({ phone }: { phone: boolean }) {
  const { asks } = useAgentAsks();
  const first = asks[0];
  if (!first) return null;
  return (
    <Section id="overview-asks" title="Agents ask" count={asks.length}>
      <Card>
        <NeedRow leading={<StatusOrb state="needs-you" />} title={first.title} line={`From ${asker(first)}`} phone={phone} href={hrefTo("/asks")} button={asks.length > 1 ? "See all" : "Review"} />
      </Card>
    </Section>
  );
}

/** Upkeep: the checks that fail, counted by how serious they are. Each bar opens Checks at that level. */
function Upkeep({ data }: { data?: OverviewData }) {
  if (!data) return <LoadingRows n={2} />;
  const counts = severityCounts(forYou(data.issues, data));
  const levels = SEVERITIES.filter((s) => s !== "info");
  const total = levels.reduce((n, s) => n + counts[s], 0);
  const most = Math.max(...levels.map((s) => counts[s]));
  return (
    <Section id="overview-upkeep" title="Upkeep" count={total || undefined} action={<Button variant="ghost" size="sm" nativeButton={false} render={<Link to="/health" />}>All checks</Button>}>
      {total === 0 ? (
        <div className="rule-box rounded-xl bg-surface-raised p-4"><StatusLabel state="done">All checks pass</StatusLabel></div>
      ) : (
        <ul className="rule-box flex flex-col overflow-hidden rounded-xl bg-surface-raised py-2">
          {levels.map((s) => (
            <li key={s}>
              <Link to="/health" search={{ severity: s }} aria-label={`${SEVERITY_MARK[s].word}: ${counts[s]}`} className="type-ui grid min-h-11 grid-cols-[--spacing(28)_minmax(0,1fr)] items-center gap-3 px-4 text-text-body no-underline hover:bg-surface-hover md:min-h-9">
                <span className="flex items-center gap-3">
                  <span className={SEVERITY_MARK[s].critical ? "inline-flex text-critical-text" : "inline-flex"}><Icon name={SEVERITY_MARK[s].icon} /></span>
                  {SEVERITY_MARK[s].word}
                </span>
                <span className="grid items-center gap-2" style={{ gridTemplateColumns: `minmax(0, ${counts[s]}fr) auto minmax(0, ${most - counts[s]}fr)` }}>
                  <span aria-hidden className="h-3.5 rounded-e-sm bg-viz-series-1" />
                  <span>{counts[s].toLocaleString("en-US")}</span>
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </Section>
  );
}

/** What the workspace holds: three places, each with its number. */
function Workspace({ data, phone }: { data?: OverviewData; phone: boolean }) {
  const skills = useQuery(skillsQuery);
  const harnesses = useQuery(harnessesQuery);
  if (!data) return null;
  const tiles: { icon: IconName; label: string; n?: number; href: string }[] = [
    { icon: "skill-level", label: "Skills", n: skills.data?.length, href: "/skills" },
    { icon: "book", label: "Knowledge", n: data.coverage.files, href: "/library" },
    { icon: "flow", label: "Harnesses", n: harnesses.data?.harnesses.length, href: "/harnesses" },
  ];
  return (
    <Section id="overview-workspace" title="Workspace">
      <ul className="grid grid-cols-3 gap-3">
        {tiles.map((t) => (
          <li key={t.label} className="min-w-0">
            <Link to={t.href as never} className="rule-box flex h-full flex-col gap-1 rounded-xl bg-surface-raised px-4 py-3 text-text-body no-underline hover:bg-surface-hover">
              <span className="type-ui flex items-center gap-2 text-text-secondary">{!phone && <Icon name={t.icon} />}{t.label}</span>
              <span className="type-ui">{t.n === undefined ? "…" : t.n.toLocaleString("en-US")}</span>
            </Link>
          </li>
        ))}
      </ul>
    </Section>
  );
}

/** The right column: today's activity, the last session, the projects. */
function Side() {
  return (
    <div className="flex min-w-0 flex-col gap-8">
      <ActivityToday />
      <Projects />
    </div>
  );
}

/** A row of activity in words. */
function activityWords(r: Activity): string {
  switch (r.kind) {
    case "override":
      return "You let a change through a gate";
    case "fix": {
      const j = r.job as unknown as { state: string; drafted: number; files: number };
      return j.state === "running" ? `An agent is drafting fixes for ${counted(j.files, "file")}` : `An agent drafted ${j.drafted} of ${counted(j.files, "fix", "fixes")}`;
    }
    case "tool": {
      const j = r.job as unknown as { tool: string; run: string; state: string; passed?: boolean };
      const name = HEALTH_TOOLS.find((h) => h.tool === j.tool && h.run === j.run)?.label ?? `${j.tool} ${j.run}`;
      return j.state === "running" ? `${name} is running` : `${name} ${j.passed ? "passed" : "failed"}`;
    }
    case "check": {
      const c = r.run as unknown as { critical: number; high: number };
      const n = c.critical + c.high;
      return n ? `Checks ran: ${counted(n, "issue")} critical or high` : "Checks ran: nothing critical or high";
    }
  }
}

/** Activity // today: today's rows of History (Y-22), four at most; ALL opens History. */
function ActivityToday() {
  const { rows, reading } = useActivity();
  const today = since(rows, startOfDay(Date.now()));
  return (
    <section aria-labelledby="overview-activity" className="flex flex-col">
      <AppFrameInset><SectionHeader id="overview-activity" title="Today" count={reading ? undefined : today.length} action={<Button variant="ghost" size="sm" nativeButton={false} render={<Link to="/history" />}>All</Button>} /></AppFrameInset>
      {reading ? (
        <LoadingRows n={2} />
      ) : today.length === 0 ? (
        <AppFrameInset><p className="type-caption py-3 text-text-secondary">Nothing yet today.</p></AppFrameInset>
      ) : (
        <ol className="flex flex-col">
          {today.slice(0, 4).map((r) => (
            <LogRow key={r.id} render={<li />} time={clock(r.at)} dateTime={new Date(r.at).toISOString()}>
              {activityWords(r)}
            </LogRow>
          ))}
        </ol>
      )}
    </section>
  );
}

/** The five batons changed last; ALL opens Projects. */
function Projects() {
  const projects = useQuery(projectsQuery);
  const list = projects.data ?? [];
  return (
    <section aria-labelledby="overview-projects" className="flex flex-col">
      <AppFrameInset><SectionHeader id="overview-projects" title="Projects" count={projects.data ? list.length : undefined} action={<Button variant="ghost" size="sm" nativeButton={false} render={<Link to="/projects" />}>All</Button>} /></AppFrameInset>
      {!projects.data ? (
        <LoadingRows n={3} />
      ) : list.length === 0 ? (
        <AppFrameInset><p className="type-caption py-3 text-text-secondary">No projects yet.</p></AppFrameInset>
      ) : (
        <ol className="flex flex-col">
          {list.slice(0, 5).map((p) =>
            // A log line on a desktop, as the column draws Activity; a row a finger can hit on a phone.
            <ListRow
              key={p.path}
              render={<li />}
              leading={<Icon name="folder" />}
              title={p.title}
              meta={says(p.fields.next_action) ? `Next: ${plain(lead(steps(p.fields.next_action)[0]?.text ?? p.fields.next_action!, 80).lead)}` : <ClockTime at={p.modified * 1000} />}
              metaStyle="label"
              mainRender={<Link to="/projects" search={{ project: p.path }} />}
            />,
          )}
        </ol>
      )}
    </section>
  );
}

function LoadingRows({ n }: { n: number }) {
  return (
    <div className="flex flex-col" aria-hidden>
      {Array.from({ length: n }, (_, i) => <Skeleton key={i} variant="row" />)}
    </div>
  );
}
