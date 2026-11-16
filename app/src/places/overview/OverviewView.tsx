// Overview (drawn: Mobile / 01 `42:45`, Desktop / 01 `43:735`; the parts not drawn: brief Y-06).
// The workspace's health at a glance and what needs the person, with the honest values the app
// spec names (gaps 1, 2, 13, 14): the hero is the count of failing checks that are yours, not a
// score the engine does not give; the metrics' sub-lines are only facts the app has read; the
// activity is today's rows of History. Next steps, the last session and the projects are today's
// Home, moved under the drawn parts. Nothing here is solid but the needs-you block's one action.
import brand from "@brand/brand.json";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Button, EmptyState, ListRow, LogRow, Metric, SectionHeader, Skeleton, TruncatedText, useAppFrame,
} from "@unicron/ui";
import { useState } from "react";
import { useRemedyContext } from "@/components/Remedies";
import { useAccounts, usePersonas } from "@/components/settings/store";
import { openApprovals, serviceName } from "@/lib/approvals";
import { profileQuery, projectsQuery, skillsQuery, type OverviewData, type Project } from "@/lib/engine";
import { harnessesQuery } from "@/lib/harnesses";
import { counted, groupTitle } from "@/lib/remedy";
import { says } from "@/lib/resume";
import { lead, ownerKind, plain, steps } from "@/lib/rich";
import { HEALTH_TOOLS } from "@/lib/tools";
import { chipCounts, metaLine, sectionsOf, shownBy, count3, type Row } from "@/places/checks/model";
import { since, startOfDay, type Activity } from "@/shared/activity";
import { changedOn } from "@/shared/format";
import { useActivity, useNeedsYou } from "@/shared/hooks";
import type { Need } from "@/shared/needs-you";
import { PlaceHead } from "@/shared/PlaceHead";
import { SeverityMark } from "@/shared/severity";
import { useShellActions } from "@/shell/actions";
import { hrefTo } from "@/shell/nav";
import { blockWords } from "@/shell/needs-you-words";
import { WaitingBlock } from "@/shell/WaitingBlock";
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
            <EmptyState tone="critical" overline="Workspace // not read" title="Couldn't read the workspace." body={String(overview.error)} actionLabel="Try again" onAction={() => void overview.refetch()} />
          </AppFrameInset>
        ) : empty ? (
          <AppFrameInset>
            <EmptyState
              overline="Overview // not checked yet"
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

/** The drawn main column: the hero, the metrics, the block, what else waits, failing checks, next steps. */
function Main({ data, phone }: { data?: OverviewData; phone: boolean }) {
  return (
    <div className="flex min-w-0 flex-col gap-8">
      <AppFrameInset><Hero data={data} phone={phone} /></AppFrameInset>
      {!phone && <WorkspaceNumbers data={data} />}
      {/* On a phone what waits is the status strip; on a desktop it is the block, in its drawn place. */}
      {!phone && <WaitingBlock />}
      <WaitingRows />
      <FailingChecks />
      <NextSteps />
    </div>
  );
}

/**
 * The hero (gap 1): the number of failing checks that are yours, the same count as Checks' head
 * and its Failing chip, beside a line that says what it means. There is no score to show.
 */
function Hero({ data, phone }: { data?: OverviewData; phone: boolean }) {
  const { hints, ctx, waiting } = useRemedyContext();
  const { checkAgain } = useShellActions();
  if (!data) return <Skeleton variant="row" />;
  const failing = chipCounts(sectionsOf(data.issues, hints, ctx)).failing;
  const urgent = data.issues.filter((i) => (i.severity === "critical" || i.severity === "high") && !(i.check in (data.upkeep ?? {}))).length;
  const caption = [
    urgent ? `${counted(urgent, "issue")} critical or high.` : "Nothing critical or high.",
    waiting.length ? `${counted(waiting.length, "change")} ${waiting.length === 1 ? "waits" : "wait"} for your review.` : "",
  ].filter(Boolean).join(" ");
  return (
    <section aria-label="Workspace health" className="flex flex-wrap items-end gap-x-8 gap-y-4">
      {/* The hero keeps the two digits Figma draws it with: a display number, not a count in mono (the
          three-digit settlement covers overlines, chips, badges and meta lines). */}
      <Metric size="hero" valueTone="primary" label="Failing checks" value={String(failing).padStart(2, "0")} href={hrefTo("/health")} />
      <div className="flex min-w-0 flex-1 basis-64 flex-col gap-1">
        <p className="type-lead">{failing ? `${counted(failing, "check")} ${failing === 1 ? "fails" : "fail"}.` : "Every check passes."}</p>
        <p className="type-caption text-text-secondary">
          {caption}
          {/* On a desktop "Check again" is in the status line; a phone has none, and its head switches workspace (Y-06). */}
          {phone && (
            <span className="ms-2 inline-flex">
              <Button variant="ghost" size="sm" onClick={checkAgain}>Check again</Button>
            </span>
          )}
        </p>
      </div>
    </section>
  );
}

/** The four drawn metrics, each a link to its place; a sub-line only where it is a fact (Y-06). */
function WorkspaceNumbers({ data }: { data?: OverviewData }) {
  const skills = useQuery(skillsQuery);
  const harnesses = useQuery(harnessesQuery);
  const personas = usePersonas();
  const accounts = useAccounts();
  const n = (v?: number) => (v === undefined ? "—" : v.toLocaleString("en-US"));
  const proposed = harnesses.data?.proposals.length;
  return (
    <div className="grid grid-cols-4 gap-6" role="list" aria-label="The workspace in numbers">
      <div role="listitem"><Metric label="Skills" value={n(skills.data?.length)} href={hrefTo("/skills")} /></div>
      <div role="listitem">
        <Metric label="Knowledge" value={n(data?.coverage.files)} delta={data ? `${count3(data.coverage.typed)} typed${data.coverage.unknown > 0 ? ` // ${count3(data.coverage.unknown)} unknown` : ""}` : undefined} href={hrefTo("/library")} />
      </div>
      <div role="listitem">
        <Metric label="Harnesses" value={n(harnesses.data?.harnesses.length)} delta={proposed ? `${count3(proposed)} proposed` : undefined} href={hrefTo("/harnesses")} />
      </div>
      <div role="listitem">
        <Metric label="Personas" value={n(personas.data?.length)} delta={accounts.data ? `${count3(accounts.data.length)} ${accounts.data.length === 1 ? "account" : "accounts"}` : undefined} href={hrefTo("/personas")} />
      </div>
    </div>
  );
}

/** What waits besides the block's own thing (decisions §2): ordinary rows with secondary buttons. */
function WaitingRows() {
  const needs = useNeedsYou();
  // On a phone the strip shows the first thing; on a desktop the block does. Either way the rest are rows.
  const rows: Need[] = needs.rest;
  if (rows.length === 0) return null;
  return (
    <section aria-labelledby="overview-waiting" className="flex flex-col">
      <AppFrameInset><SectionHeader id="overview-waiting" title="Waiting on you" count={rows.length} /></AppFrameInset>
      <ul className="flex flex-col">
        {rows.map((need) => {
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
              title={<TruncatedText lines={2}>{words.body}</TruncatedText>}
              meta={words.title}
              metaStyle="label"
              // A secondary button at the default 40 on every width (cross-app §2; Synapse 17).
              action={button}
              href={"ask" in go ? undefined : hrefTo(go.to, go.search)}
              onClick={"ask" in go ? openApprovals : undefined}
            />
          );
        })}
      </ul>
    </section>
  );
}

/** "Failing checks": the first three rows of Checks' Failing chip; ALL opens Checks. */
function FailingChecks() {
  const { overview, hints, ctx } = useRemedyContext();
  const data = overview.data;
  const rows: Row[] = data ? shownBy(sectionsOf(data.issues, hints, ctx), "failing").flatMap((s) => s.rows) : [];
  const all = <Button variant="ghost" size="sm" nativeButton={false} render={<Link to="/health" />}>All</Button>;
  return (
    <section aria-labelledby="overview-failing" className="flex flex-col">
      <AppFrameInset><SectionHeader id="overview-failing" title="Failing checks" count={data ? (rows.length > 3 ? `${count3(3)} of ${count3(rows.length)}` : rows.length) : undefined} action={all} /></AppFrameInset>
      {!data ? (
        <LoadingRows n={3} />
      ) : rows.length === 0 ? (
        <AppFrameInset><p className="type-caption py-3 text-text-secondary">Nothing failing.</p></AppFrameInset>
      ) : (
        <ul className="flex flex-col">
          {rows.slice(0, 3).map((row) => (
            <ListRow
              key={row.key}
              render={<li />}
              leading={<SeverityMark severity={row.group.worst} />}
              title={<TruncatedText lines={2}>{groupTitle(row.group)}</TruncatedText>}
              meta={metaLine(row.group)}
              metaStyle="plain"
              mainRender={<Link to="/health" search={{ check: row.key }} />}
            />
          ))}
        </ul>
      )}
    </section>
  );
}

/** One step for the person, from today's Home ranking, minus what the block and the waiting rows show. */
type Step = { key: string; title: string; from: string; who: string; status: string; project: Project; item: string };

function stepsOf(projects: Project[], person: string): Step[] {
  const out: Step[] = [];
  for (const p of projects.slice(0, 6)) {
    const f = p.fields;
    for (const [n, s] of (says(f.next_action) ? steps(f.next_action) : []).entries()) {
      if (ownerKind(s.owner, person) === "you") out.push({ key: `${p.path} next ${n}`, title: plain(lead(s.text, 140).lead), from: p.title, who: "You", status: "", project: p, item: "next-action" });
    }
    if (says(f.blocked_on)) out.push({ key: `${p.path} blocked`, title: plain(lead(f.blocked_on, 140).lead), from: p.title, who: "You", status: "Blocked", project: p, item: "blocked-on" });
    if (says(f.open_decisions)) out.push({ key: `${p.path} decide`, title: plain(lead(f.open_decisions, 140).lead), from: p.title, who: "You", status: "Decide", project: p, item: "open-decisions" });
  }
  return out;
}

function NextSteps() {
  const projects = useQuery(projectsQuery);
  const profile = useQuery(profileQuery);
  const [more, setMore] = useState(false);
  const person = profile.data?.name.split(" ")[0] ?? "";
  const list = stepsOf(projects.data ?? [], person);
  const shown = more ? list : list.slice(0, 3);
  return (
    <section aria-labelledby="overview-next" className="flex flex-col">
      <AppFrameInset>
      <SectionHeader
        id="overview-next"
        title="Next steps"
        count={projects.data ? list.length : undefined}
        action={list.length > 3 ? <Button variant="ghost" size="sm" aria-expanded={more} onClick={() => setMore(!more)}>{more ? "Fewer" : "All"}</Button> : undefined}
      />
      </AppFrameInset>
      {!projects.data ? (
        <LoadingRows n={3} />
      ) : list.length === 0 ? (
        <AppFrameInset><p className="type-caption py-3 text-text-secondary">Nothing waits for you.</p></AppFrameInset>
      ) : (
        <ul className="flex flex-col">
          {shown.map((s) => (
            <ListRow
              key={s.key}
              render={<li />}
              title={<TruncatedText lines={2}>{s.title}</TruncatedText>}
              meta={`${s.from} // ${s.who}`}
              metaStyle="label"
              status={s.status || undefined}
              mainRender={<Link to="/projects" search={{ project: s.project.path, item: s.item } as never} />}
            />
          ))}
        </ul>
      )}
    </section>
  );
}

/** The right column: today's activity, the last session, the projects. */
function Side() {
  return (
    <div className="flex min-w-0 flex-col gap-8">
      <ActivityToday />
      <LastSession />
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
      <AppFrameInset><SectionHeader id="overview-activity" title="Activity // today" count={reading ? undefined : today.length} action={<Button variant="ghost" size="sm" nativeButton={false} render={<Link to="/history" />}>All</Button>} /></AppFrameInset>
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

/** The newest baton's last action and its next steps, as Home's session card had them. */
function LastSession() {
  const projects = useQuery(projectsQuery);
  const profile = useQuery(profileQuery);
  const [open, setOpen] = useState(false);
  const latest = projects.data?.[0];
  if (!latest) return null;
  const person = profile.data?.name.split(" ")[0] ?? "";
  const f = latest.fields;
  const next = says(f.next_action) ? steps(f.next_action).slice(0, 3) : [];
  const happened = says(f.last_action) ? lead(f.last_action, 240) : null;
  return (
    <AppFrameInset>
    <section aria-labelledby="overview-last" className="flex flex-col gap-3">
      <SectionHeader id="overview-last" title="Last session" />
      <p className="type-meta text-text-label">{latest.title} // {changedOn(latest.modified)}</p>
      {happened && (
        <p className="type-body">
          {plain(open || !happened.rest ? f.last_action! : happened.lead)}{" "}
          {happened.rest && <Button variant="link" size="sm" onClick={() => setOpen(!open)}>{open ? "Show less" : "Show rest"}</Button>}
        </p>
      )}
      {next.length > 0 && (
        <ol className="flex flex-col gap-2">
          {next.map((s, n) => (
            <li key={n} className="flex items-baseline gap-2">
              {s.owner && <Badge>{ownerKind(s.owner, person) === "you" ? "You" : ownerKind(s.owner, person) === "agent" ? "Agent" : s.owner}</Badge>}
              <span className="type-body min-w-0">{plain(lead(s.text, 140).lead)}</span>
            </li>
          ))}
        </ol>
      )}
      {!happened && next.length === 0 && <p className="type-caption text-text-secondary">This baton has no last or next action.</p>}
      <span>
        <Button variant="link" size="sm" nativeButton={false} render={<Link to="/projects" search={{ project: latest.path }} />}>Open project</Button>
      </span>
    </section>
    </AppFrameInset>
  );
}

/** The five batons changed last; ALL opens Projects. */
function Projects() {
  const phone = useAppFrame().phone;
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
            phone ? (
              <ListRow key={p.path} render={<li />} title={p.title} meta={<ClockTime at={p.modified * 1000} />} metaStyle="label" mainRender={<Link to="/projects" search={{ project: p.path }} />} />
            ) : (
              <li key={p.path}>
                <LogRow render={<Link to="/projects" search={{ project: p.path }} />} link time={<ClockTime at={p.modified * 1000} />}>
                  {p.title}
                </LogRow>
              </li>
            ),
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
