import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, cn, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Icon, Spinner } from "@unicron/ui";
import { toast } from "sonner";
import { usePref } from "@/components/settings/store";
import { COST_LIMITS_KEY, DEFAULT_LIMITS, likelyCost, limitsOf, mayStop, usd, type CostLimits } from "@/lib/cost";
import { agentFixEstimateQuery, agentFixJobsQuery, api, overviewQuery, proposalsQuery, type AgentFixEstimate, type AgentFixJob, type FixScope, type SavedProposal } from "@/lib/engine";
import { dollars } from "@/lib/imports";
import { ANY_SCOPE } from "@/lib/prefs";
import { blindKey, counted, planOf, shortName, type Context, type Tone } from "@/lib/remedy";
import { ago } from "@/lib/resume";
import { useOpenInPlace } from "@/components/InPlace";

/**
 * What remedies are read against, the same on every screen: the overview's hints, the files a
 * proposal waits on, and the issues an agent estimate leaves out. The estimate is only asked for
 * when some issue is an edit, and it's cached, so Home, Health and a sheet share one.
 */
export function useRemedyContext() {
  const overview = useQuery(overviewQuery);
  const proposals = useQuery(proposalsQuery);
  const edits = !!overview.data?.issues.some((i) => i.fix_kind === "edit");
  const est = useQuery({ ...agentFixEstimateQuery({}), enabled: edits });
  const waiting = (proposals.data ?? []).filter((p) => p.state === "proposed");
  const ctx: Context = {
    waiting: new Set(waiting.flatMap((p) => p.files)),
    blind: new Map((est.data?.left_out ?? []).map((l) => [blindKey(l.path, l.check), l.why])),
  };
  return { overview, hints: overview.data ?? {}, waiting, ctx };
}

/**
 * Opens a waiting fix's review, where it's accepted or rejected: in place, over the page you're on
 * (f-open-in-place), or Health's waiting fixes when there's no one fix to open.
 */
export function useReview() {
  const navigate = useNavigate();
  const open = useOpenInPlace();
  return (id?: string) => (id ? open({ kind: "fix", id }) : void navigate({ to: "/health", search: { tab: "fixes" } }));
}

/**
 * Drafts the automatic fixes (F22): every one, or those of `checks`, as one proposal to review.
 * Nothing is written until you accept it.
 */
export function DraftAutomatic({ checks, label = "Draft the fixes", variant = "default" }: {
  checks?: string[];
  label?: string;
  variant?: "default" | "outline" | "ghost";
}) {
  const queries = useQueryClient();
  const review = useReview();
  const draft = useMutation({
    mutationFn: () => api<{ proposal: SavedProposal | null; fixed: number; left: { why: string }[] }>("draft_fixes", checks ? { checks } : null),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      if (r.proposal) {
        const id = r.proposal.id;
        toast.success(`Drafted ${counted(r.fixed, "fix", "fixes")} as one change`, { action: { label: "Review", onClick: () => review(id) } });
      } else {
        toast(r.left[0]?.why ? `Nothing to draft: ${r.left[0].why}` : "Nothing new to draft: the fixes are already waiting for review.");
      }
    },
    onError: (e) => toast.error(`Not drafted: ${String(e)}`),
  });
  return (
    <Button variant={variant} disabled={draft.isPending} onClick={() => draft.mutate()}>
      {draft.isPending ? <Spinner /> : <Icon name="build_circle" />} {label}
    </Button>
  );
}

/** Each tone's band and ink, spelled out so Tailwind finds the classes. */
export const TONE_BAND: Record<Tone, string> = {
  brand: "bg-brand-surface",
  success: "bg-success-surface",
  info: "bg-info-surface",
  warning: "bg-warning-surface",
  muted: "bg-muted",
};
export const TONE_INK: Record<Tone, string> = {
  brand: "text-brand-text",
  success: "text-success-text",
  info: "text-info-text",
  warning: "text-warning-text",
  muted: "text-muted-foreground",
};

/** The run that's drafting now, if any. */
export const runningJob = (jobs?: AgentFixJob[]) => jobs?.find((j) => j.state === "running");

/**
 * A bulk fix: across more than one kind of fix, such as every fix Claude can draft. It's made,
 * checked, committed and merged with no review of each change (Sean's app feedback, 2026-10-28);
 * one file or one kind of fix is drafted for review instead.
 */
export const isBulk = (scope: FixScope) => !scope.paths?.length && (scope.checks === undefined || scope.checks.length > 1);

/**
 * Fixes `scope` with Claude (F22, D114). It opens a short confirmation first, then the cost check;
 * nothing runs before both. One file or one kind of fix is drafted for you to review; a bulk fix
 * is made and committed when the run ends.
 */
export function AgentFix({ scope, label, variant = "default" }: {
  scope: FixScope;
  label?: string;
  variant?: "default" | "outline" | "ghost";
}) {
  const [open, setOpen] = useState(false);
  const jobs = useQuery(agentFixJobsQuery);
  const running = runningJob(jobs.data);
  const bulk = isBulk(scope);
  return (
    <>
      <Button variant={variant} disabled={!!running} onClick={() => setOpen(true)}>
        {running ? <Spinner /> : <Icon name={bulk ? "build_circle" : "edit_note"} />} {running ? (running.apply ? "Fixing…" : "Drafting…") : `${label ?? (bulk ? "Fix" : "Draft")}…`}
      </Button>
      {open && <ConfirmAgentFix scope={scope} bulk={bulk} onClose={() => setOpen(false)} />}
    </>
  );
}

/**
 * The files a fix covers, by short name. Each name stays whole (a hyphenated name never breaks
 * across lines), the first few show, and "and 49 more" opens the rest.
 */
function FileNames({ files }: { files: string[] }) {
  const [all, setAll] = useState(false);
  const shown = all ? files : files.slice(0, 3);
  const rest = files.length - shown.length;
  return (
    <p className={cn("type-body", all && "max-h-40 overflow-y-auto")}>
      {shown.map((f, i) => (
        <span key={f} title={f}>
          <span className="whitespace-nowrap">{shortName(f)}</span>
          {i < shown.length - 1 && ", "}
        </span>
      ))}
      {rest > 0 && (
        <>
          {" "}
          <button type="button" className="text-primary underline-offset-2 outline-none hover:underline focus-visible:underline" aria-expanded={all} onClick={() => setAll(true)}>
            and {rest.toLocaleString()} more
          </button>
        </>
      )}
    </p>
  );
}

/** The cost limits a run uses: Settings' Agent costs, wherever they're set. */
export function useCostLimits() {
  const pref = usePref<CostLimits>(COST_LIMITS_KEY, DEFAULT_LIMITS, ANY_SCOPE);
  return { ...pref, limits: limitsOf(pref.value) };
}

/** Files left out of a run, once per reason. */
function LeftOut({ e }: { e: AgentFixEstimate }) {
  const reasons = [...new Map(e.left_out.map((l) => [l.why, e.left_out.filter((x) => x.why === l.why).length])).entries()];
  if (reasons.length === 0) return null;
  return (
    <div className="flex flex-col gap-0.5">
      <p className="type-overline">Not included</p>
      <ul className="type-support flex flex-col gap-0.5">
        {reasons.map(([why, n]) => (
          <li key={why}>
            {counted(n, "file")}: {why}
          </li>
        ))}
      </ul>
    </div>
  );
}

/**
 * The confirmation, in two steps: what the run does, then what it will likely cost. A bulk fix
 * says only that the fixes will be made, committed and merged; one kind of fix names its files
 * and says what changes, in a plain sentence.
 */
function ConfirmAgentFix({ scope, bulk, onClose }: { scope: FixScope; bulk: boolean; onClose: () => void }) {
  const queries = useQueryClient();
  const est = useQuery(agentFixEstimateQuery(scope));
  const { limits } = useCostLimits();
  const [step, setStep] = useState<"what" | "cost">("what");
  const e = est.data;
  const plan = e ? planOf(e) : [];
  const start = useMutation({
    mutationFn: () =>
      api<AgentFixJob>("agent_fix", { ...scope, confirm_tokens: e?.tokens, budget_usd: limits.per_file, total_usd: limits.per_run, apply: bulk }),
    onSuccess: (job) => {
      void queries.invalidateQueries({ queryKey: ["agent_fix_jobs"] });
      toast(
        bulk
          ? `Fixing ${counted(job.files, "file")}. The fixes that pass the checks are committed when the run ends.`
          : `Drafting fixes for ${counted(job.files, "file")}. They'll be in Health's waiting fixes to review.`,
      );
      onClose();
    },
    onError: (err) => toast.error(`${bulk ? "Fixing" : "Drafting"} didn't start: ${String(err)}`),
  });
  if (step === "cost" && e) return <CostCheck tokens={e.tokens} limits={limits} pending={start.isPending} onBack={() => setStep("what")} onStart={() => start.mutate()} onClose={onClose} />;
  const verb = bulk ? "Fix" : "Draft";
  const title = !e ? `${verb} fixes` : bulk ? `Fix ${counted(e.issues, "issue")} in ${counted(e.files, "file")}` : plan.length === 1 ? plan[0].what : `Fix ${counted(e.issues, "issue")} in ${counted(e.files, "file")}`;
  return (
    <Dialog open onOpenChange={(next) => !next && onClose()} closeOnOutsideClick={false}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription>
            {est.isPending
              ? "Finding what can be fixed and checked…"
              : est.isError
                ? `Couldn't prepare the fixes: ${String(est.error)}`
                : e && e.files === 0
                  ? "Nothing here can be fixed and checked."
                  : bulk
                    ? "Claude makes the fixes and the checks confirm each one. The fixes that pass are committed and merged into the workspace, with no review."
                    : "Claude drafts the edits. You review every change before anything is saved."}
          </DialogDescription>
        </DialogHeader>
        {e && e.files > 0 && (
          <div className="flex flex-col gap-4">
            {!bulk &&
              plan.map((p) => (
                <section key={p.check} aria-label={p.what} className="flex flex-col gap-2">
                  {plan.length > 1 && <p className="type-group-title">{p.what}</p>}
                  <div className="flex flex-col gap-0.5">
                    <p className="type-overline">What needs fixing</p>
                    <FileNames files={p.files} />
                  </div>
                  <div className="flex flex-col gap-0.5">
                    <p className="type-overline">What changes</p>
                    <p className="type-body">{p.change}</p>
                  </div>
                </section>
              ))}
            <LeftOut e={e} />
          </div>
        )}
        <DialogFooter sticky>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button disabled={!e?.files} onClick={() => setStep("cost")}>
            <Icon name={bulk ? "build_circle" : "edit_note"} /> {e?.files ? `${verb} ${bulk ? e.issues.toLocaleString() : counted(e.files, "fix", "fixes")}` : verb}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/**
 * The cost check before any agent run (Sean's app feedback, 2026-10-28): the tokens it will
 * likely use and what that will likely cost, the same for every agent, with the limits it runs
 * under and a way to change them in Settings.
 */
export function CostCheck({ tokens: n, limits, pending, onBack, onStart, onClose }: {
  tokens: number;
  limits: CostLimits;
  pending?: boolean;
  onBack?: () => void;
  onStart: () => void;
  onClose: () => void;
}) {
  const navigate = useNavigate();
  const likely = likelyCost(n);
  return (
    <Dialog open onOpenChange={(next) => !next && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Check the likely cost</DialogTitle>
          <DialogDescription>Nothing runs until you start it.</DialogDescription>
        </DialogHeader>
        <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-6 gap-y-2 rounded-md bg-muted px-3 py-2.5">
          <dt className="type-support">Likely use</dt>
          <dd className="type-body-strong tabular-nums">{likely.tokens}</dd>
          <dt className="type-support">Likely cost</dt>
          <dd className="type-body-strong tabular-nums">{likely.dollars}</dd>
          <dt className="type-support">Limits</dt>
          <dd className="type-body tabular-nums">
            {usd(limits.per_file)} a file, {usd(limits.per_run)} a run
          </dd>
        </dl>
        <p className="type-support">
          {mayStop(n, limits) ? `The run may reach its ${usd(limits.per_run)} limit; files past it aren't fixed. ` : "Each file stops at its limit, and the run at its own. "}
          <button
            type="button"
            className="text-primary underline underline-offset-2 outline-none focus-visible:ring-2 focus-visible:ring-ring"
            onClick={() => {
              onClose();
              void navigate({ to: "/settings", search: { section: "costs" } });
            }}
          >
            Change the cost limits
          </button>
        </p>
        <DialogFooter>
          {onBack ? <Button variant="outline" onClick={onBack}>Back</Button> : <Button variant="outline" onClick={onClose}>Cancel</Button>}
          <Button disabled={pending} onClick={onStart}>
            {pending ? <Spinner /> : <Icon name="play_arrow" />} Start
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** The latest run of agent fixes in a line: drafting now, or what it drafted, with its review. */
export function AgentFixStatus({ className }: { className?: string }) {
  const jobs = useQuery(agentFixJobsQuery);
  const review = useReview();
  const last = jobs.data?.[0];
  if (!last) return null;
  if (last.state === "running")
    return (
      <p className={cn("type-support flex items-center gap-2", className)} role="status">
        <Spinner /> {last.apply ? "Fixing" : "Drafting fixes for"} {counted(last.files, "file")}, started {ago(last.started)}.
      </p>
    );
  const refused = last.results.filter((r) => r.state !== "drafted").length;
  return (
    <p className={cn("type-support flex flex-wrap items-center gap-x-2", className)} role="status">
      <span>
        {last.state === "failed"
          ? `The last run failed: ${last.error ?? "no reason given"}`
          : last.commit
            ? `Last run fixed ${last.drafted} of ${counted(last.files, "file")} and committed them (${last.commit})`
            : `Last run drafted ${last.drafted} of ${counted(last.files, "file")}`}
        {refused > 0 && last.state !== "failed" && `; ${refused} didn't pass the checks`}
        {last.state !== "failed" && last.error && `; ${last.error}`} · {dollars(last.cost_usd)} · {ago(last.started)}
      </span>
      {last.proposal?.state === "proposed" && (
        <Button variant="ghost" onClick={() => review(last.proposal!.id)}>
          Review <Icon name="chevron_right" />
        </Button>
      )}
    </p>
  );
}
