// Preview and write (Stage L item L6.7; plan 18 §7.2 steps 5–6; Figma "Synapse — Stage L designs",
// page 08 Onboarding and import: SY-87 Preview, SY-88 Done). It replaces L6.6's stand-in step.
// - Preview (SY-87): every file the write makes, grouped by where it lands, each with where it came
//   from and its licence. The selected row opens on the right as plain text. Catalog items are read
//   at their pins first, one at a time, with progress and each failure (a failed item is linked
//   instead). The person can drop any catalog item. The write is one step, through Create's writer.
// - Done (SY-88): the agent apps and whether each is connected, the recovery kit (the one Needs You
//   block) and pairing a phone (optional), and where the workspace was written.
// The engine is `sy_plan::preview`, through the service's `start_fetch`, `start_preview` and
// `start_write`.
//
// Unicron parts the designs use that the code library doesn't have yet: the horizontal Stepper
// (StepsFolio stands in), Code Block's line numbers and right-hand meta (the token count goes in
// its label), and the QR Block (QrCode with its line under it, as on Pair a phone).
import { useEffect, useMemo, useRef, useState } from "react";
import brand from "@brand/brand.json";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import {
  Badge, Button, Checkbox, CodeBlock, EmptyState, ListRow, NeedsYou, QrCode, SectionHeader, Skeleton, Table, TableBody, TableCell, TableRow, TextField, buttonVariants, cn,
} from "@unicron/ui";
import type { AgentApp } from "@/generated/AgentApp";
import type { Fallback } from "@/generated/Fallback";
import type { Fetched } from "@/generated/Fetched";
import type { KitStatus } from "@/generated/KitStatus";
import type { PairState } from "@/generated/PairState";
import type { Placement } from "@/generated/Placement";
import type { Preview as PreviewData } from "@/generated/Preview";
import type { PreviewRow } from "@/generated/PreviewRow";
import type { StartOptions } from "@/generated/StartOptions";
import type { Spec } from "@/lib/create";
import { FolderField } from "@/components/FolderField";
import { api } from "@/lib/engine";
import { openWorkspace } from "@/lib/new-workspace";
import { GROUP_TITLE, badgeOf, copiesOf, fetchLine, files, fromOf, isFullPath, keptFits, keyId, keyOf, kept, notedSkill, paneLabel, summary, writtenLine } from "@/lib/preview";
import { useSkillFits } from "@/lib/skill-fit";
import { isPick, stepOverline, type FlowStep } from "@/lib/start";
import { PATH as DEVICES_PATH } from "@/places/devices/route";
import { mmss } from "@/places/devices/pair-words";
import { useInterviewPreview } from "./InterviewView";
import { Frame, Head } from "./StartView";
import { PATH, type Search } from "./route";

type Planned = { spec: Spec; placements: Placement[] };
type Previewed = PreviewData & { errors: unknown[] };
type Written = { dest: string; files: number; errors: unknown[]; git: { commit?: string; error?: string } | null; fallbacks: Fallback[] };

const optionsQuery = { queryKey: ["start_options"], queryFn: () => api<StartOptions>("start_options"), staleTime: Infinity };
const planQuery = (start: string, name: string) => ({
  queryKey: ["start_plan", start, name],
  queryFn: () => api<Planned>("start_plan", { start, name }),
  staleTime: Infinity,
});

/** Reads each catalog copy at its pin, one at a time, so the screen can show where it is. */
function useFetches(placements: Placement[] | undefined) {
  const [done, setDone] = useState<Fetched[]>([]);
  const [current, setCurrent] = useState<string | undefined>();
  const copies = useMemo(() => copiesOf(placements ?? []), [placements]);
  const run = useRef(0);
  useEffect(() => {
    const id = ++run.current;
    setDone([]);
    if (!placements) return;
    void (async () => {
      for (const p of copies) {
        if (run.current !== id) return;
        setCurrent(p.name);
        let got: Fetched;
        try {
          got = await api<Fetched>("start_fetch", { item: keyOf(p) });
        } catch (e) {
          got = { key: keyOf(p), name: p.name, state: "failed", files: 0, why: e instanceof Error ? e.message : String(e) };
        }
        if (run.current !== id) return;
        setDone((d) => [...d, got]);
      }
      setCurrent(undefined);
    })();
  }, [placements, copies]);
  return { done, total: copies.length, current, ready: !!placements && done.length >= copies.length };
}

/** SY-87: every file the write makes, then the write. */
export function Preview({ pick }: { pick: string }) {
  const navigate = useNavigate();
  const options = useQuery(optionsQuery);
  const interview = pick === "interview";
  const [name, setName] = useState("");
  const [given, setGiven] = useState("");
  const picked = useQuery({ ...planQuery(pick, given), enabled: !interview && !!given && isPick(pick, options.data) });
  const tailored = useInterviewPreview(interview ? given : "");
  const plan = (interview ? tailored : picked) as { data?: Planned; isPending: boolean; isError: boolean; error: unknown; refetch: () => unknown };
  const fetches = useFetches(plan.data?.placements);
  const [dropped, setDropped] = useState<ReadonlySet<string>>(new Set());
  const [unfit, setUnfit] = useState<ReadonlySet<string>>(new Set());
  const [dest, setDest] = useState("");
  const [git, setGit] = useState(true);
  const [chosen, setChosen] = useState<string | null>(null);
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());

  const spec = plan.data?.spec;
  const keep = useMemo(() => kept(plan.data?.placements ?? [], dropped), [plan.data, dropped]);
  // Asked for once, for every skill offered: dropping an item later doesn't ask again.
  const offered = useMemo(() => (plan.data?.placements ?? []).map(keyOf), [plan.data]);
  const fitted = useSkillFits(spec, offered, fetches.ready);
  const fits = useMemo(() => keptFits(fitted.fits ?? [], unfit), [fitted.fits, unfit]);
  const preview = useQuery({
    queryKey: ["start_preview", JSON.stringify(spec), keep.map(keyId), fits.map((f) => f.skill)],
    queryFn: () => api<Previewed>("start_preview", { spec, keep, fits }),
    enabled: !!spec && fetches.ready,
    placeholderData: keepPreviousData,
    staleTime: Infinity,
  });
  const queries = useQueryClient();
  // Written, then opened: the new workspace is in the menu and selected before the last step.
  const write = useMutation({
    mutationFn: async () => {
      const w = await api<Written>("start_write", { spec, keep, fits, dest: dest.trim(), git });
      // Written either way: a workspace that doesn't open now is still in the menu.
      await openWorkspace(queries, w.dest).catch(() => undefined);
      return w;
    },
    onSuccess: (w) => void navigate({ to: PATH, search: { view: "done", dest: w.dest, files: w.files, ...(w.git?.commit ? { commit: w.git.commit } : {}) } }),
  });

  const p = preview.data;
  const rows = (p?.groups ?? []).flatMap((g) => g.rows);
  const row = rows.find((r) => r.path === chosen) ?? rows[0];
  const leftOut = (plan.data?.placements ?? []).filter((x) => dropped.has(keyId(keyOf(x))));
  const toggle = (id: string, on: boolean) => setDropped((d) => {
    const n = new Set(d);
    if (on) n.delete(id);
    else n.add(id);
    return n;
  });
  const fit = (skill: string, on: boolean) => setUnfit((s) => {
    const n = new Set(s);
    if (on) n.delete(skill);
    else n.add(skill);
    return n;
  });
  const failed = fetches.done.filter((f) => f.state === "failed");
  const dropOf = (r: PreviewRow) => {
    const skill = notedSkill(r);
    if (skill) return () => fit(skill, false);
    return r.key ? () => toggle(keyId(r.key!), false) : undefined;
  };
  const persona = options.data?.personas.find((x) => x.id === pick);
  // Two parts: the name for the contract, then the files and where they go.
  const step: FlowStep = { ...(interview ? { current: 4, total: 4 } : { current: 2, total: 2 }), title: "Preview", sub: { current: given ? 2 : 1, total: 2 } };
  const back = interview ? "setup" : pick === "blank" ? "blank" : "personas";
  const canWrite = !!p && !preview.isFetching && isFullPath(dest) && !write.isPending;

  return (
    <Frame
      step={step}
      action={<Link to="/" className={cn(buttonVariants({ variant: "secondary" }))}>Save and exit</Link>}
      footer={
        <>
          <p className="type-caption flex-1 text-text-secondary">{`Step ${step.current} of ${step.total} · nothing is written yet`}</p>
          <Link to={PATH} search={{ view: back }} className={cn(buttonVariants({ variant: "secondary" }))}>Back</Link>
          <Button disabled={!canWrite} loading={write.isPending} onClick={() => write.mutate()}>{p ? `Write ${files(p.files)}` : "Write"}</Button>
        </>
      }
    >
      <Head
        overline={stepOverline(step, "part")}
        title="Every file it will write"
        line={p ? summary(p.files, dest, git) : interview ? "Your tailored setup." : (persona?.name ?? (pick === "blank" ? "A blank workspace." : pick))}
      />
      {options.data && !interview && !isPick(pick, options.data) ? (
        <EmptyState overline="Start · not found" title={`No starter kit called ${pick}.`} body="Pick one of the nine." actionLabel="See the kits" onAction={() => void navigate({ to: PATH, search: { view: "personas" } })} />
      ) : !given ? (
        <form
          className="flex max-w-180 flex-wrap items-end gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            setGiven(name.trim());
          }}
        >
          <div className="min-w-0 flex-1">
            <TextField label="Your name" helper="It goes in the contract." value={name} onChange={(e) => setName(e.target.value)} autoComplete="name" />
          </div>
          <Button type="submit" disabled={!name.trim()}>Use this name</Button>
        </form>
      ) : plan.isError ? (
        <EmptyState tone="critical" overline="Preview · not made" title="Couldn't make the plan." body={String(plan.error)} actionLabel="Try again" onAction={() => void plan.refetch()} />
      ) : !fetches.ready || (!p && !preview.isError) ? (
        <section aria-label="From the catalog" className="flex max-w-180 flex-col gap-3">
          <p role="status" className="type-body text-text-secondary">{plan.isPending ? "Making the plan…" : fetchLine(fetches.done, fetches.total, fetches.current)}</p>
          <Skeleton variant="row" />
        </section>
      ) : preview.isError ? (
        <EmptyState tone="critical" overline="Preview · not made" title="Couldn't make the preview." body={String(preview.error)} actionLabel="Try again" onAction={() => void preview.refetch()} />
      ) : p ? (
        <div className="flex flex-col gap-10 lg:flex-row lg:items-start">
          <div className="flex min-w-0 flex-1 flex-col gap-3">
            {fetches.total > 0 && <p role="status" className="type-caption text-text-secondary">{fitted.fitting ? "Fitting the skills to you…" : fetchLine(fetches.done, fetches.total)}</p>}
            {p.groups.map((g) => {
              const long = g.rows.length > 5 && !open.has(g.id);
              const shown = long ? g.rows.slice(0, 4) : g.rows;
              return (
                <section key={g.id} aria-label={GROUP_TITLE[g.id] ?? g.id} className="flex flex-col gap-3">
                  <SectionHeader title={GROUP_TITLE[g.id] ?? g.id} count={g.files} />
                  <Table label={GROUP_TITLE[g.id] ?? g.id} selectable>
                    <TableBody>
                      {shown.map((r) => (
                        <FileRow key={r.path} r={r} selected={r.path === row?.path} onChoose={() => setChosen(r.path)} onDrop={dropOf(r)} />
                      ))}
                      {long && (
                        <TableRow onClick={() => setOpen((o) => new Set(o).add(g.id))}>
                          <TableCell><span className="block w-72">{`and ${g.rows.length - 4} more`}</span></TableCell>
                          <TableCell><Button variant="link">{`Show all ${(GROUP_TITLE[g.id] ?? "").toLowerCase()}`}</Button></TableCell>
                          <TableCell />
                        </TableRow>
                      )}
                    </TableBody>
                  </Table>
                </section>
              );
            })}
            {leftOut.length + unfit.size > 0 && (
              <section aria-label="Left out" className="flex flex-col">
                <SectionHeader title="Left out" count={leftOut.length + unfit.size} />
                <ul className="flex flex-col">
                  {leftOut.map((x) => (
                    <ListRow
                      key={keyId(keyOf(x))} render={<li />} size="compact" title={x.name} meta={`${x.mode === "copy" ? x.place : "linked"} · ${x.licence}`} metaStyle="plain"
                      action={<Button variant="secondary" onClick={() => toggle(keyId(keyOf(x)), true)}>Put back</Button>}
                    />
                  ))}
                  {[...unfit].map((skill) => (
                    <ListRow
                      key={skill} render={<li />} size="compact" title={skill} meta="How it fits you" metaStyle="plain"
                      action={<Button variant="secondary" onClick={() => fit(skill, true)}>Put back</Button>}
                    />
                  ))}
                </ul>
              </section>
            )}
            {(failed.length > 0 || p.fallbacks.length > 0) && (
              <section aria-label="Linked instead" className="flex flex-col">
                <SectionHeader title="Linked instead" count={p.fallbacks.length || failed.length} />
                <ul className="flex flex-col">
                  {(p.fallbacks.length ? p.fallbacks : failed.map((f) => ({ key: f.key, name: f.name, why: f.why ?? "" }))).map((f) => (
                    <ListRow key={keyId(f.key)} render={<li />} size="compact" title={f.name} meta={f.why} metaStyle="plain" />
                  ))}
                </ul>
              </section>
            )}
          </div>
          <aside aria-label="The selected file" className="flex w-full shrink-0 flex-col gap-3 lg:w-120">
            {row && (row.origin === "link" ? (
              <p className="type-body text-text-secondary">{`${row.path} is read in place from ${row.from}. Nothing is written for it.`}</p>
            ) : (
              <CodeBlock label={`${paneLabel(row)} · ${row.tokens} tok`} code={row.text || " "} wrap />
            ))}
            <label className="flex items-center gap-2.5 type-ui text-text-body">
              <Checkbox checked={git} onCheckedChange={(on) => setGit(on === true)} />
              Make a first commit
            </label>
            <FolderField value={dest} onChange={setDest} />
            {p.errors.length > 0 && <p className="type-caption text-text-secondary">{`The checks find ${p.errors.length} ${p.errors.length === 1 ? "issue" : "issues"} in this workspace.`}</p>}
            {write.isError && <p role="alert" className="type-caption text-critical-text">{`Nothing written: ${String(write.error)}`}</p>}
          </aside>
        </div>
      ) : null}
    </Frame>
  );
}

/** One row: the file or folder (with a keep box for a catalog item), where it came from, its badge. */
function FileRow({ r, selected, onChoose, onDrop }: { r: PreviewRow; selected: boolean; onChoose: () => void; onDrop?: () => void }) {
  return (
    <TableRow selected={selected} onClick={onChoose}>
      <TableCell>
        <span className="flex w-72 items-center gap-2">
          {onDrop && (
            <Checkbox
              checked
              aria-label={`Keep ${r.path}`}
              onClick={(e) => e.stopPropagation()}
              onCheckedChange={(on) => {
                if (!on) onDrop();
              }}
            />
          )}
          <span className="break-words">{r.path}</span>
        </span>
      </TableCell>
      <TableCell>{fromOf(r)}</TableCell>
      <TableCell><span className="block w-24"><Badge>{badgeOf(r)}</Badge></span></TableCell>
    </TableRow>
  );
}

type Records = Record<string, { records: { path: string }[] }>;

/** SY-88: the apps, the recovery kit, pairing a phone, and where it was written. */
export function Done({ search }: { search: Search }) {
  const apps = useQuery({ queryKey: ["agent_apps", false], queryFn: () => api<AgentApp[]>("agent_apps", { endpoints: false }), staleTime: 60_000 });
  const records = useQuery({ queryKey: ["surface_records"], queryFn: () => api<Records>("surface_records", {}) });
  const kit = useQuery({ queryKey: ["recovery_state"], queryFn: () => api<KitStatus>("recovery_state"), refetchInterval: 5000 });
  const found = (apps.data ?? []).filter((a) => a.detected);
  const connected = (id: string) => (records.data?.[id]?.records.length ?? 0) > 0;
  const live = found.filter((a) => connected(a.id));
  const k = kit.data;
  const kitWaits = !!k && (!k.made || k.needs_copy);
  const first = live[0]?.label ?? found[0]?.label ?? "your agent app";
  const line = [
    live.length ? `${live.length === 1 ? "One agent app now reads" : `${live.length} agent apps now read`} it.` : "Connect an agent app to start.",
    kitWaits ? "One step left: save your recovery kit." : "",
  ].filter(Boolean).join(" ");

  return (
    <Frame
      step={{ current: 4, total: 4, title: "Done" }}
      action={<Link to="/" className={cn(buttonVariants({ variant: "secondary" }))}>Save and exit</Link>}
      footer={
        <>
          <p className="type-caption flex-1 text-text-secondary">{search.dest ? writtenLine(search.dest, search.commit, search.files) : "Written."}</p>
          <Link to="/" className={cn(buttonVariants({}))}>{`Open ${brand.name}`}</Link>
        </>
      }
    >
      <Head overline="All set" title="Your workspace is ready" line={line} />
      <div className="flex flex-col gap-10 lg:flex-row lg:items-start">
        <section aria-label="Apps connected" className="flex min-w-0 flex-1 flex-col">
          <SectionHeader title="Apps connected" count={live.length} />
          {apps.isPending ? (
            <Skeleton variant="row" />
          ) : (
            <ul className="flex flex-col">
              {found.map((a) => (
                <ListRow
                  key={a.id} render={<li />} title={a.label}
                  meta={connected(a.id) ? "Reads AGENTS.md" : "Not wired yet"} metaStyle="plain"
                  tone={connected(a.id) ? "live" : undefined}
                  status={connected(a.id) ? "Connected" : "Not connected"}
                  action={connected(a.id) ? undefined : <Link to="/agents" search={{ app: a.id }} className={cn(buttonVariants({ variant: "secondary" }))}>Connect</Link>}
                />
              ))}
            </ul>
          )}
          <p className="type-caption pt-4 text-text-secondary">{`Try it now: open ${first}${search.dest ? ` in ${search.dest}` : ""} and ask "what do you know about how I work?"`}</p>
        </section>
        <section aria-label="Recovery kit" className="flex w-full shrink-0 flex-col gap-3 lg:w-105">
          {kitWaits ? (
            <NeedsYou look="card"
              title="Needs you · Recovery kit"
              body="Save your recovery kit."
              action={<Link to={DEVICES_PATH} search={{ view: "recovery" }} className={cn(buttonVariants({ variant: "default" }))}>Save the kit</Link>}
              secondaryAction={<Link to={DEVICES_PATH} search={{ view: "recovery" }} className={cn(buttonVariants({ variant: "secondary" }))}>Print it</Link>}
            />
          ) : k ? (
            <p className="type-body text-text-body">Your recovery kit is saved.</p>
          ) : null}
          <p className="type-caption text-text-secondary">Keep a copy in your password manager too.</p>
        </section>
        <PairPhone />
      </div>
    </Frame>
  );
}

/** Pair a phone, optional: a live single-use code, or later. The words are checked on Pair a phone. */
function PairPhone() {
  const [later, setLater] = useState(false);
  const state = useQuery({ queryKey: ["pair_state"], queryFn: () => api<PairState | null>("pair_state"), refetchInterval: later ? false : 1000, enabled: !later });
  const start = useMutation({ mutationFn: () => api<PairState>("pair_start", {}) });
  const s = state.data ?? start.data;
  useEffect(() => {
    if (!later && state.isSuccess && !state.data && !start.isPending && !start.isSuccess && !start.isError) start.mutate();
  }, [later, state.isSuccess, state.data, start]);
  if (later) return null;
  return (
    <section aria-label="Pair a phone" className="flex w-full shrink-0 flex-col gap-3 lg:w-75">
      <SectionHeader title="Pair a phone · optional" />
      {s?.stage === "paired" ? (
        <p className="type-body text-text-body">{`${s.joining ?? "Your phone"} is paired.`}</p>
      ) : s?.stage === "words" ? (
        <Link to={DEVICES_PATH} search={{ view: "pair" }} className={cn(buttonVariants({}), "self-start")}>Check the words</Link>
      ) : s?.link ? (
        <div className="flex w-fit flex-col items-center gap-3 border bg-surface-raised p-4">
          <QrCode value={s.link} label="QR code to pair a phone with this Mac" size={225} />
          <p className="type-overline text-text-label">{`Single use · expires in ${mmss(s.seconds_left)}`}</p>
        </div>
      ) : start.isError ? (
        <p className="type-caption text-text-secondary">{String(start.error)}</p>
      ) : (
        <Skeleton variant="row" />
      )}
      {s?.link && <p className="type-caption text-text-secondary">Scan with your phone's camera.</p>}
      <div>
        <Button
          variant="secondary"
          onClick={() => {
            setLater(true);
            void api("pair_cancel").catch(() => undefined);
          }}
        >
          Pair later
        </Button>
      </div>
    </section>
  );
}
