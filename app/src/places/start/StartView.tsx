// Starting a workspace (Stage L item L6.6; plan 18 §7.2–§7.3, D263): a full window with no sidebar,
// because the workspace doesn't exist yet (SY-80's note).
// - The welcome (SY-80): three ways in (the interview, a starter persona, blank), then import.
// - The starter personas (SY-85): all nine at once, none marked recommended.
// - Blank (SY-86): the skeleton as a small tree, and what each part is for.
// - After a pick: the person's name, then the files and the write (the preview, SY-87, is L6.7).
// - The interview (L6.2, SY-82) and the setup it builds (SY-84) are in InterviewView; its result
//   comes back here as the pick `interview`, named and written like a persona's.
// The engine's `start_options` and `start_plan` (sy_plan::start) give every card, part and count.
//
// Unicron parts the designs use that the code library doesn't have yet: Candidate Card (drawn here
// with Tile), the horizontal Stepper (StepsFolio stands in), Tree Row (ListRow stands in) and the
// Badge's filled style (the Recommended badge draws in the neutral outline).
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import {
  AppLockup, Badge, Button, EmptyState, Icon, ListRow, SectionHeader, Skeleton, StepsFolio, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, TextField, Tile, buttonVariants, cn, useAppFrame,
} from "@unicron/ui";
import { dragRegion, useTitleBar } from "@/components/TitleBar";
import { SpecReview } from "@/components/CreateView";
import type { Placement } from "@/generated/Placement";
import type { SkeletonPart } from "@/generated/SkeletonPart";
import type { StartOptions } from "@/generated/StartOptions";
import type { Spec } from "@/lib/create";
import { api } from "@/lib/engine";
import { counted } from "@/lib/remedy";
import { evidence, index, isPick, partRow, shared } from "@/lib/start";
import { IMPORT_PATH } from "@/places/workspaces/route";
import { Interview, Setup, hasSavedInterview, useInterviewPreview } from "./InterviewView";
import { ResearchStep } from "./ResearchView";
import { PATH, type Search } from "./route";

type StartPlan = {
  spec: Spec;
  persona: string | null;
  named: boolean;
  placements: Placement[];
  skeleton: SkeletonPart[];
  files: { path: string; purpose: string | null; bytes: number }[];
  errors: unknown[];
};

const optionsQuery = { queryKey: ["start_options"], queryFn: () => api<StartOptions>("start_options"), staleTime: Infinity };
const planQuery = (start: string, name = "") => ({
  queryKey: ["start_plan", start, name],
  queryFn: () => api<StartPlan>("start_plan", name ? { start, name } : { start }),
  staleTime: Infinity,
});

export function StartView() {
  const { view, pick }: Search = useSearch({ from: PATH });
  if (view === "personas") return <Personas />;
  if (view === "interview") return <Interview />;
  if (view === "setup") return <Setup />;
  if (view === "research") return <ResearchStep />;
  if (view === "blank") return <Blank />;
  if (view === "preview" && pick) return <Picked pick={pick} />;
  return <Welcome />;
}

/**
 * The window: a 56 px top row (the lockup, where the flow is, one action), the page, a footer. The
 * frame's own page gutters (48 at 1440) hold it; the page adds 72 more, so the content starts at
 * 120 as drawn. With the window buttons over the top row, the lockup starts at 96.
 */
export function Frame({ step, action, footer, children }: { step?: { current: number; total: number; title: string }; action?: React.ReactNode; footer?: React.ReactNode; children: React.ReactNode }) {
  const frame = useAppFrame();
  const own = useTitleBar();
  return (
    <main data-slot="start" className={frame.phone ? "absolute inset-0 flex flex-col overflow-y-auto bg-background" : "col-[1/-1] row-[1/-1] flex min-h-0 flex-col overflow-y-auto bg-background"}>
      <header {...dragRegion(own)} className={`flex h-14 shrink-0 items-center justify-between gap-4 border-b border-line-rule ${frame.phone ? "px-4" : own ? "pl-12" : ""}`}>
        <AppLockup name={brand.name} />
        {step && <div className="hidden sm:block"><StepsFolio current={step.current} total={step.total} title={step.title} /></div>}
        <div className="flex items-center gap-2">{action}</div>
      </header>
      <div className="flex flex-1 flex-col gap-10 px-4 pt-10 pb-8 md:px-18">{children}</div>
      {footer && <footer className="sticky bottom-0 flex min-h-19 shrink-0 flex-wrap items-center gap-3 border-t border-line-rule bg-background px-4 py-4 md:px-18">{footer}</footer>}
    </main>
  );
}

/** A page's head: the overline, the title, one line. */
export function Head({ overline, title, line, hero }: { overline: string; title: string; line: string; hero?: boolean }) {
  return (
    <div className="flex flex-col gap-3">
      <p className="type-overline text-text-label">{overline}</p>
      <h1 className={hero ? "type-display-compact text-text-body" : "type-title text-text-body"}>{title}</h1>
      <p className={hero ? "type-lead text-text-secondary" : "type-body text-text-secondary"}>{line}</p>
    </div>
  );
}

/** One choice in a set (the designs' Candidate Card): its number, name and meta, a badge, two or three lines, one action. */
function Choice({ n, name, meta, badge, lines, action, recommended }: { n: number; name: string; meta: string; badge?: React.ReactNode; lines: string[]; action: React.ReactNode; recommended?: boolean }) {
  return (
    <Tile edge="none" size="compact" selected={recommended}>
      <div className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <span className="type-number-index text-text-label" aria-hidden>{index(n)}</span>
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <h2 className="type-ui-emphasis text-text-body">{name}</h2>
          <p className="type-meta text-text-label">{meta}</p>
        </div>
        {badge}
      </div>
      <ul className="flex flex-col gap-1">
        {lines.map((l) => <li key={l} className="type-caption text-text-secondary">{l}</li>)}
      </ul>
      <div>{action}</div>
      </div>
    </Tile>
  );
}

/** SY-80: three ways in, then import. */
function Welcome() {
  const navigate = useNavigate();
  const options = useQuery(optionsQuery);
  const personas = options.data?.personas.length;
  return (
    <Frame footer={<p className="type-caption text-text-secondary">Nothing is written until you approve the preview.</p>}>
      <div className="flex flex-col gap-10 md:pt-8">
        <Head hero overline="Welcome // Set up a workspace" title="One workspace that every agent reads." line="Choose how to start. You can change anything later." />
        <div className="grid gap-4 md:grid-cols-3">
          <Choice
            n={1} recommended name="Answer a few questions" meta="About 15 minutes · live agent" badge={<Badge>Recommended</Badge>}
            lines={["Builds a setup tailored to your answers", "Asks a follow-up only when an answer is vague", "Can research your public work, with your OK"]}
            action={<Link to={PATH} search={{ view: "interview" }} className={cn(buttonVariants({}))}>{hasSavedInterview() ? "Continue the interview" : "Start the interview"}</Link>}
          />
          <Choice
            n={2} name="Pick a starter persona" meta={`About 3 minutes · ${personas ?? 9} to choose from`}
            lines={["Full setups for designers, developers, writers…", "Preview everything before it is written", "Switch parts on or off afterwards"]}
            action={<Button variant="secondary" onClick={() => void navigate({ to: PATH, search: { view: "personas" } })}>See the personas</Button>}
          />
          <Choice
            n={3} name="Start blank" meta="One click · the baseline only" badge={<Badge>Fastest</Badge>}
            lines={["A valid skeleton and nothing else", "Passes every check on day one", "The chat stays closed until you open it"]}
            action={<Button variant="secondary" onClick={() => void navigate({ to: PATH, search: { view: "blank" } })}>Start blank</Button>}
          />
        </div>
        <Tile edge="none">
          <div className="flex flex-col gap-4 md:flex-row md:items-center">
          <div className="flex min-w-0 flex-1 flex-col gap-1">
            <h2 className="type-ui-emphasis text-text-body">Already have a workspace?</h2>
            <p className="type-body text-text-secondary">Bring it over as it is. Originals never touched.</p>
          </div>
          <Link to={IMPORT_PATH} className={cn(buttonVariants({ variant: "secondary" }))}>
            <Icon name="folder" /> Bring an existing workspace
          </Link>
          </div>
        </Tile>
      </div>
    </Frame>
  );
}

const exit = <Link to="/" className={cn(buttonVariants({ variant: "secondary" }))}>Exit</Link>;

/** SY-85: the nine starter personas, all at once. */
function Personas() {
  const navigate = useNavigate();
  const options = useQuery(optionsQuery);
  const o = options.data;
  return (
    <Frame step={{ current: 1, total: 2, title: "Your setup" }} action={exit}>
      <Head overline="Step 1 of 2 // Your setup" title="Pick a starter persona" line="Pick one. Switch parts on or off afterwards." />
      {options.isPending ? (
        <Skeleton variant="row" />
      ) : options.isError ? (
        <EmptyState tone="critical" overline="Personas // not read" title="Couldn't read the starter personas." body={String(options.error)} actionLabel="Try again" onAction={() => void options.refetch()} />
      ) : o ? (
        <>
          <div className="grid gap-4 md:grid-cols-3">
            {o.personas.map((p) => (
              <Choice
                key={p.id} n={p.number} name={p.name} meta={`Method: ${p.method}`} lines={evidence(p)}
                action={<Button variant="secondary" aria-label={`Use ${p.name}`} onClick={() => void navigate({ to: PATH, search: { view: "preview", pick: p.id } })}>Use this persona</Button>}
              />
            ))}
          </div>
          <div className="flex flex-col gap-4 md:flex-row md:items-center">
            <p className="type-caption flex-1 text-text-secondary">{shared(o)}</p>
            <Link to={PATH} search={{ view: "interview" }} className={cn(buttonVariants({ variant: "secondary" }))}>Take the interview instead</Link>
          </div>
        </>
      ) : null}
    </Frame>
  );
}

/** SY-86: the blank workspace's skeleton, and what each part is for. */
function Blank() {
  const navigate = useNavigate();
  const plan = useQuery(planQuery("blank"));
  const [chosen, setChosen] = useState(0);
  const p = plan.data;
  const rows = (p?.skeleton ?? []).map(partRow);
  return (
    <Frame
      step={{ current: 1, total: 2, title: "Skeleton" }}
      action={exit}
      footer={
        <>
          <p className="type-caption flex-1 text-text-secondary">No skills, no method, no connectors.</p>
          <Link to={PATH} className={cn(buttonVariants({ variant: "secondary" }))}>Back</Link>
          <Button disabled={!p} onClick={() => void navigate({ to: PATH, search: { view: "preview", pick: "blank" } })}>
            Preview {p ? counted(p.files.length, "file") : "the files"}
          </Button>
        </>
      }
    >
      <Head overline="Blank // The baseline only" title="A blank workspace that still passes every check" line="Just the skeleton. Add the rest when you want." />
      {plan.isPending ? (
        <Skeleton variant="row" />
      ) : plan.isError ? (
        <EmptyState tone="critical" overline="Skeleton // not read" title="Couldn't plan the skeleton." body={String(plan.error)} actionLabel="Try again" onAction={() => void plan.refetch()} />
      ) : (
        <div className="flex flex-col gap-12 lg:flex-row lg:items-start">
          <section aria-label="What it holds" className="flex w-full shrink-0 flex-col lg:w-110">
            <SectionHeader title="What it holds" count={rows.length} />
            <ul className="flex flex-col">
              <ListRow render={<li />} size="compact" leading={<Icon name="chevron--down" />} title="workspace/" />
              <li>
                <ul className="flex flex-col pl-8">
                  {rows.map((r, n) => (
                    <ListRow
                      key={r.path} render={<li />} size="compact" selected={n === chosen} onClick={() => setChosen(n)}
                      leading={<Icon name={r.folder ? "chevron--right" : "document"} />} title={r.path} meta={r.files > 1 ? counted(r.files, "file") : undefined} metaStyle="plain"
                    />
                  ))}
                </ul>
              </li>
            </ul>
          </section>
          <Table label="What each part is for" containerClassName="flex-1">
            <TableHeader>
              <TableRow>
                <TableHead>File</TableHead>
                <TableHead>What it is for</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((r, n) => (
                <TableRow key={r.path} selected={n === chosen}>
                  <TableCell><span className="whitespace-nowrap">{r.path}</span></TableCell>
                  <TableCell>{r.use}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      )}
    </Frame>
  );
}

/** After a pick: the person's name for the contract, then the files, the gate and the write. */
function Picked({ pick }: { pick: string }) {
  const options = useQuery(optionsQuery);
  const [name, setName] = useState("");
  const [given, setGiven] = useState("");
  const interview = pick === "interview";
  const picked = useQuery({ ...planQuery(pick, given), enabled: !interview && !!given && isPick(pick, options.data) });
  const tailored = useInterviewPreview(interview ? given : "");
  const plan = interview ? tailored : picked;
  const persona = options.data?.personas.find((p) => p.id === pick);
  const title = interview ? "Your tailored setup" : pick === "blank" ? "A blank workspace" : (persona?.name ?? pick);
  const back = interview ? "setup" : pick === "blank" ? "blank" : "personas";
  const copies = plan.data?.placements ?? [];
  return (
    <Frame step={interview ? { current: 4, total: 4, title: "Preview" } : { current: 2, total: 2, title: "Preview" }} action={exit}>
      <Head overline={interview ? `Step 4 of 4 // ${title}` : `Step 2 of 2 // ${title}`} title="Your workspace" line="Your name goes in the contract. Nothing is written until you choose where it goes." />
      {options.data && !interview && !isPick(pick, options.data) ? (
        <EmptyState overline="Start // not found" title={`No starter persona called ${pick}.`} body="Pick one of the nine." actionLabel="See the personas" onAction={() => history.back()} />
      ) : (
        <div className="flex max-w-180 flex-col gap-6">
          <form
            className="flex flex-wrap items-end gap-3"
            onSubmit={(e) => {
              e.preventDefault();
              setGiven(name.trim());
            }}
          >
            <div className="min-w-0 flex-1">
              <TextField label="Your name" value={name} onChange={(e) => setName(e.target.value)} autoComplete="name" />
            </div>
            <Button type="submit" disabled={!name.trim() || name.trim() === given}>Use this name</Button>
          </form>
          {plan.isPending && given ? (
            <Skeleton variant="row" />
          ) : plan.isError ? (
            <p role="alert" className="type-caption text-critical-text">{String(plan.error)}</p>
          ) : plan.data ? (
            <>
              <SpecReview spec={plan.data.spec} />
              {copies.length > 0 && (
                <section aria-label="From the catalog, not written yet" className="flex flex-col">
                  <SectionHeader title="From the catalog, not written yet" count={copies.length} />
                  <ul className="flex flex-col">
                    {copies.map((c) => (
                      <ListRow key={`${c.source}/${c.path}`} render={<li />} size="compact" title={c.name} meta={`${c.mode === "copy" ? c.place : "linked"} · ${c.licence}`} metaStyle="plain" />
                    ))}
                  </ul>
                </section>
              )}
            </>
          ) : null}
          <Link to={PATH} search={{ view: back }} className={cn(buttonVariants({ variant: "secondary" }), "self-start")}>Back</Link>
        </div>
      )}
    </Frame>
  );
}
