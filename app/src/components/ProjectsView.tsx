import { useEffect, useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { AdaptiveMenuItem, AppFrameColumn, AppFrameInset, Banner, EmptyState, FieldRow, ListRow, SearchField, SectionHeader, Skeleton, StatusOrb, toast, useAppFrame } from "@unicron/ui";
import { DetailActions, DetailColumn, ListDetail, NothingChosen, useBlockInHead, useCopyItemLink, ViewsRow } from "@/shared/list-detail";
import type { Tab } from "@/places/projects/route";
import { count3 } from "@/places/checks/model";
import { hrefTo } from "@/shell/nav";
import { BATON_ORDER } from "@/components/Inspector";
import { PlaceHead } from "@/shared/PlaceHead";
import { NewProject } from "@/places/projects/NewProject";
import brand from "@brand/brand.json";
import {
  Badge, Button, buttonVariants, Checkbox, Dialog, DialogBody, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
  Icon, type IconName, Input, Label, NativeSelect,
  NativeSelectOption, Spinner, Textarea, ToggleGroup, ToggleGroupItem, cn,
} from "@unicron/ui";
import { CopyLink } from "@/components/DetailSheet";
import { Diff } from "@/components/Diff";
import { changedOn } from "@/shared/format";
import { TitleBarDragStrip } from "@/components/TitleBar";
import {
  api, connectionsQuery, fileQuery, openUrl, overviewQuery, parseDiff, pastQuery, projectsQuery, ticketsQuery, workQuery, worklistQuery,
  type Ask, type Asks, type Before, type Connection, type CopyReport, type DecisionDraft, type SyncReport, type Moment, type Note, type OrderEntry, type Project, type ProjectWork, type RunAsk, type SavedProposal, type SessionRow, type Ticket, type WorkItem, type WorkList,
} from "@/lib/engine";
import { arrive } from "@/lib/arrive";
import { fieldItem, fieldKey, fieldLine } from "@/lib/links";
import { remember } from "@/lib/palette";
import { ago, composePrompt, gist, longTermIndex, recall, says } from "@/lib/resume";
import { Lead, Rich } from "@/components/Rich";
import { RunSheet, ToolRow } from "@/components/HarnessesView";
import { DocSheet } from "@/components/DocSheet";
import { isWeb, linkWords, refLabel } from "@/lib/refs";
import { harnessesQuery, type HarnessProposal, type RunRow } from "@/lib/harnesses";
import { type Home, homeCount, homes, WORKSPACE_ENTRY } from "@/lib/harness-summary";
import { ClockTime } from "@/shared/ClockTime";
import { AskAbout } from "@/shared/AskAbout";
import { projectChecksQuery } from "@/lib/engine";
import type { FindingAsk } from "@/generated/FindingAsk";

/** Days after which a baton counts as stale. */
const STALE_DAYS = 14;

const personaLabel = (p: string | null) => (p ? p[0].toUpperCase() + p.slice(1) : "Other");

/**
 * Projects (Sean's review, F9): a list on the left, grouped by persona when there's more than one
 * (by recency when there's one), and the chosen project on the right: where it left off, its whole
 * history as one timeline, what it connects to, and Resume.
 */
export function ProjectsView() {
  const { project, resume, item, tab } = useSearch({ from: "/projects" });
  const navigate = useNavigate({ from: "/projects" });
  const batons = useQuery(projectsQuery);
  const list = useMemo(() => batons.data ?? [], [batons.data]);
  // Asks that belong to no project wait in the Workspace entry, at the top (plan 14 §12.3).
  const harnesses = useQuery(harnessesQuery);
  const where = harnesses.data ? homes(harnesses.data, list.map((p) => p.path)) : null;
  const onWorkspace = project === WORKSPACE_ENTRY;
  const frame = useAppFrame();
  // Beside the list the newest project shows until you pick another; where the detail is pushed,
  // only what the address names opens (Y-17, 4.0: list and detail are pushed screens below 824).
  const named = onWorkspace ? undefined : list.find((p) => p.path === project);
  const selected = named ?? (frame.split && !onWorkspace ? list[0] : undefined);
  useEffect(() => {
    if (selected) remember({ kind: "project", id: selected.path, label: selected.title });
  }, [selected]);
  const [making, setMaking] = useState(false);
  const pick = (p: string) => void navigate({ search: { project: p }, replace: frame.split });
  const head = <PlaceHead overline={batons.data ? `Projects · ${count3(list.length)}` : "Projects"} title="Projects" count={batons.data ? list.length : undefined} waiting={useBlockInHead()} actions={<Button variant="secondary" onClick={() => setMaking(true)}>New project</Button>} />;
  const form = making && <NewProject onOpenChange={setMaking} />;
  if (list.length === 0) {
    return (
      <AppFrameColumn>
        {head}
        {form}
        <AppFrameInset>
          {batons.isPending ? (
            <Skeleton variant="row" />
          ) : (
            <EmptyState overline="Projects · 0" title="No baton found in this workspace." body="A project appears here once its folder has a SESSION-STATE.md." />
          )}
        </AppFrameInset>
      </AppFrameColumn>
    );
  }
  return (
    <ListDetail
      label="Projects"
      thing="a project"
      open={!!named || onWorkspace}
      onBack={() => void navigate({ search: (prev) => ({ ...prev, project: undefined, item: undefined, resume: undefined }) })}
      list={
        <>
          {head}
          {form}
          <ProjectList
            list={list}
            selected={onWorkspace ? WORKSPACE_ENTRY : selected?.path}
            workspace={where ? homeCount(where.workspace) : undefined}
            waiting={(path) => { const h = where?.projects.get(path); return h ? homeCount(h) : 0; }}
            onPick={pick}
          />
        </>
      }
      detail={
        <>
          {onWorkspace && <WorkspaceDetail home={where?.workspace} loading={harnesses.isPending} error={harnesses.isError ? String(harnesses.error) : undefined} />}
          {selected && (
            <ProjectDetail
              key={selected.path}
              project={selected}
              item={item}
              tab={tab}
              startResume={!!resume}
              onResumeStarted={() => navigate({ search: (prev) => ({ ...prev, resume: undefined }), replace: true })}
            />
          )}
          {!selected && !onWorkspace && (
            <AppFrameInset>
              <NothingChosen section="Projects" thing="a project" />
            </AppFrameInset>
          )}
        </>
      }
    />
  );
}

/**
 * The list (canvas v66): one compact row per project, its state as a mark and a few words: what
 * waits for you, else when its baton last changed. A baton untouched for more than STALE_DAYS has
 * the idle ring. The Workspace entry stands apart at the top; a find field shows once the list is
 * long. Projects group under a header per persona when there is more than one.
 */
function ProjectList({ list, selected, workspace, waiting, onPick }: {
  list: Project[]; selected?: string; workspace?: number; waiting: (path: string) => number; onPick: (path: string) => void;
}) {
  const frame = useAppFrame();
  const [find, setFind] = useState("");
  const now = Date.now() / 1000;
  const q = find.trim().toLowerCase();
  const shown = list.filter((p) => !q || p.title.toLowerCase().includes(q) || p.path.toLowerCase().includes(q));
  // Grouped by persona only when there's more than one; groups follow their newest project.
  const personas = [...new Set(list.map((p) => p.persona))];
  const groups: [string | null, Project[]][] =
    personas.length > 1 ? personas.map((persona): [string | null, Project[]] => [persona, shown.filter((p) => p.persona === persona)]).filter(([, ps]) => ps.length > 0) : [[null, shown]];
  return (
    <nav aria-label="Projects" className="flex flex-col pb-8">
      {list.length > 8 && (
        <AppFrameInset>
          <div className="pb-4">
            <SearchField label="Find a project" value={find} onValueChange={setFind} />
          </div>
        </AppFrameInset>
      )}
      {!q && (
        <ul className="flex flex-col pb-4">
          <ListRow
            render={<li />}
            size="compact"
            leading={<StatusOrb size="sm" state={workspace ? "needs-you" : "done"} />}
            title="Workspace"
            status={workspace ? `${workspace} waiting` : undefined}
            selected={frame.split && selected === WORKSPACE_ENTRY}
            onClick={() => onPick(WORKSPACE_ENTRY)}
          />
        </ul>
      )}
      <div className="flex flex-col gap-4">
        {groups.map(([persona, ps]) => (
          <section key={persona ?? "all"} aria-label={personas.length > 1 ? personaLabel(persona) : "All projects"} className="flex flex-col">
            {personas.length > 1 && (
              <AppFrameInset>
                <SectionHeader title={personaLabel(persona)} count={ps.length} />
              </AppFrameInset>
            )}
            <ul className="flex flex-col">
              {ps.map((p) => {
                const stale = now - p.modified > STALE_DAYS * 86400;
                const n = waiting(p.path);
                return (
                  <ListRow
                    key={p.path}
                    render={<li />}
                    size="compact"
                    leading={<StatusOrb size="sm" state={n > 0 ? "needs-you" : stale ? "idle" : "done"} label={n > 0 ? undefined : stale ? `Quiet for more than ${STALE_DAYS} days` : undefined} />}
                    title={p.title}
                    status={n > 0 ? `${n} waiting` : <ClockTime at={p.modified * 1000} />}
                    selected={frame.split && selected === p.path}
                    onClick={() => onPick(p.path)}
                  />
                );
              })}
            </ul>
          </section>
        ))}
      </div>
      {shown.length === 0 && (
        <AppFrameInset>
          <EmptyState overline="Projects · 0" title="No project matches." body={`Nothing is called “${find.trim()}”.`} />
        </AppFrameInset>
      )}
    </nav>
  );
}

function ProjectDetail({ project, item, tab, startResume, onResumeStarted }: { project: Project; item?: string; tab?: Tab; startResume: boolean; onResumeStarted: () => void }) {
  const past = useQuery(pastQuery(project.path));
  const links = useQuery(connectionsQuery(project.path));
  const work = useQuery(workQuery(project.path));
  const findings = work.data?.reports.reduce((n, r) => n + r.collisions.length, 0);
  // A link's item (D107): one of the baton's fields, or a line on the project's status page.
  const field = item !== undefined && (fieldKey(item) in project.fields || item === "last-action");
  const statusPage = links.data?.find((c) => c.kind === "status")?.url ?? undefined;
  useEffect(() => {
    if (item) arrive(item);
  }, [item, project.path]);
  const overview = useQuery(overviewQuery);
  const [resuming, setResuming] = useState(false);
  // The palette's ⌘↵ arrives as `resume` in the address: open the dialog once the past is read.
  useEffect(() => {
    if (startResume && !past.isPending) {
      setResuming(true);
      onResumeStarted();
    }
  }, [startResume, past.isPending, onResumeStarted]);
  const [tickets, setTickets] = useState<Ticket[]>([]);
  const moments = past.data?.moments ?? [];
  const r = recall(project, moments);
  const toggleTicket = (t: Ticket, on: boolean) => setTickets((ts) => (on ? [...ts, t] : ts.filter((x) => x.url !== t.url)));
  const workspace = overview.data?.workspace;
  const link = { to: "/projects", search: { project: project.path, item: undefined }, webPath: project.path };
  const copy = useCopyItemLink(link);
  return (
    <DetailColumn
      overline={["Project", project.persona ? personaLabel(project.persona) : undefined, `Baton changed ${changedOn(project.modified)}`].filter(Boolean).join(" · ")}
      title={project.title}
      link={link}
      ownPhoneActions
      menu={statusPage ? <AdaptiveMenuItem icon="launch" onSelect={() => open(statusPage)}>Open the status page</AdaptiveMenuItem> : undefined}
    >
      <div className="flex flex-col gap-6">
        <div className="flex flex-col">
          <p className="type-meta min-w-0 truncate pt-2 font-mono text-text-label" title={project.path}>{project.path}</p>
          {/* The action row stands under the head (Y-17, part 2): the project is long, and Resume is why you came. */}
          <DetailActions
            subject={project.title}
            primary={{ label: "Resume", icon: "play", onSelect: () => setResuming(true), disabled: past.isPending, short: "Resume" }}
            onCopyLink={copy}
          />
        </div>

        {/* The project's views (canvas v66): what it knows now, what it touches, and how it got here. */}
        <ViewsRow<"brains" | Tab>
          label={`${project.title}'s views`}
          views={[{ id: "brains", label: "Brains" }, { id: "files", label: "Files", count: links.data?.length || undefined }, { id: "history", label: "History" }]}
          clears={["item"]}
        />

        {tab === undefined && (
          <div className="@container"><div className="grid grid-cols-1 items-start gap-8 @[56rem]:grid-cols-2">
            <div className="flex min-w-0 flex-col gap-8">
              {item && !field && <ProjectStatusEntry item={item} page={statusPage} loading={links.isPending} />}
              <Fold
                title="Live handoff"
                action={<Button variant="ghost" size="sm" nativeButton={false} render={<a href={hrefTo("/library", { file: project.path })} />}>Open baton</Button>}
              >
                <NowRows project={project} />
              </Fold>
              {work.data?.order && work.data.work ? (
                // The checklist is the work list: its items and their asks are one list (plan 14 §12.4).
                <Fold title="Work" count={(work.data.work.items.filter((i) => i.next).length + (work.data.asks ? needing(work.data.asks.asks).length : 0) + work.data.runs.length) || undefined}>
                  <ChecklistSection project={project} work={work.data} list={work.data.work} order={work.data.order} />
                </Fold>
              ) : (
                <>
                  <Fold title="Asks" count={work.data?.asks ? needing(work.data.asks.asks).length || undefined : undefined}>
                    <AsksSection project={project} work={work.data} loading={work.isPending} />
                  </Fold>
                  <Fold title="Work" count={work.data?.work?.items.filter((i) => i.next).length || undefined}>
                    <WorkSection project={project} work={work.data} loading={work.isPending} />
                  </Fold>
                </>
              )}
            </div>
            <div className="flex min-w-0 flex-col gap-8">
              <Fold title="Active work" count={findings || undefined}>
                <ActiveWork work={work.data} loading={work.isPending} error={work.isError ? String(work.error) : undefined} />
              </Fold>
              <Fold title="Memory" count={past.data?.notes.length || undefined}>
                <Notes notes={past.data?.notes ?? []} />
              </Fold>
            </div>
          </div>
          </div>
        )}

        {tab === "files" && (
          <Fold title="Connections" count={links.data?.length}>
            <Connections links={links.data} loading={links.isPending} chosen={tickets} onTicket={toggleTicket} />
          </Fold>
        )}

        {tab === "history" && (
          <>
            <LastTime project={project} loading={past.isPending} r={r} />
            <Fold title="Timeline" count={past.data ? moments.length : undefined}>
              {past.isPending ? (
                <Skeleton variant="row" />
              ) : past.isError ? (
                <Banner tone="critical" title="Couldn't read the project's history" body={String(past.error)} />
              ) : (
                <Timeline moments={moments} index={longTermIndex(project, moments)} />
              )}
            </Fold>
          </>
        )}
      </div>

      <ResumeDialog
        open={resuming}
        onOpenChange={setResuming}
        project={project}
        moments={moments}
        tickets={tickets}
        folders={[
          ...(links.data ?? []).filter((c) => c.kind === "checkout" && c.path).map((c) => ({ label: `${c.label} (${c.path})`, path: c.path! })),
          ...(workspace ? [{ label: `The workspace (${workspace})`, path: workspace }] : []),
        ]}
      />
    </DetailColumn>
  );
}

/** One of the project's sections (canvas v66): a section header, with its count and one action, over what it holds. */
function Fold({ title, count, action, children }: { title: string; count?: number; action?: React.ReactNode; children: React.ReactNode }) {
  return (
    <section aria-label={title} className="flex flex-col gap-3">
      <SectionHeader title={title} count={count} action={action} />
      {children}
    </section>
  );
}

/**
 * "Now" (Y-17, part 5): one Field Row per baton field, in the workspace's order (D57). A field that
 * says nothing is left out. Each row is a place a link lands (`item=next-action`), with its own
 * Copy link; the web form is the baton's line on GitHub.
 */
function NowRows({ project }: { project: Project }) {
  const frame = useAppFrame();
  const queries = useQueryClient();
  const lineOf = (key: string) => async () => {
    const text = (await queries.fetchQuery(fileQuery(project.path))).file?.text;
    return text ? fieldLine(text, key) : undefined;
  };
  const known = new Set(BATON_ORDER.map(([k]) => k));
  const rest = Object.keys(project.fields).filter((k) => !known.has(k));
  const pairs: [string, string][] = [...BATON_ORDER, ...rest.map((k): [string, string] => [k, k.replaceAll("_", " ")])].filter(
    ([k]) => k !== "last_action" && says(project.fields[k]),
  );
  if (pairs.length === 0) return <p className="type-body text-text-label">The baton's fields are all empty.</p>;
  return (
    <div className="rule-box flex flex-col rounded-xl bg-surface-raised px-4 py-1">
      {pairs.map(([k, label]) => (
        <FieldRow
          key={k}
          size={frame.phone ? "stacked" : "default"}
          label={label}
          data-item={fieldItem(k)}
          action={<CopyLink path={project.path} line={lineOf(k)} extra={{ project: project.path, item: fieldItem(k) }} label={`Copy a link to “${label}”`} />}
        >
          <Rich text={project.fields[k]} className="type-body type-measure block whitespace-pre-wrap" />
        </FieldRow>
      ))}
    </div>
  );
}

/**
 * A link to a line on the project's status page (D107): the item isn't in the app, so this says
 * where it is and opens it there, at its anchor.
 */
function ProjectStatusEntry({ item, page, loading }: { item: string; page?: string; loading: boolean }) {
  return (
    <div data-item={item}>
      <Banner
        tone="info"
        title={`This link points to ${item} on the project's status page.`}
        body={!loading && !page ? "The project has no published status page." : undefined}
        action={page ? <Button variant="ghost" size="sm" onClick={() => open(`${page}#${encodeURIComponent(item)}`)}>Open it there</Button> : undefined}
      />
    </div>
  );
}

/**
 * "Last time" (F9; Y-17, part 4): where the project left off, in the lead role, three lines; who
 * and when; the detail; then where it was heading and its next action as Field Rows.
 */
function LastTime({ project, loading, r }: { project: Project; loading: boolean; r: ReturnType<typeof recall> }) {
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const [more, setMore] = useState(false);
  const long = (r.detail?.length ?? 0) > 240 || (r.what?.length ?? 0) > 160;
  return (
    <section aria-label="Last time" data-item={fieldItem("last_action")} className="flex flex-col gap-3">
      {/* The title is just above, so the label doesn't repeat it (F24). */}
      <p className="type-overline text-text-label" title={`Last time on ${project.title}`}>Last time</p>
      {loading ? (
        <Skeleton variant="row" />
      ) : (
        <>
          <p className={cn("type-lead type-measure break-words", !more && "line-clamp-3")}>{r.what ? <Rich text={r.what} /> : "No history entry yet."}</p>
          {(r.when || r.who) && <p className="type-meta text-text-label">{[r.when && ago(r.when), r.who].filter(Boolean).join(" · ")}</p>}
          {r.detail && <p className={cn("type-body type-measure whitespace-pre-wrap break-words", !more && "line-clamp-3")}><Rich text={r.detail} /></p>}
          {long && (
            <span>
              <Button variant="link" size="sm" aria-expanded={more} onClick={() => setMore(!more)}>{more ? "Show less" : "Show rest"}</Button>
            </span>
          )}
          {(r.heading || r.next) && (
            <div className="flex flex-col pt-3">
              {r.heading && <FieldRow size={size} label="Where it was heading"><Lead text={r.heading} max={180} /></FieldRow>}
              {r.next && <FieldRow size={size} label="Next action"><Lead text={r.next} max={180} /></FieldRow>}
            </div>
          )}
        </>
      )}
    </section>
  );
}

const KIND: Record<string, { label: string; icon: IconName }> = {
  session: { label: "Session", icon: "chat" },
  history: { label: "History", icon: "recently-viewed" },
  commit: { label: "Baton commit", icon: "commit" },
};

/** The project's whole past, newest first, grouped by month; commits fold away unless asked for. */
/**
 * The memory tiers (decision-memory-tiers): the Live handoff above is current; these are recent
 * (the baton's own history, the session log), long-term (split-off history, the archive) and the
 * record (the baton's commits).
 */
const TIER: Record<string, { label: string; icon: IconName; where: string }> = {
  recent: { label: "Recent", icon: "time", where: "the baton's history and the session log" },
  "long-term": { label: "Long-term", icon: "folder", where: "history/ by month, and the session-log archive" },
  record: { label: "Record", icon: "commit", where: "every commit to the baton" },
};

function Timeline({ moments, index }: { moments: Moment[]; index?: string }) {
  const [tiers, setTiers] = useState<string[]>(["recent", "long-term"]);
  const [limit, setLimit] = useState(40);
  const counts = (k: string) => moments.filter((m) => m.tier === k).length;
  const shown = moments.filter((m) => tiers.includes(m.tier));
  const months = new Map<string, Moment[]>();
  for (const m of shown.slice(0, limit)) {
    const key = m.date ? m.date.slice(0, 7) : "Undated";
    months.set(key, [...(months.get(key) ?? []), m]);
  }
  const oldest = [...moments].reverse().find((m) => m.date)?.date;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <ToggleGroup spacing={0} variant="outline" multiple aria-label="Memory tiers to show" value={tiers} onValueChange={(v: string[]) => setTiers(v)}>
          {(["recent", "long-term", "record"] as const).map((k) => (
            <ToggleGroupItem key={k} value={k} title={TIER[k].where}>
              <Icon name={TIER[k].icon} /> {TIER[k].label} <span className="tabular-nums">{counts(k)}</span>
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        {oldest && <span className="type-meta text-muted-foreground">Back to {oldest.slice(0, 10)}</span>}
      </div>
      <p className="type-support type-measure">
        Current is the Live handoff, above. Recent is {TIER.recent.where}; long-term is {TIER["long-term"].where}
        {index && <> (<span className="font-mono break-all">{index}</span>)</>}; the record is {TIER.record.where}.
      </p>
      {shown.length === 0 ? (
        <p className="text-sm text-muted-foreground">Nothing in these tiers yet.</p>
      ) : (
        [...months.entries()].map(([month, ms]) => (
          <section key={month} aria-label={month}>
            <h3 className="type-overline pb-2 text-muted-foreground">
              {month === "Undated" ? month : new Date(`${month}-15T12:00:00`).toLocaleDateString(undefined, { year: "numeric", month: "long" })}
            </h3>
            <ol className="relative ml-2 flex flex-col border-l">
              {ms.map((m, i) => <MomentRow key={`${m.source}-${m.date}-${i}`} m={m} />)}
            </ol>
          </section>
        ))
      )}
      {shown.length > limit && (
        <div>
          <Button variant="ghost" onClick={() => setLimit(limit + 80)}>
            Show older <span className="text-muted-foreground tabular-nums">{(shown.length - limit).toLocaleString()} more</span>
          </Button>
        </div>
      )}
    </div>
  );
}

function MomentRow({ m }: { m: Moment }) {
  const [open, setOpen] = useState(false);
  const k = KIND[m.kind] ?? KIND.history;
  const text = m.kind === "session" ? gist(m, 4000) : m.body;
  return (
    <li className="relative pb-4 pl-5 last:pb-0">
      <span aria-hidden className={cn("absolute top-0.5 -left-[9px] flex size-[17px] items-center justify-center rounded-full border bg-background type-meta", m.kind === "commit" ? "text-muted-foreground" : "text-foreground")}>
        <Icon name={k.icon} />
      </span>
      <div className="flex flex-col gap-0.5">
        <p className="flex flex-wrap items-baseline gap-x-2 text-xs text-muted-foreground">
          <span className="tabular-nums">{m.date ? m.date.slice(0, 10) : "Undated"}</span>
          <span>{k.label}</span>
          <span>· {TIER[m.tier]?.label ?? m.tier}</span>
          {m.agent && <span className="break-words">{m.agent}</span>}
        </p>
        <p className={cn("break-words", m.kind === "commit" ? "type-support" : "text-sm font-medium")}>{m.title}</p>
        {text && (
          <>
            <p className={cn("type-support whitespace-pre-wrap break-words", !open && "line-clamp-2")}>{text}</p>
            {text.length > 160 && (
              <button type="button" className="self-start text-xs text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none" aria-expanded={open} onClick={() => setOpen(!open)}>
                {open ? "Show less" : "Show all"}
              </button>
            )}
          </>
        )}
        <p className="font-mono type-meta break-all text-muted-foreground">
          {m.source}
          {m.commit && ` · ${m.commit.slice(0, 7)}`}
        </p>
      </div>
    </li>
  );
}

const LINK_ICON: Record<string, IconName> = { status: "list--checked", github: "code", gitlab: "code", bitbucket: "code", jira: "ticket", linear: "ticket", checkout: "folder" };
const LINK_KIND: Record<string, string> = { status: "Published", github: "GitHub", gitlab: "GitLab", bitbucket: "Bitbucket", jira: "Jira", linear: "Linear", checkout: "On this device" };

const open = (url: string) => void openUrl(url).catch((e) => toast.error(String(e)));

const isOpen = (i: WorkItem) => i.status === "open" || i.status === "doing" || i.status === "waiting";

const ITEM_MARK: Record<string, { icon: IconName; words: string }> = {
  done: { icon: "checkmark--outline", words: "Done" },
  dropped: { icon: "error", words: "Dropped" },
  waiting: { icon: "hourglass", words: "Waiting" },
  doing: { icon: "in-progress", words: "In progress" },
  open: { icon: "radio-button", words: "Open" },
};

/**
 * The project's work list (plan 13, W2): the checklist, or a repository's open issues read through
 * gh when asked. Next items lead; each says what it waits on and how many wait on it. Adding an item
 * and updating the baton's next-items view are proposals: the diff shows first, then Apply.
 */
function WorkSection({ project, work, loading }: { project: Project; work?: ProjectWork; loading: boolean }) {
  const [askedGithub, setAskedGithub] = useState(false);
  const repo = work?.tracker.kind === "github" ? work.tracker.label : null;
  const gh = useQuery({ ...worklistQuery(repo ?? ""), enabled: askedGithub && !!repo });
  if (loading) return <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading the work list…</p>;
  if (!work) return null;
  const t = work.tracker;
  if (t.kind !== "checklist" && t.kind !== "github") {
    return <p className="text-sm text-muted-foreground">{TRACKER_KIND[t.kind] ?? t.kind} leads this project's work ({t.why}) Reading it in Synapse comes with Stage 4's sign-in.</p>;
  }
  const list = t.kind === "checklist" ? work.work : gh.data;
  return (
    <div className="flex flex-col gap-4">
      {t.kind === "github" && !askedGithub && (
        <div className="flex flex-wrap items-center gap-2">
          <p className="min-w-0 flex-1 text-sm">The open issues in <span className="font-mono break-all">{repo}</span> are this project's work list.</p>
          <Button variant="outline" onClick={() => setAskedGithub(true)}><Icon name="download" /> Read them with gh</Button>
        </div>
      )}
      {t.kind === "github" && askedGithub && gh.isPending && <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Asking GitHub…</p>}
      {t.kind === "github" && gh.isError && <p className="text-sm text-danger-text">{String(gh.error)}</p>}
      {list && <WorkItems list={list} asks={work.asks?.asks ?? []} />}
      {list && (
        <ViewUpdate project={project} hasView={work.has_view} repo={repo} />
      )}
      {t.kind === "checklist" && <AddWorkForm project={project} list={list ?? null} />}
    </div>
  );
}

/**
 * One checklist in working order (plan 14 §12.4, A6.3): the work items in the list's order, each
 * open ask right above the first item it holds up, asks that hold up nothing at the end of their
 * goal, and an ask moved to the top of its goal when a running session would reach what it holds
 * up. Answering is still a proposal: the diff first, then Apply.
 */
function ChecklistSection({ project, work, list, order }: { project: Project; work: ProjectWork; list: WorkList; order: OrderEntry[] }) {
  const [openRun, setOpenRun] = useState<string | null>(null);
  const harnesses = useQuery(harnessesQuery);
  const mine = harnesses.data ? homes(harnesses.data, [project.path]).projects.get(project.path) : undefined;
  const runs = new Map(work.runs.map((r) => [r.run, r]));
  const items = new Map(list.items.map((i) => [i.id ?? `line:${i.line}`, i]));
  const asks = new Map((work.asks?.asks ?? []).map((a) => [a.id ?? `line:${a.line}`, a]));
  const goals = new Map(list.goals.map((g) => [g.id, g.title]));
  // Findings only the owner can settle (L3.9), each a `check` row at the end of the order.
  const checks = new Map(work.checks.map((c) => [c.id, c]));
  // Rows under one goal sit together; the service already put them in order.
  const groups: { goal: string | null; rows: OrderEntry[] }[] = [];
  for (const e of order) {
    const last = groups.at(-1);
    if (last && last.goal === e.goal) last.rows.push(e);
    else groups.push({ goal: e.goal, rows: [e] });
  }
  const closed = (work.asks?.asks ?? []).filter((a) => a.status !== "open");
  if (order.length === 0) {
    return (
      <div className="flex flex-col gap-4">
        <p className="text-sm text-muted-foreground">No items yet. Add the first one below; it starts the checklist beside the baton.</p>
        <AddWorkForm project={project} list={list} />
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-5">
      {groups.map((g, n) => (
        <section key={`${g.goal ?? "none"}-${n}`} aria-label={g.goal ? goals.get(g.goal) ?? g.goal : "Not in a goal"} className="flex flex-col gap-2">
          {(g.goal || list.goals.length > 0) && <h4 className="type-meta text-muted-foreground">{g.goal ? goals.get(g.goal) ?? g.goal : "Not in a goal"}</h4>}
          <ul className="flex flex-col gap-2.5">
            {g.rows.map((e) => {
              if (e.kind === "item") {
                const i = items.get(e.id);
                return i ? <WorkRow key={`item-${e.id}`} item={i} /> : null;
              }
              if (e.kind === "run") {
                const r = runs.get(e.id);
                return r ? <RunAskRow key={`run-${e.id}`} r={r} blocks={r.item ? items.get(r.item)?.title ?? r.item : null} before={e.before} onOpen={() => setOpenRun(r.run)} /> : null;
              }
              if (e.kind === "check") {
                const c = checks.get(e.id);
                return c ? <CheckAskRow key={`check-${e.id}`} ask={c} /> : null;
              }
              const a = asks.get(e.id);
              return a ? <AskRow key={`ask-${e.id}`} project={project} ask={a} work={work} before={e.before} inList /> : null;
            })}
          </ul>
        </section>
      ))}
      {mine && mine.proposals.length > 0 && <HarnessChanges proposals={mine.proposals} />}
      <InPlaceRun run={openRun} onClose={() => setOpenRun(null)} />
      {closed.length > 0 && (
        <details className="text-sm">
          <summary className="cursor-pointer text-muted-foreground">Answered and dropped asks ({closed.length})</summary>
          <ul className="mt-2 flex flex-col gap-3">{closed.map((a) => <AskRow key={a.id ?? a.line} project={project} ask={a} work={work} />)}</ul>
        </details>
      )}
      <Problems problems={[...list.problems, ...(work.asks?.problems ?? [])]} />
      {work.asks && <AsksViewUpdate project={project} hasView={work.has_asks_view} />}
      {work.asks && <AskCopies project={project} asks={work.asks} />}
      <ViewUpdate project={project} hasView={work.has_view} repo={null} />
      <AddWorkForm project={project} list={list} />
      <p className="text-xs text-muted-foreground">
        From <span className="font-mono break-all">{list.from}</span>{work.asks && <> and <span className="font-mono break-all">{work.asks.from}</span></>}. An ask sits above the first item it holds up, so you answer it before that work starts.
        {work.decisions ? <> A decision's answer goes into <span className="font-mono break-all">{work.decisions.file}</span>{work.decisions.place === "checkout" ? " in the project's repository" : ""}.</> : null}
      </p>
    </div>
  );
}

/**
 * A harness run held for your decision, as an ask in its project (plan 14 §12.3, Q7): read from the
 * run record, never copied into the asks file. Deciding opens the run's sheet here.
 */
function RunAskRow({ r, blocks, before, onOpen }: { r: RunAsk; blocks: string | null; before?: Before | null; onOpen: () => void }) {
  const facts = [
    "Decide",
    `${r.criteria.length === 1 ? "1 criterion" : `${r.criteria.length} criteria`} of ${r.harness}`,
    r.age_days == null ? null : r.age_days === 0 ? "today" : r.age_days === 1 ? "1 day" : `${r.age_days} days`,
    blocks && `blocks ${blocks}`,
  ].filter(Boolean);
  return (
    <li className="flex items-start gap-2 border-l-2 border-foreground/40 pl-2 text-sm">
      <span className="mt-0.5 text-muted-foreground"><Icon name="scales" /></span>
      <div className="flex min-w-0 flex-1 flex-col gap-1.5">
        <p>
          <span className={cn("break-words", !r.task && "italic")}>A run waits for your decision: {r.task || "no task given"}</span>
          <span className="block text-xs text-muted-foreground">{facts.join(" · ")}</span>
        </p>
        {before && <BeforeNote before={before} title={blocks ?? before.item} />}
        <div>
          <Button variant="outline" onClick={onOpen}><Icon name="scales" /> Decide</Button>
        </div>
      </div>
    </li>
  );
}

/**
 * A finding only the project's owner can settle (L3.9), as a row of its checklist: the check's own
 * words and what would settle it. Nobody answers it; it closes by itself once the check stops
 * finding it. "Ask about this" hands the question to a chat app, about what the address shows (the
 * project, or the whole workspace in the Workspace entry).
 */
function CheckAskRow({ ask }: { ask: FindingAsk }) {
  const facts = [
    ask.kind === "decide" ? "Decide" : "To do",
    ask.age_days == null ? null : ask.age_days === 0 ? "since today" : ask.age_days === 1 ? "1 day" : `${ask.age_days} days`,
    ask.refs.length > 0 ? ask.refs.join(", ") : null,
  ].filter(Boolean);
  return (
    <li className="flex items-start gap-2 border-l-2 border-foreground/40 pl-2 text-sm">
      <span className="mt-0.5 text-muted-foreground"><Icon name="rule" /></span>
      <div className="flex min-w-0 flex-1 flex-col gap-1.5">
        <p>
          <span className="break-words">{ask.question}</span>
          <span className="block text-xs text-muted-foreground">{ask.fix}</span>
          <span className="block text-xs break-all text-muted-foreground">{facts.join(" · ")}</span>
        </p>
        <div>
          <AskAbout variant="outline" question={`${ask.question} ${ask.fix}`} />
        </div>
      </div>
    </li>
  );
}

/** Findings that belong to no one project (a file loose in the projects area): they wait in the Workspace entry. */
function LooseChecks() {
  const q = useQuery(projectChecksQuery());
  const loose = (q.data?.projects ?? []).flatMap((p) => p.asks).filter((a) => !a.project);
  if (loose.length === 0) return null;
  return (
    <section aria-label="Files outside every project" className="flex flex-col gap-2">
      <h3 className="type-section-title">Files outside every project</h3>
      <ul className="flex flex-col gap-2.5">{loose.map((a) => <CheckAskRow key={a.id} ask={a} />)}</ul>
    </section>
  );
}

/** A run's sheet, opened over the project rather than on Harnesses, so you stay where you are. */
function InPlaceRun({ run, onClose }: { run: string | null; onClose: () => void }) {
  const q = useQuery(harnessesQuery);
  const r: RunRow | undefined = run ? q.data?.runs.find((x) => x.run === run) : undefined;
  useEffect(() => {
    if (run && q.data && !r) toast.error("That run is older than the ones Harnesses keeps at hand. Open it from Harnesses → Recent runs.");
  }, [run, q.data, r]);
  return <RunSheet r={r} h={q.data?.harnesses.find((h) => h.id === r?.harness)} proposals={q.data?.proposals ?? []} onClose={onClose} />;
}

/** Harness changes against a harness this place's runs use: each waits for your review in Health. */
function HarnessChanges({ proposals, section }: { proposals: HarnessProposal[]; section?: boolean }) {
  return (
    <div className="flex flex-col gap-2">
      {section ? <h3 className="type-section-title">Harness changes waiting for your review</h3> : <h4 className="type-meta text-muted-foreground">Harness changes waiting for your review</h4>}
      <ul className="flex flex-col gap-2">
        {proposals.map((p) => (
          <li key={p.id} className="flex items-start gap-2 border-l-2 border-foreground/40 pl-2 text-sm">
            <span className="mt-0.5 text-muted-foreground"><Icon name="test-tool" /></span>
            <span className="min-w-0 flex-1 break-words">{p.title.replace(/^⚑\s*/, "")}</span>
            <Link to="/health" search={{ tab: "fixes", fix: p.id }} className={cn(buttonVariants({ variant: "outline" }))}>Review</Link>
          </li>
        ))}
      </ul>
    </div>
  );
}

/**
 * The Workspace entry (plan 14 §12.3, A6.4): what waits for you that belongs to no one project. A
 * check tool waiting for your trust, a run the gate couldn't place in a project, and a harness
 * change no project's runs use. Each is decided here, as on Harnesses.
 */
function WorkspaceDetail({ home, loading, error }: { home?: Home; loading: boolean; error?: string }) {
  const [openRun, setOpenRun] = useState<string | null>(null);
  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6 p-6">
      <header className="flex flex-col gap-1">
        <h2 className="type-page-title">Workspace</h2>
        <p className="text-sm text-muted-foreground">What waits for you that belongs to no one project. Asks for a project are in that project, beside its work.</p>
      </header>
      {loading && <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading what waits…</p>}
      {error && <p className="text-sm text-danger-text">Couldn't read the harnesses: {error}</p>}
      {home && homeCount(home) === 0 && <p className="text-sm text-muted-foreground">Nothing is waiting for you here.</p>}
      {home && home.decisions.length > 0 && (
        <section aria-label="Runs with no project" className="flex flex-col gap-2">
          <h3 className="type-section-title">Runs with no project</h3>
          <p className="text-xs text-muted-foreground">The gate couldn't tell which project these runs were for, so their decisions wait here.</p>
          <ul className="flex flex-col gap-2.5">
            {home.decisions.map(({ run: r, criteria }) => (
              <li key={r.run} className="flex items-start gap-2 border-l-2 border-foreground/40 pl-2 text-sm">
                <span className="mt-0.5 text-muted-foreground"><Icon name="scales" /></span>
                <div className="flex min-w-0 flex-1 flex-col gap-1.5">
                  <p>
                    <span className={cn("break-words", !r.task && "italic")}>{r.task || "A run with no task given"}</span>
                    <span className="block text-xs text-muted-foreground">Decide · {criteria.length === 1 ? "1 criterion" : `${criteria.length} criteria`} of {r.harness} · <ClockTime at={r.at} /></span>
                  </p>
                  <div><Button variant="outline" onClick={() => setOpenRun(r.run)}><Icon name="scales" /> Decide</Button></div>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
      {home && home.untrusted.length > 0 && (
        <section aria-label="Checks waiting for your trust" className="flex flex-col gap-2">
          <h3 className="type-section-title">Checks waiting for your trust</h3>
          <ul className="divide-y rounded-lg border bg-card">{home.untrusted.map((t) => <ToolRow key={t.tool} t={t} />)}</ul>
        </section>
      )}
      {home && home.proposals.length > 0 && <HarnessChanges proposals={home.proposals} section />}
      <LooseChecks />
      <InPlaceRun run={openRun} onClose={() => setOpenRun(null)} />
    </div>
  );
}

/** Why an ask moved up: a running session will reach what it holds up. */
function BeforeNote({ before: b, title }: { before: Before; title: string }) {
  const how = b.why === "is on it" ? "That session is working on it now." : b.why === "claimed it" ? "That session claimed it." : `That session ${b.why}, which this item will change too.`;
  return (
    <p className="flex items-start gap-1.5 rounded-md bg-message-warning px-2 py-1 text-xs text-message-warning-ink">
      <Icon name="warning--alt" data-icon="inline-start" />
      <span><span className="font-medium">Answer before <span className="font-mono">{b.label}</span> reaches “{title}”.</span> {how}</span>
    </p>
  );
}

function WorkItems({ list, asks = [] }: { list: WorkList; asks?: Ask[] }) {
  if (list.items.length === 0) {
    return <p className="text-sm text-muted-foreground">{list.source === "github" ? "No open issues." : "No items yet. Add the first one below; it starts the checklist beside the baton."}</p>;
  }
  // Next first, then the rest by how live they are, each group in the list's own order.
  const stage = (i: WorkItem) => (i.next ? 0 : ({ open: 1, doing: 1, waiting: 2, done: 3, dropped: 4 } as Record<string, number>)[i.status] ?? 1);
  const ordered = list.items.map((i, n) => ({ i, n })).sort((a, b) => stage(a.i) - stage(b.i) || a.n - b.n).map((x) => x.i);
  return (
    <div className="flex flex-col gap-2">
      <ul className="flex flex-col gap-1.5">
        {ordered.map((i) => <WorkRow key={`${i.id ?? i.title}-${i.line}`} item={i} asks={asks.filter((a) => a.status === "open" && !!i.id && a.blocks.includes(i.id))} />)}
      </ul>
      <Problems problems={list.problems} />
      <p className="text-xs text-muted-foreground">From <span className="font-mono break-all">{list.from}</span>. Next items lead: open, with nothing left to wait on.</p>
    </div>
  );
}

function WorkRow({ item: i, asks = [] }: { item: WorkItem; asks?: Ask[] }) {
  const mark = ITEM_MARK[i.status] ?? ITEM_MARK.open;
  const facts = [
    i.next ? "Next" : mark.words,
    i.blocked_by.length > 0 && `waits on ${i.blocked_by.join(", ")}`,
    i.dependents > 0 && `${i.dependents} ${i.dependents === 1 ? "item waits" : "items wait"} on it`,
    i.ask && `asks ${i.ask}`,
  ].filter(Boolean);
  return (
    <li className={cn("flex items-start gap-2 text-sm", !isOpen(i) && "text-muted-foreground")}>
      <span className={cn("mt-0.5", i.next ? "text-foreground" : "text-muted-foreground")}><Icon name={i.next ? "arrow--right" : mark.icon} /></span>
      <span className="min-w-0 flex-1">
        {i.url ? (
          <button type="button" className="text-left break-words text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none" onClick={() => open(i.url!)}>{i.title}</button>
        ) : (
          <span className={cn("break-words", i.status === "done" && "line-through")}>{i.title}</span>
        )}
        {i.id && <span className="ml-2 font-mono text-xs text-muted-foreground">{i.id}</span>}
        <span className="block text-xs text-muted-foreground">
          {facts.join(" · ")}
          {asks.map((a) => (
            <span key={a.id ?? a.line} className="block">
              <Icon name={a.kind === "wait" ? "hourglass" : "help"} data-icon="inline-start" /> {a.kind === "wait" ? `Waits on ${a.who ?? "someone outside"}` : `Waits on an ask${a.who ? ` for ${a.who}` : ""}`}: {a.question}
            </span>
          ))}
          {i.pr && <> · <button type="button" className="text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none" onClick={() => open(i.pr!.startsWith("http") ? i.pr! : `https://github.com/${i.pr!.replace("#", "/pull/")}`)}>PR {i.pr.replace(/^https:\/\/github.com\//, "")}</button></>}
        </span>
      </span>
    </li>
  );
}

function Problems({ problems }: { problems: WorkList["problems"] }) {
  return (
    <>
      {problems.map((p) => (
        <p key={p.what} className={cn("flex items-start gap-1.5 rounded-md px-2 py-1 text-xs", p.level === "error" ? "bg-danger-surface text-danger-text" : p.level === "warning" ? "bg-message-warning text-message-warning-ink" : "text-muted-foreground")}>
          <Icon name={p.level === "error" ? "warning" : p.level === "warning" ? "warning--alt" : "information"} data-icon="inline-start" />
          <span><span className="font-medium">{p.level === "error" ? "Error: " : p.level === "warning" ? "Warning: " : "Note: "}</span>{p.what}</span>
        </p>
      ))}
    </>
  );
}

const ASK_KIND: Record<string, { label: string; icon: IconName }> = {
  decide: { label: "Decide", icon: "direction--fork" },
  answer: { label: "Answer", icon: "help" },
  do: { label: "Do", icon: "task" },
  wait: { label: "Waiting outside", icon: "hourglass" },
};

/** The open asks that need a person, as the baton's view orders them: blocking work first, then the oldest. */
function needing(asks: Ask[]): Ask[] {
  return asks
    .map((a, n) => ({ a, n }))
    .filter(({ a }) => a.status === "open" && a.kind !== "wait")
    .sort((x, y) => Number(x.a.blocks.length === 0) - Number(y.a.blocks.length === 0) || (x.a.since ?? "9999").localeCompare(y.a.since ?? "9999") || x.n - y.n)
    .map(({ a }) => a);
}

const age = (a: Ask) => (a.age_days == null ? null : a.age_days === 0 ? "asked today" : a.age_days === 1 ? "1 day" : `${a.age_days} days`);

/**
 * The project's asks (plan 14, A2): questions waiting on a person, from asks.md beside the baton.
 * Answering here is your own answer, quoted word for word. A decision's answer also gets the
 * decision log's next number and its row. Every change is a proposal: the diff first, then Apply.
 */
function AsksSection({ project, work, loading }: { project: Project; work?: ProjectWork; loading: boolean }) {
  if (loading) return <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading the asks…</p>;
  if (!work) return null;
  const asks = work.asks;
  if (!asks) {
    return <p className="text-sm text-muted-foreground">No asks file yet. When an agent or you file a question with <span className="font-mono">sy asks add</span>, it starts <span className="font-mono">asks.md</span> beside the baton, and it shows here.</p>;
  }
  const needs = needing(asks.asks);
  const waiting = asks.asks.filter((a) => a.status === "open" && a.kind === "wait");
  const closed = asks.asks.filter((a) => a.status !== "open");
  return (
    <div className="flex flex-col gap-4">
      {needs.length === 0 ? (
        <p className="text-sm text-muted-foreground">Nothing is waiting on your answer.</p>
      ) : (
        <ul className="flex flex-col gap-3">{needs.map((a) => <AskRow key={a.id ?? a.line} project={project} ask={a} work={work} />)}</ul>
      )}
      {waiting.length > 0 && (
        <div className="flex flex-col gap-2">
          <p className="type-meta text-muted-foreground">Waiting on someone outside</p>
          <ul className="flex flex-col gap-3">{waiting.map((a) => <AskRow key={a.id ?? a.line} project={project} ask={a} work={work} />)}</ul>
        </div>
      )}
      {closed.length > 0 && (
        <details className="text-sm">
          <summary className="cursor-pointer text-muted-foreground">Answered and dropped ({closed.length})</summary>
          <ul className="mt-2 flex flex-col gap-3">{closed.map((a) => <AskRow key={a.id ?? a.line} project={project} ask={a} work={work} />)}</ul>
        </details>
      )}
      <Problems problems={asks.problems} />
      <AsksViewUpdate project={project} hasView={work.has_asks_view} />
      <AskCopies project={project} asks={asks} />
      <p className="text-xs text-muted-foreground">From <span className="font-mono break-all">{asks.from}</span>.{work.decisions ? <> A decision's answer goes into <span className="font-mono break-all">{work.decisions.file}</span>{work.decisions.place === "checkout" ? " in the project's repository" : ""}.</> : " No decision log is named, so a decision's answer is recorded here only."}</p>
    </div>
  );
}

function AskRow({ project, ask: a, work, before, inList }: { project: Project; ask: Ask; work: ProjectWork; before?: Before | null; inList?: boolean }) {
  const [mode, setMode] = useState<"answer" | "drop" | null>(null);
  const [proposal, setProposal] = useState<SavedProposal | null>(null);
  const [decision, setDecision] = useState<DecisionDraft | null>(null);
  const kind = ASK_KIND[a.kind] ?? { label: a.kind, icon: "help" as IconName };
  const [doc, setDoc] = useState<string | null>(null);
  const titles = new Map((work.work?.items ?? []).map((i) => [i.id, i.title]));
  const facts = [
    kind.label,
    a.who && (a.kind === "wait" ? `on ${a.who}` : `for ${a.who}`),
    a.status === "open" ? age(a) : a.status,
    a.blocks.length > 0 && `blocks ${a.blocks.map((b) => titles.get(b) ?? b).join(", ")}`,
  ].filter(Boolean);
  const done = () => { setProposal(null); setDecision(null); setMode(null); };
  return (
    <li className={cn("flex items-start gap-2 text-sm", a.status !== "open" && "text-muted-foreground", inList && "border-l-2 border-foreground/40 pl-2")}>
      <span className="mt-0.5 text-muted-foreground"><Icon name={a.status === "open" ? kind.icon : a.status === "dropped" ? "error" : "checkmark--outline"} /></span>
      <div className="flex min-w-0 flex-1 flex-col gap-1.5">
        <p>
          <span className={cn("break-words", a.status === "dropped" && "line-through")}>{linkWords(a.question)}</span>
          {a.id && <span className="ml-2 font-mono text-xs text-muted-foreground">{a.id}</span>}
          <span className="block text-xs text-muted-foreground">{facts.join(" · ")}</span>
        </p>
        {before && <BeforeNote before={before} title={titles.get(before.item) ?? before.item} />}
        {a.refs.length > 0 && (
          <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
            <span>About:</span>
            {a.refs.map((r) => (
              <button
                key={r}
                type="button"
                onClick={() => (isWeb(r) ? open(r) : setDoc(r))}
                className="inline-flex items-center gap-1 font-mono text-primary-text underline-offset-2 outline-none hover:underline focus-visible:underline"
                title={isWeb(r) ? `Opens ${r} in your browser` : `Opens ${r} here, at its place`}
              >
                <Icon name={isWeb(r) ? "launch" : "document"} data-icon="inline-start" />
                {refLabel(r)}
              </button>
            ))}
          </p>
        )}
        <DocSheet project={project.path} reference={doc} onClose={() => setDoc(null)} />
        {a.status === "open" && a.options.length > 0 && (
          <p className="text-xs text-muted-foreground">Options: {a.options.join(" · ")}{a.rec && <> — recommended: <span className="text-foreground">{a.rec}</span></>}</p>
        )}
        {a.answer && (
          <blockquote className="border-l-2 pl-2 text-xs break-words">
            “{a.answer}” <span className="text-muted-foreground">— {a.by}{a.via ? `, via ${a.via}` : ""}{a.answered ? `, ${a.answered}` : ""}{a.decision ? ` · became ${a.decision}` : ""}</span>
          </blockquote>
        )}
        {a.reason && <p className="text-xs">Dropped: {a.reason}</p>}
        {a.copy && (
          <p className="text-xs">
            <button type="button" onClick={() => open(a.copy!)} className="inline-flex items-center gap-1 text-primary-text underline-offset-2 outline-none hover:underline focus-visible:underline" title={`Opens ${a.copy} in your browser`}>
              <Icon name="launch" data-icon="inline-start" /> Its copy on GitHub
            </button>
          </p>
        )}
        {proposal ? (
          <>
            {decision && <DecisionNote d={decision} />}
            <ProposalReview proposal={proposal} onDone={done} />
          </>
        ) : mode === "answer" ? (
          <AnswerForm project={project} ask={a} onProposed={(p, d) => { setProposal(p); setDecision(d); }} onCancel={() => setMode(null)} />
        ) : mode === "drop" ? (
          <DropForm project={project} ask={a} onProposed={setProposal} onCancel={() => setMode(null)} />
        ) : (
          a.status === "open" && a.id && (
            <div className="flex flex-wrap gap-2">
              <Button variant="outline" onClick={() => setMode("answer")}>
                <Icon name={a.kind === "do" ? "checkmark" : "edit"} /> {a.kind === "do" ? "Mark it done" : a.kind === "wait" ? "Record the reply" : "Answer"}
              </Button>
              <Button variant="ghost" onClick={() => setMode("drop")}>Drop it</Button>
            </div>
          )
        )}
      </div>
    </li>
  );
}

function AnswerForm({ project, ask: a, onProposed, onCancel }: { project: Project; ask: Ask; onProposed: (p: SavedProposal, d: DecisionDraft | null) => void; onCancel: () => void }) {
  const [words, setWords] = useState("");
  const propose = useMutation({
    mutationFn: () => api<{ proposal: SavedProposal; decision: DecisionDraft | null }>("ask_answer", { path: project.path, id: a.id, answer: words }),
    onSuccess: (r) => onProposed(r.proposal, r.decision),
    onError: (e) => toast.error(String(e)),
  });
  const field = `answer-${a.id}`;
  return (
    <form className="flex flex-col gap-2 rounded-md border p-3" onSubmit={(e) => { e.preventDefault(); if (words.trim()) propose.mutate(); }}>
      <Label htmlFor={field}>{a.kind === "do" ? "What was done" : a.kind === "wait" ? `${a.who ?? "Their"} reply` : "Your answer"}</Label>
      {a.options.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {a.options.map((o) => (
            <Button key={o} type="button" variant={words === o ? "default" : "outline"} onClick={() => setWords(o)}>{o}{o === a.rec ? " (recommended)" : ""}</Button>
          ))}
        </div>
      )}
      <Textarea id={field} value={words} onChange={(e) => setWords(e.target.value)} placeholder={a.options.length > 0 ? "Pick an option, or say it in your own words" : "In your own words"} rows={2} />
      <p className="text-xs text-muted-foreground">
        Recorded word for word as {a.kind === "wait" ? `${a.who}'s` : "your"} answer, given here in the app.{a.kind === "decide" ? " A decision also gets the log's next number and its row." : ""} You see the change before anything is written.
      </p>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={!words.trim() || propose.isPending}><Icon name="checkmark" /> Propose it</Button>
        <Button type="button" variant="ghost" onClick={onCancel}>Cancel</Button>
      </div>
    </form>
  );
}

function DropForm({ project, ask: a, onProposed, onCancel }: { project: Project; ask: Ask; onProposed: (p: SavedProposal) => void; onCancel: () => void }) {
  const [reason, setReason] = useState("");
  const propose = useMutation({
    mutationFn: () => api<SavedProposal>("ask_drop", { path: project.path, id: a.id, reason }),
    onSuccess: onProposed,
    onError: (e) => toast.error(String(e)),
  });
  const field = `drop-${a.id}`;
  return (
    <form className="flex flex-col gap-2 rounded-md border p-3" onSubmit={(e) => { e.preventDefault(); if (reason.trim()) propose.mutate(); }}>
      <Label htmlFor={field}>Why drop it?</Label>
      <Input id={field} value={reason} onChange={(e) => setReason(e.target.value)} placeholder="One line; it stays in the file" />
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={!reason.trim() || propose.isPending}>Propose it</Button>
        <Button type="button" variant="ghost" onClick={onCancel}>Cancel</Button>
      </div>
    </form>
  );
}

/** Where a decision's row goes: with the answer when the log is in the workspace, else into the repository by hand. */
function DecisionNote({ d }: { d: DecisionDraft }) {
  if (d.log.place === "workspace") {
    return <p className="text-xs text-muted-foreground">Applying also adds <span className="font-medium text-foreground">{d.id}</span> to <span className="font-mono break-all">{d.log.file}</span>; both files change together, or neither.</p>;
  }
  return (
    <div className="flex flex-col gap-1.5 rounded-md bg-accent p-2 text-xs">
      <p>
        <span className="font-medium">{d.id}</span> is held for this decision. Its log is in the project's repository, <span className="font-mono break-all">{d.log.dir}/{d.log.file}</span>, so the row goes in there through a branch and pull request. Applying below records the answer.
      </p>
      <pre tabIndex={0} className="overflow-x-auto whitespace-pre-wrap break-words font-mono">{d.row}</pre>
      <div>
        <Button variant="outline" onClick={() => void navigator.clipboard.writeText(d.row).then(() => toast("Row copied"), (e) => toast.error(String(e)))}>
          <Icon name="copy" /> Copy the row
        </Button>
      </div>
    </div>
  );
}

/** Asks a copy would be made for: open, with an id, and copied by kind (do → issue; decide and answer → Q&A). */
function wantingCopy(asks: Asks): Ask[] {
  return asks.asks.filter((a) => a.status === "open" && a.id && !a.copy && a.kind !== "wait");
}

/**
 * The asks' copies on GitHub (plan 14 §6, A3), when the asks file's header turns them on. Making
 * copies posts the questions there, so it asks first. Checking reads the copies and lists each
 * answer the ask's own person wrote; you record each one, and it goes through the same review as an
 * answer given here. Anything else they hold is only reported.
 */
function AskCopies({ project, asks }: { project: Project; asks: Asks }) {
  const [confirming, setConfirming] = useState(false);
  const [made, setMade] = useState<{ proposal: SavedProposal | null; report: CopyReport } | null>(null);
  const [synced, setSynced] = useState<SyncReport | null>(null);
  const make = useMutation({
    mutationFn: () => api<{ proposal: SavedProposal | null; report: CopyReport }>("asks_copy", { path: project.path }),
    onSuccess: (r) => { setConfirming(false); setMade(r); },
    onError: (e) => toast.error(String(e)),
  });
  const check = useMutation({
    mutationFn: () => api<SyncReport>("asks_sync", { path: project.path }),
    onSuccess: (r) => (r.found.length === 0 && r.notes.length === 0 ? toast("No new answers on the copies") : setSynced(r)),
    onError: (e) => toast.error(String(e)),
  });
  if (!asks.copies) {
    return (
      <p className="text-xs text-muted-foreground">
        Copies on GitHub are off for this project. To turn them on, add <span className="font-mono">copies="github:owner/name"</span> and <span className="font-mono">logins="you=your-login"</span> to the <span className="font-mono">sy:asks</span> line at the top of <span className="font-mono break-all">{asks.from}</span>.
      </p>
    );
  }
  const repo = asks.copies.replace(/^github:/, "");
  const want = wantingCopy(asks);
  const questions = want.filter((a) => a.kind !== "do").length;
  const tasks = want.length - questions;
  const asksById = new Map(asks.asks.map((a) => [a.id, a]));
  return (
    <div className="flex flex-col gap-2 text-xs">
      <p className="text-muted-foreground">Copies go to <span className="font-mono">{repo}</span> on GitHub. The asks file stays the record; only an answer by the ask's own person is taken from a copy.</p>
      {confirming ? (
        <div className="flex flex-col gap-2 rounded-md border p-3">
          <p>
            This posts {questions > 0 && (questions === 1 ? "1 question as a Q&A discussion" : `${questions} questions as Q&A discussions`)}{questions > 0 && tasks > 0 && " and "}{tasks > 0 && (tasks === 1 ? "1 task as an issue" : `${tasks} tasks as issues`)} to <span className="font-mono">{repo}</span>, where anyone who can see the repository can read them. If Discussions is off there, the questions get no copy.
          </p>
          <div className="flex flex-wrap gap-2">
            <Button disabled={make.isPending} onClick={() => make.mutate()}>{make.isPending ? <Spinner /> : <Icon name="upload" />} Post them</Button>
            <Button variant="ghost" onClick={() => setConfirming(false)}>Cancel</Button>
          </div>
        </div>
      ) : (
        <div className="flex flex-wrap gap-2">
          {want.length > 0 && !made && (
            <Button variant="outline" onClick={() => setConfirming(true)}><Icon name="upload" /> Copy {want.length} ask{want.length === 1 ? "" : "s"} to GitHub</Button>
          )}
          {asks.asks.some((a) => a.copy) && (
            <Button variant="outline" disabled={check.isPending} onClick={() => check.mutate()}>{check.isPending ? <Spinner /> : <Icon name="renew" />} Check the copies for answers</Button>
          )}
        </div>
      )}
      {made && (
        <div className="flex flex-col gap-2">
          {made.report.made.length > 0 && (
            <ul className="flex flex-col gap-1">
              {made.report.made.map((m) => (
                <li key={m.id}><span className="font-mono">{m.id}</span>: {m.kind === "issue" ? "an issue" : "a Q&A discussion"}{m.recorded ? ", made before" : ""} — <button type="button" className="text-primary-text underline-offset-2 hover:underline" onClick={() => open(m.url)}>{m.url.replace("https://github.com/", "")}</button></li>
              ))}
            </ul>
          )}
          {made.report.notes.map((n) => <p key={n} className="text-muted-foreground">{n}</p>)}
          {made.proposal ? <ProposalReview proposal={made.proposal} onDone={() => setMade(null)} /> : <Button variant="ghost" onClick={() => setMade(null)}>Done</Button>}
        </div>
      )}
      {synced && (
        <div className="flex flex-col gap-2 rounded-md border p-3">
          {synced.found.length > 0 ? (
            <ul className="flex flex-col gap-3">
              {synced.found.map((f) => <FoundAnswer key={f.id} project={project} ask={asksById.get(f.id)} found={f} />)}
            </ul>
          ) : (
            <p className="text-muted-foreground">No new answers on the copies.</p>
          )}
          {synced.notes.map((n) => <p key={n} className="text-muted-foreground">{n}</p>)}
          <div><Button variant="ghost" onClick={() => setSynced(null)}>Close</Button></div>
        </div>
      )}
    </div>
  );
}

/** One answer found on a copy: its words, and a click to record them, reviewed like any answer. */
function FoundAnswer({ project, ask, found }: { project: Project; ask?: Ask; found: SyncReport["found"][number] }) {
  const [proposal, setProposal] = useState<SavedProposal | null>(null);
  const [decision, setDecision] = useState<DecisionDraft | null>(null);
  const record = useMutation({
    mutationFn: () => api<{ proposal: SavedProposal; decision: DecisionDraft | null }>("ask_answer", { path: project.path, id: found.id, answer: found.words, via: "github" }),
    onSuccess: (r) => { setProposal(r.proposal); setDecision(r.decision); },
    onError: (e) => toast.error(String(e)),
  });
  return (
    <li className="flex flex-col gap-1.5">
      <p className="break-words">{ask ? linkWords(ask.question) : found.id}</p>
      <blockquote className="border-l-2 pl-2 break-words">“{found.words}” <span className="text-muted-foreground">— {found.by}, on <button type="button" className="text-primary-text underline-offset-2 hover:underline" onClick={() => open(found.url)}>its copy</button></span></blockquote>
      {proposal ? (
        <>
          {decision && <DecisionNote d={decision} />}
          <ProposalReview proposal={proposal} onDone={() => setProposal(null)} />
        </>
      ) : (
        <div><Button variant="outline" disabled={record.isPending} onClick={() => record.mutate()}><Icon name="checkmark" /> Record it</Button></div>
      )}
    </li>
  );
}

function AsksViewUpdate({ project, hasView }: { project: Project; hasView: boolean }) {
  const [proposal, setProposal] = useState<SavedProposal | null>(null);
  const propose = useMutation({
    mutationFn: () => api<SavedProposal | null>("asks_view", { path: project.path }),
    onSuccess: (p) => (p ? setProposal(p) : toast("The baton's open asks are up to date")),
    onError: (e) => toast.error(String(e)),
  });
  if (!hasView) {
    return (
      <div className="flex flex-col gap-1 text-xs text-muted-foreground">
        <p>To show the open asks in the baton, put these two lines where its open decisions should show, once. {brand.name} keeps what's between them current, after you review each change.</p>
        <pre tabIndex={0} className="overflow-x-auto rounded-md bg-accent px-2 py-1 font-mono text-foreground">{"<!-- sy:view open-asks -->\n<!-- /sy:view -->"}</pre>
      </div>
    );
  }
  if (proposal) return <ProposalReview proposal={proposal} onDone={() => setProposal(null)} />;
  return (
    <div>
      <Button variant="outline" disabled={propose.isPending} onClick={() => propose.mutate()}>
        <Icon name="renew" /> Update the baton's open asks
      </Button>
    </div>
  );
}

/** A saved proposal's diff, with Apply and Dismiss: nothing is written until Apply. */
function ProposalReview({ proposal, onDone }: { proposal: SavedProposal; onDone: () => void }) {
  const queries = useQueryClient();
  const settle = useMutation({
    mutationFn: (how: "apply" | "dismiss") => api<SavedProposal>(how, { id: proposal.id }),
    onSuccess: (_, how) => {
      if (how === "apply") {
        toast.success(proposal.title, {
          action: { label: "Undo", onClick: () => void api("undo", { id: proposal.id }).then(() => { toast("Put back as it was"); void queries.invalidateQueries({ queryKey: ["work"] }); }, (e) => toast.error(String(e))) },
        });
      }
      for (const key of ["work", "worklist", "proposals", "overview"]) void queries.invalidateQueries({ queryKey: [key] });
      onDone();
    },
    onError: (e) => toast.error(`Nothing was written: ${String(e)}`),
  });
  return (
    <div className="flex flex-col gap-2 rounded-md border p-3">
      <p className="text-sm font-medium break-words">{proposal.title}</p>
      <p className="text-xs text-muted-foreground break-words">{proposal.why}</p>
      <Diff lines={parseDiff(proposal.diff ?? "")} />
      <div className="flex flex-wrap gap-2">
        <Button disabled={settle.isPending} onClick={() => settle.mutate("apply")}><Icon name="checkmark" /> Apply</Button>
        <Button variant="outline" disabled={settle.isPending} onClick={() => settle.mutate("dismiss")}>Dismiss</Button>
      </div>
    </div>
  );
}

function ViewUpdate({ project, hasView, repo }: { project: Project; hasView: boolean; repo: string | null }) {
  const [proposal, setProposal] = useState<SavedProposal | null>(null);
  const propose = useMutation({
    mutationFn: () => api<SavedProposal | null>("work_view", { path: project.path, ...(repo ? { repo } : {}) }),
    onSuccess: (p) => (p ? setProposal(p) : toast("The baton's next items are up to date")),
    onError: (e) => toast.error(String(e)),
  });
  if (!hasView) {
    return (
      <div className="flex flex-col gap-1 text-xs text-muted-foreground">
        <p>To show the next items in the baton, put these two lines where its next action should show, once. {brand.name} keeps what's between them current, after you review each change.</p>
        <pre tabIndex={0} className="overflow-x-auto rounded-md bg-accent px-2 py-1 font-mono text-foreground">{"<!-- sy:view next-items -->\n<!-- /sy:view -->"}</pre>
      </div>
    );
  }
  if (proposal) return <ProposalReview proposal={proposal} onDone={() => setProposal(null)} />;
  return (
    <div>
      <Button variant="outline" disabled={propose.isPending} onClick={() => propose.mutate()}>
        <Icon name="renew" /> Update the baton's next items
      </Button>
    </div>
  );
}

function AddWorkForm({ project, list }: { project: Project; list: WorkList | null }) {
  const [title, setTitle] = useState("");
  const [needs, setNeeds] = useState("");
  const [goal, setGoal] = useState("");
  const [proposal, setProposal] = useState<SavedProposal | null>(null);
  const propose = useMutation({
    mutationFn: () => api<SavedProposal>("work_add", { path: project.path, title, needs, goal }),
    onSuccess: (p) => setProposal(p),
    onError: (e) => toast.error(String(e)),
  });
  if (proposal) {
    return <ProposalReview proposal={proposal} onDone={() => { setProposal(null); setTitle(""); setNeeds(""); }} />;
  }
  const ids = (list?.items ?? []).filter((i) => i.id && isOpen(i)).map((i) => i.id!);
  return (
    <form
      className="flex flex-col gap-2 rounded-md border p-3"
      onSubmit={(e) => {
        e.preventDefault();
        if (title.trim()) propose.mutate();
      }}
    >
      <p className="text-sm font-medium">Add an item</p>
      <div className="flex flex-col gap-1">
        <Label htmlFor="work-title">What needs doing</Label>
        <Input id="work-title" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="One line" />
      </div>
      <div className="flex flex-wrap gap-3">
        <div className="flex min-w-48 flex-1 flex-col gap-1">
          <Label htmlFor="work-needs">Needs (item ids, comma-separated)</Label>
          <Input id="work-needs" value={needs} onChange={(e) => setNeeds(e.target.value)} placeholder={ids.slice(0, 2).join(", ") || "none"} list="work-ids" />
          <datalist id="work-ids">{ids.map((id) => <option key={id} value={id} />)}</datalist>
        </div>
        {(list?.goals.length ?? 0) > 0 && (
          <div className="flex min-w-48 flex-col gap-1">
            <Label htmlFor="work-goal">Goal</Label>
            <NativeSelect id="work-goal" value={goal} onChange={(e) => setGoal(e.target.value)}>
              <NativeSelectOption value="">The current goal</NativeSelectOption>
              {list!.goals.map((g) => <NativeSelectOption key={g.id} value={g.id}>{g.title}</NativeSelectOption>)}
            </NativeSelect>
          </div>
        )}
      </div>
      <p className="text-xs text-muted-foreground">{brand.name} places it after what it needs, then by goal and age, and shows the change before writing anything.</p>
      <div>
        <Button type="submit" disabled={!title.trim() || propose.isPending}><Icon name="add" /> Propose it</Button>
      </div>
    </form>
  );
}

const FACTOR_LABEL: Record<string, string> = {
  word: "Your word", attended: "Someone is there", critical: "Critical path", goal: "Goal order",
  done: "Close to done", risk: "Work at risk", unreachable: "Can't be paused", first: "First claim",
};
const STATE_ICON: Record<string, IconName> = { active: "radio-button--checked", quiet: "time", lost: "help", ended: "checkmark--outline" };

/**
 * Registered sessions (plan 13, W1): each with its state, what it holds, what's paused for it, and
 * its score's factors in the order they decide. "Put first" is your word (§6.3), a person's click.
 */
function Sessions({ rows, events }: { rows: SessionRow[]; events: ProjectWork["events"] }) {
  const queries = useQueryClient();
  const pin = useMutation({
    mutationFn: ({ id, on }: { id: string; on: boolean }) => api<boolean>("session_pin", { id, on }),
    onSuccess: (_, { on }) => {
      toast.success(on ? "That session goes first now" : "That session no longer goes first");
      void queries.invalidateQueries({ queryKey: ["work"] });
    },
    onError: (e) => toast.error(String(e)),
  });
  if (rows.length === 0) {
    return <p className="text-sm text-muted-foreground">No sessions are registered in these repositories. Agents register through {brand.name}'s hooks (<span className="font-mono">sy sessions hooks</span>) or <span className="font-mono">sy sessions begin</span>.</p>;
  }
  return (
    <section aria-label="Registered sessions" className="flex flex-col gap-2">
      <p className="text-sm font-medium">Sessions</p>
      <ul className="flex flex-col gap-2">
        {rows.map((r) => {
          const s = r.session;
          const live = r.state === "active" || r.state === "quiet";
          return (
            <li key={s.id} className="flex flex-col gap-1.5 rounded-md border p-3 text-sm">
              <div className="flex flex-wrap items-start gap-2">
                <span className="mt-0.5 text-muted-foreground"><Icon name={STATE_ICON[r.state] ?? "help"} /></span>
                <span className="min-w-0 flex-1">
                  <span className="font-mono break-all">{s.id}</span>
                  {s.pinned && <span className="ml-2"><Badge variant="outline">First: your word</Badge></span>}
                  <span className="block text-xs text-muted-foreground break-all">
                    {r.state} · {s.surface}{s.model && ` (${s.model})`} · {s.branch ?? "detached"} · {s.worktree}
                  </span>
                </span>
                {live && (
                  <Button variant="outline" disabled={pin.isPending} onClick={() => pin.mutate({ id: s.id, on: !s.pinned })}>
                    <Icon name={s.pinned ? "pin--filled" : "pin"} /> {s.pinned ? "Don't put first" : "Put first"}
                  </Button>
                )}
              </div>
              {s.item && (
                <p className="text-xs break-words">
                  <span className="font-medium">On {s.rank?.title ?? s.item}</span>
                  <span className="font-mono text-muted-foreground"> {s.item}</span>
                  {s.rank && s.rank.status !== "missing" && (
                    <span className="text-muted-foreground">
                      {" · "}
                      {s.rank.critical === 0 ? "nothing waits on it" : `${s.rank.critical} ${s.rank.critical === 1 ? "item waits" : "items wait"} on it`}
                      {s.rank.goal_index === 0 ? " · in the current goal" : s.rank.goal_index != null ? ` · in a later goal (${s.rank.goal_index + 1} of ${s.rank.goals_open})` : ""}
                    </span>
                  )}
                </p>
              )}
              {r.claims.length > 0 && (
                <p className="text-xs text-muted-foreground break-words">
                  Holds {r.claims.map((c) => (c.kind === "main" ? "main" : `${c.kind} ${c.values.join(", ")}`)).join("; ")}
                </p>
              )}
              {r.paused.map((p) => (
                <p key={p.path} className="flex items-start gap-1.5 rounded-md bg-message-warning px-2 py-1 text-xs text-message-warning-ink">
                  <Icon name="pause--outline" data-icon="inline-start" />
                  <span className="min-w-0 break-words"><span className="font-medium">Writes paused on <span className="font-mono">{p.path}</span>.</span> {p.why}</span>
                </p>
              ))}
              {live && (
                <details className="text-xs">
                  <summary className="cursor-pointer text-muted-foreground">Score, in the order it decides</summary>
                  <ol className="mt-1 flex flex-col gap-0.5 pl-4 list-decimal">
                    {r.score.factors.map((f) => (
                      <li key={f.key}><span className="font-medium">{FACTOR_LABEL[f.key] ?? f.key}:</span> {f.words}</li>
                    ))}
                  </ol>
                </details>
              )}
            </li>
          );
        })}
      </ul>
      {events.length > 0 && (
        <details className="text-xs">
          <summary className="cursor-pointer text-muted-foreground">Recent session events ({events.length})</summary>
          <ul className="mt-1 flex flex-col gap-0.5">
            {events.map((e, i) => (
              <li key={`${e.at}-${i}`} className="break-words">
                <span className="text-muted-foreground tabular-nums"><ClockTime at={e.at * 1000} /></span> · {e.what}
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}

const TRACKER_KIND: Record<string, string> = { ...LINK_KIND, checklist: `${brand.name}'s checklist` };

/**
 * Where the project's work is happening (plan 13, W0): the tracker that leads, every worktree and
 * recent remote branch of its checkouts, and what would collide. Read-only, from git alone. A
 * finding has a glyph and words, never color alone (D84).
 */
function ActiveWork({ work, loading, error }: { work?: ProjectWork; loading: boolean; error?: string }) {
  if (loading) return <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Looking at the project's checkouts…</p>;
  if (error) return <p className="text-sm text-danger-text">{error}</p>;
  if (!work) return null;
  const t = work.tracker;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-start gap-2 text-sm">
        <span className="mt-0.5 text-muted-foreground"><Icon name={t.kind === "checklist" ? "list--checked" : (LINK_ICON[t.kind] ?? "link")} /></span>
        <span className="min-w-0 flex-1">
          <span className="font-medium">Work list: </span>
          {t.url ? (
            <button type="button" className="text-left break-all text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none" onClick={() => open(t.url!)}>
              {t.label}
            </button>
          ) : (
            <span className="break-all">{t.label}</span>
          )}
          <span className="text-muted-foreground"> · {TRACKER_KIND[t.kind] ?? t.kind}</span>
          <span className="block text-xs text-muted-foreground">{t.why}</span>
          {t.unfinished && (
            <span className="mt-1 flex items-start gap-1.5 rounded-md bg-message-warning px-2 py-1 text-xs text-message-warning-ink">
              <Icon name="warning--alt" data-icon="inline-start" /> {t.unfinished}
            </span>
          )}
        </span>
      </div>
      {work.reports.length === 0 && (
        <p className="text-sm text-muted-foreground">No checkout of this project's repositories was found on this device, so there's no work to compare.</p>
      )}
      {work.reports.map((r) => (
        <section key={r.repo} aria-label={`Work in ${r.repo}`} className="flex flex-col gap-3 rounded-md border p-3">
          <p className="text-sm">
            <span className="font-mono break-all">{r.repo}</span>
            <span className="text-muted-foreground"> · compared with {r.base}</span>
          </p>
          {r.collisions.length === 0 ? (
            <p className="flex items-center gap-1.5 text-sm text-positive-text"><Icon name="checkmark--outline" /> Nothing would collide.</p>
          ) : (
            <ul className="flex flex-col gap-2">
              {r.collisions.map((c) => (
                <li key={`${c.kind}-${c.id ?? ""}-${c.places.join()}-${c.files.join()}`} className={cn("flex items-start gap-2 rounded-md px-2 py-1.5 text-sm", c.level === "collision" ? "bg-danger-surface text-danger-text" : "bg-message-warning text-message-warning-ink")}>
                  <Icon name={c.level === "collision" ? "warning" : "warning--alt"} />
                  <span className="min-w-0 flex-1">
                    <span className="font-medium">{c.level === "collision" ? "Collision: " : "Warning: "}</span>
                    <span className="break-words">{c.what}</span>
                    {c.kind !== "same-number" && (
                      <span className="block font-mono text-xs break-all">{c.files.slice(0, 6).join(", ")}{c.files.length > 6 && ` … and ${c.files.length - 6} more`}</span>
                    )}
                    <span className="block text-xs">Move: {c.fix}</span>
                  </span>
                </li>
              ))}
            </ul>
          )}
          <ul className="flex flex-col gap-1">
            {r.places.map((p) => (
              <li key={p.name} className="flex items-start gap-2 text-sm">
                <span className="mt-0.5 text-muted-foreground"><Icon name={p.kind === "remote" ? "cloud" : "folder"} /></span>
                <span className="min-w-0 flex-1">
                  <span className="break-all">{p.name}</span>
                  <span className="block text-xs text-muted-foreground break-all">
                    {p.kind === "remote" ? "Remote branch, no worktree here" : "Worktree"}
                    {` · ${p.ahead} ahead, ${p.behind} behind`}
                    {p.changed.length > 0 && ` · ${p.changed.length} ${p.changed.length === 1 ? "file" : "files"} changed`}
                    {p.uncommitted.length > 0 && ` (${p.uncommitted.length} not committed)`}
                    {p.last_commit && <> · <ClockTime at={p.last_commit} prefix="last commit" /></>}
                  </span>
                </span>
              </li>
            ))}
          </ul>
        </section>
      ))}
      <Sessions rows={work.sessions} events={work.events} />
      {work.unread.map((u) => <p key={u} className="text-xs text-message-warning-ink">Couldn't read {u}</p>)}
      <p className="text-xs text-muted-foreground">Places come from git: worktrees on this device and remote branches with a commit in the last 14 days. Sessions are the agents registered through {brand.name}'s hooks or the sy command; only their writes can be paused.</p>
    </div>
  );
}

/** What the project points at, to open; a GitHub repository's open tickets, to add to a resume. */
function Connections({ links, loading, chosen, onTicket }: {
  links?: Connection[];
  loading: boolean;
  chosen: Ticket[];
  onTicket: (t: Ticket, on: boolean) => void;
}) {
  if (loading) return <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading the project's links…</p>;
  if (!links?.length) return <p className="text-sm text-muted-foreground">No repositories, trackers or tickets found in the baton or README.</p>;
  const repos = [...new Set(links.filter((l) => l.kind === "github" && l.repo).map((l) => l.repo!))];
  return (
    <div className="flex flex-col gap-4">
      <ul className="flex flex-col gap-1">
        {links.map((l) => (
          <li key={`${l.kind}-${l.label}-${l.path ?? ""}`} className="flex items-start gap-2 text-sm">
            <span className="mt-0.5 text-muted-foreground"><Icon name={LINK_ICON[l.kind] ?? "link"} /></span>
            <span className="min-w-0 flex-1">
              {l.url ? (
                <button type="button" className="text-left break-all text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none" onClick={() => open(l.url!)}>
                  {l.label}
                </button>
              ) : (
                <span className="break-all">{l.label}</span>
              )}
              <span className="block text-xs text-muted-foreground break-all">
                {LINK_KIND[l.kind] ?? l.kind}
                {l.path && ` · ${l.path}`}
              </span>
            </span>
          </li>
        ))}
      </ul>
      {repos.map((repo) => <Tickets key={repo} repo={repo} chosen={chosen} onTicket={onTicket} />)}
      <p className="text-xs text-muted-foreground">Read-only: the app opens these, but never works on them. Tickets you tick go into the resume prompt as context.</p>
    </div>
  );
}

function Tickets({ repo, chosen, onTicket }: { repo: string; chosen: Ticket[]; onTicket: (t: Ticket, on: boolean) => void }) {
  const [asked, setAsked] = useState(false);
  const list = useQuery({ ...ticketsQuery(repo), enabled: asked });
  return (
    <section aria-label={`Open tickets in ${repo}`} className="flex flex-col gap-2 rounded-md border p-3">
      <div className="flex flex-wrap items-center gap-2">
        <p className="min-w-0 flex-1 text-sm font-medium break-words">Open issues and pull requests in <span className="font-mono break-all">{repo}</span></p>
        {!asked && (
          <Button variant="outline" onClick={() => setAsked(true)}>
            <Icon name="download" /> Read them with gh
          </Button>
        )}
      </div>
      {asked &&
        (list.isPending ? (
          <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Asking GitHub…</p>
        ) : list.isError ? (
          <p className="text-sm text-danger-text">{String(list.error)}</p>
        ) : list.data.length === 0 ? (
          <p className="text-sm text-muted-foreground">Nothing open.</p>
        ) : (
          <ul className="flex flex-col gap-1.5">
            {list.data.map((t) => {
              const id = `t-${repo}-${t.kind}-${t.number}`;
              return (
                <li key={t.url} className="flex items-start gap-2">
                  <Checkbox id={id} checked={chosen.some((c) => c.url === t.url)} onCheckedChange={(on: boolean) => onTicket(t, on)} />
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <Label htmlFor={id}>
                      <span className="break-words">
                        <span className="text-muted-foreground tabular-nums">{t.kind === "pull" ? "PR" : "#"}{t.number}</span> {t.title}
                      </span>
                    </Label>
                    <span className="text-xs text-muted-foreground">
                      <ClockTime at={t.updated} prefix="updated" />
                      {t.labels.length > 0 && ` · ${t.labels.join(", ")}`}
                    </span>
                  </span>
                  <button type="button" className="text-xs text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none" onClick={() => open(t.url)}>
                    Open
                  </button>
                </li>
              );
            })}
          </ul>
        ))}
    </section>
  );
}

/** What the workspace's shared context files say about the project, each with where it's from. */
function Notes({ notes }: { notes: Note[] }) {
  if (notes.length === 0) return <p className="text-sm text-muted-foreground">The shared context files don't mention this project.</p>;
  return (
    <ul className="flex flex-col gap-3">
      {notes.map((n, i) => (
        <li key={i} className="flex flex-col gap-1">
          <p className="text-xs text-muted-foreground">
            {n.section} · <span className="font-mono">{n.source}</span>
          </p>
          <p className="text-sm whitespace-pre-wrap break-words">{n.text}</p>
        </li>
      ))}
    </ul>
  );
}

/**
 * Resume (F9): the prompt to read and edit, then where it goes: a Claude Code cloud session (the
 * remote agent) or Claude Code here, in the project's folder. Or copy it for any other agent.
 */
function ResumeDialog({ open: isOpen, onOpenChange, project, moments, tickets, folders }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  project: Project;
  moments: Moment[];
  tickets: Ticket[];
  folders: { label: string; path: string }[];
}) {
  const [note, setNote] = useState("");
  const [edited, setEdited] = useState<string | null>(null);
  const [mode, setMode] = useState<"cloud" | "local">("cloud");
  const [folder, setFolder] = useState("");
  const prompt = edited ?? composePrompt(project, moments, tickets, note);
  const cwd = folder || folders[0]?.path || "";
  const launch = useMutation({
    mutationFn: () => api<string>("resume_launch", { mode, cwd, prompt }),
    onSuccess: () => {
      toast.success(mode === "cloud" ? "A cloud session is starting in a terminal window" : "Claude Code is starting in a terminal window");
      onOpenChange(false);
    },
    onError: (e) => toast.error(String(e)),
  });
  return (
    <Dialog open={isOpen} onOpenChange={onOpenChange} closeOnOutsideClick={false}>
      <DialogContent size="lg" beforeContent={<TitleBarDragStrip />}>
        <DialogHeader>
          <DialogTitle>Resume {project.title}</DialogTitle>
          <DialogDescription>
            Read the prompt, change anything, then start an agent with it. {tickets.length > 0 && `${tickets.length} ${tickets.length === 1 ? "ticket is" : "tickets are"} included.`}
          </DialogDescription>
        </DialogHeader>
        <DialogBody>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="resume-note">Anything to add</Label>
            <Input id="resume-note" value={note} onChange={(e) => { setNote(e.target.value); setEdited(null); }} placeholder="Such as “start with the failing test”" />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="resume-prompt">The prompt</Label>
            <Textarea id="resume-prompt" rows={12} value={prompt} onChange={(e) => setEdited(e.target.value)} />
          </div>
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="flex flex-col gap-1.5">
              <Label>Where it goes</Label>
              <ToggleGroup spacing={0} variant="outline" aria-label="Where it goes" value={[mode]} onValueChange={(v: string[]) => v[0] && setMode(v[0] as "cloud" | "local")}>
                <ToggleGroupItem value="cloud"><Icon name="cloud" /> Cloud session</ToggleGroupItem>
                <ToggleGroupItem value="local"><Icon name="terminal" /> Here</ToggleGroupItem>
              </ToggleGroup>
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="resume-folder">In the folder</Label>
              <NativeSelect id="resume-folder" value={cwd} onChange={(e) => setFolder(e.target.value)}>
                {folders.map((f) => <NativeSelectOption key={f.path} value={f.path}>{f.label}</NativeSelectOption>)}
              </NativeSelect>
            </div>
          </div>
          <p className="text-xs text-muted-foreground">
            {mode === "cloud"
              ? "Runs claude --cloud in a terminal window: a Claude Code session in the cloud, on this folder's repository."
              : "Runs claude in a terminal window, in this folder, on this device."}
          </p>
        </DialogBody>
        <DialogFooter>
          <Button
            variant="outline"
            onClick={() => {
              void navigator.clipboard.writeText(prompt);
              toast.success("Prompt copied");
            }}
          >
            <Icon name="copy" /> Copy
          </Button>
          <Button disabled={!cwd || launch.isPending} onClick={() => launch.mutate()}>
            {launch.isPending ? <Spinner /> : <Icon name="play" />} Start
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
