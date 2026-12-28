// Overview, as the approved redesign draws it (canvas v66, board 3 "Overview"): what needs you as
// rows in one neutral card, the workspace's health as four tiles (a state mark and words, no hero
// number), and beside them today's activity and the projects. Only facts the app has read (app
// spec gaps 1, 2, 13, 14); no score the engine does not give.
import brand from "@brand/brand.json";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Button, EmptyState, Icon, ListRow, LogRow, SectionHeader, Skeleton, StatusLabel, StatusOrb, TruncatedText, useAppFrame,
  type IconName, type StatusOrbState,
} from "@unicron/ui";
import { useRemedyContext } from "@/components/Remedies";
import { openApprovals, serviceName } from "@/lib/approvals";
import { projectsQuery, skillsQuery, type OverviewData } from "@/lib/engine";
import { harnessesQuery } from "@/lib/harnesses";
import { counted } from "@/lib/remedy";
import { says } from "@/lib/resume";
import { lead, plain, steps } from "@/lib/rich";
import { HEALTH_TOOLS } from "@/lib/tools";
import { chipCounts, sectionsOf } from "@/places/checks/model";
import { since, startOfDay, type Activity } from "@/shared/activity";
import { useActivity, useNeedsYou } from "@/shared/hooks";
import type { Need } from "@/shared/needs-you";
import { PlaceHead } from "@/shared/PlaceHead";
import { hrefTo } from "@/shell/nav";
import { blockWords } from "@/shell/needs-you-words";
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
        <PlaceHead title="Overview" waiting={false} />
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

/** The main column (canvas v66, board 3): what needs you, then the workspace's health in four tiles. */
function Main({ data, phone }: { data?: OverviewData; phone: boolean }) {
  return (
    <div className="flex min-w-0 flex-col gap-8">
      <NeedsYouList phone={phone} />
      <Health data={data} />
    </div>
  );
}

/** One thing that waits: its words, and the action that opens it. */
function needRow(need: Need) {
  const words = blockWords(need, serviceName);
  const go = words.action.go;
  const button =
    "ask" in go ? (
      <Button variant="secondary" onClick={openApprovals}>{words.action.label}</Button>
    ) : (
      <Button variant="secondary" nativeButton={false} render={<a href={hrefTo(go.to, go.search)} />}>{words.action.label}</Button>
    );
  return (
    <ListRow
      key={need.kind}
      render={<li />}
      leading={<StatusOrb state="needs-you" />}
      title={<TruncatedText lines={2}>{words.body}</TruncatedText>}
      meta={plainMeta(words.title)}
      metaStyle="label"
      action={button}
      href={"ask" in go ? undefined : hrefTo(go.to, go.search)}
      onClick={"ask" in go ? openApprovals : undefined}
    />
  );
}

/** The block's title as a plain meta line: the redesign drops the `//` overline grammar. */
const plainMeta = (t: string) => t.replace(/\s*\/\/\s*/g, " · ");

/**
 * Needs you: every kind that waits on the person, as rows in one card, each with its own action
 * (canvas G8: neutral with a mark, not a yellow fill). On a phone the strip shows the first; the
 * rest are here.
 */
function NeedsYouList({ phone }: { phone: boolean }) {
  const needs = useNeedsYou();
  const rows: Need[] = phone ? needs.rest : [...(needs.first ? [needs.first] : []), ...needs.rest];
  if (rows.length === 0) return null;
  return (
    <section aria-labelledby="overview-needs" className="flex flex-col gap-2">
      <AppFrameInset><SectionHeader id="overview-needs" title="Needs you" count={rows.length} /></AppFrameInset>
      <AppFrameInset><ul className="rule-box flex flex-col rounded-xl bg-surface-raised py-1">{rows.map(needRow)}</ul></AppFrameInset>
    </section>
  );
}

type TileProps = { icon: IconName; label: string; state: StatusOrbState; status: string; meta?: string; href: string };

/** One health tile: the place's icon and name, its state as a mark and words, one line of fact. */
function HealthTile({ icon, label, state, status, meta, href }: TileProps) {
  return (
    <li className="min-w-0">
      <Link
        to={href as never}
        className="rule-box flex h-full flex-col gap-2 rounded-xl bg-surface-raised p-4 text-text-body no-underline hover:bg-surface-hover focus-visible:outline-none"
      >
        <span className="type-ui flex items-center gap-2 text-text-secondary"><Icon name={icon} />{label}</span>
        <StatusLabel state={state}>{status}</StatusLabel>
        {meta && <span className="type-caption text-text-secondary">{meta}</span>}
      </Link>
    </li>
  );
}

/**
 * Health: four tiles, each a link to its place, with only facts the app has read (gaps 1, 2). No
 * hero number and no score: a state mark and words say how each place is doing.
 */
function Health({ data }: { data?: OverviewData }) {
  const { hints, ctx } = useRemedyContext();
  const skills = useQuery(skillsQuery);
  const harnesses = useQuery(harnessesQuery);
  const projects = useQuery(projectsQuery);
  if (!data) return <LoadingRows n={2} />;
  const chips = chipCounts(sectionsOf(data.issues, hints, ctx));
  const urgent = data.issues.filter((i) => (i.severity === "critical" || i.severity === "high") && !(i.check in (data.upkeep ?? {}))).length;
  const proposed = harnesses.data?.proposals.length ?? 0;
  const n = (v: number | undefined, one: string, many?: string) => (v === undefined ? "…" : counted(v, one, many));
  const tiles: TileProps[] = [
    {
      icon: "checkmark--outline", label: "Checks", href: "/health",
      state: chips.failing ? "failed" : "done",
      status: chips.failing ? `${chips.failing} failing` : "All passing",
      meta: urgent ? `${counted(urgent, "issue")} critical or high` : "Nothing critical or high",
    },
    {
      icon: "skill-level", label: "Skills", href: "/skills",
      state: "idle", status: n(skills.data?.length, "skill"),
    },
    {
      icon: "book", label: "Knowledge", href: "/library",
      state: data.coverage.unknown ? "needs-you" : "done",
      status: n(data.coverage.files, "note"),
      meta: data.coverage.unknown ? `${data.coverage.unknown.toLocaleString("en-US")} of unknown kind` : "Every note has a kind",
    },
    {
      icon: "flow", label: "Harnesses", href: "/harnesses",
      state: proposed ? "needs-you" : "idle",
      status: n(harnesses.data?.harnesses.length, "harness", "harnesses"),
      meta: proposed ? `${counted(proposed, "change")} proposed` : projects.data ? `${counted(projects.data.length, "project")} in the workspace` : undefined,
    },
  ];
  return (
    <section aria-labelledby="overview-health" className="flex flex-col gap-2">
      <AppFrameInset><SectionHeader id="overview-health" title="Health" /></AppFrameInset>
      <AppFrameInset>
        <ul className="grid grid-cols-[repeat(auto-fill,minmax(--spacing(40),1fr))] gap-3">
          {tiles.map((t) => <HealthTile key={t.label} {...t} />)}
        </ul>
      </AppFrameInset>
    </section>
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
