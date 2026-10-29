import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, cn, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Icon, Input, Label, Spinner } from "@unicron/ui";
import { toast } from "sonner";
import { agentFixEstimateQuery, agentFixJobsQuery, api, overviewQuery, proposalsQuery, type AgentFixJob, type FixScope, type SavedProposal } from "@/lib/engine";
import { dollars, tokens } from "@/lib/imports";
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
 * Drafts fixes for `scope` with Claude (F22, D114). It opens a confirmation first, which says what
 * needs fixing, what will change, and what you can set (a spending limit); nothing runs before.
 */
export function AgentFix({ scope, label = "Draft fixes", variant = "default" }: {
  scope: FixScope;
  label?: string;
  variant?: "default" | "outline" | "ghost";
}) {
  const [open, setOpen] = useState(false);
  const jobs = useQuery(agentFixJobsQuery);
  const running = runningJob(jobs.data);
  return (
    <>
      <Button variant={variant} disabled={!!running} onClick={() => setOpen(true)}>
        {running ? <Spinner /> : <Icon name="edit_note" />} {running ? "Drafting…" : `${label}…`}
      </Button>
      {open && <ConfirmAgentFix scope={scope} onClose={() => setOpen(false)} />}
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

function ConfirmAgentFix({ scope, onClose }: { scope: FixScope; onClose: () => void }) {
  const queries = useQueryClient();
  const est = useQuery(agentFixEstimateQuery(scope));
  const [perFile, setPerFile] = useState("1");
  const [total, setTotal] = useState("");
  const e = est.data;
  const plan = e ? planOf(e) : [];
  const start = useMutation({
    mutationFn: () =>
      api<AgentFixJob>("agent_fix", { ...scope, confirm_tokens: e?.tokens, budget_usd: Number(perFile) || 1, total_usd: total ? Number(total) : undefined }),
    onSuccess: (job) => {
      void queries.invalidateQueries({ queryKey: ["agent_fix_jobs"] });
      toast(`Drafting fixes for ${counted(job.files, "file")}. They'll be in Health's waiting fixes to review.`);
      onClose();
    },
    onError: (err) => toast.error(`Drafting didn't start: ${String(err)}`),
  });
  // Files left out, once per reason.
  const reasons = [...new Map((e?.left_out ?? []).map((l) => [l.why, (e?.left_out ?? []).filter((x) => x.why === l.why).length])).entries()];
  const title = plan.length === 1 ? plan[0].what : e ? `Fix ${counted(e.issues, "issue")} in ${counted(e.files, "file")}` : "Draft fixes";
  return (
    <Dialog open onOpenChange={(next) => !next && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{est.isPending ? "Draft fixes" : title}</DialogTitle>
          <DialogDescription>
            {est.isPending
              ? "Finding what can be fixed and checked…"
              : est.isError
                ? `Couldn't prepare the fixes: ${String(est.error)}`
                : e && e.files === 0
                  ? "Nothing here can be drafted and checked."
                  : "Claude drafts the edits. You review every change before anything is saved."}
          </DialogDescription>
        </DialogHeader>
        {plan.length > 0 && (
          <div className="flex flex-col gap-4">
            {plan.map((p) => (
              <section key={p.check} aria-label={p.what} className="flex flex-col gap-2">
                {plan.length > 1 && <p className="type-group-title">{p.what}</p>}
                <div className="flex flex-col gap-0.5">
                  <p className="type-overline">What needs fixing</p>
                  <FileNames files={p.files} />
                </div>
                <div className="flex flex-col gap-0.5">
                  <p className="type-overline">What changes</p>
                  <p className="type-body">{p.change} The rest of each file stays as it is.</p>
                </div>
              </section>
            ))}
            {reasons.length > 0 && (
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
            )}
            <div className="flex flex-col gap-2 rounded-md bg-muted px-3 py-2.5">
              <p className="type-support">
                <span className="font-medium text-foreground">Cost:</span> about {tokens(e!.tokens)} of Claude use.
              </p>
              <div className="grid grid-cols-2 gap-3">
                <div className="flex flex-col gap-1.5">
                  <Label htmlFor="fix-per-file">Limit per file ($)</Label>
                  <Input id="fix-per-file" inputMode="decimal" value={perFile} onChange={(ev) => setPerFile(ev.target.value)} />
                </div>
                <div className="flex flex-col gap-1.5">
                  <Label htmlFor="fix-total">Limit in total ($)</Label>
                  <Input id="fix-total" inputMode="decimal" value={total} onChange={(ev) => setTotal(ev.target.value)} placeholder="None" />
                </div>
              </div>
            </div>
          </div>
        )}
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button disabled={!e?.files || start.isPending} onClick={() => start.mutate()}>
            {start.isPending ? <Spinner /> : <Icon name="edit_note" />} {e?.files ? `Draft ${counted(e.files, "fix", "fixes")}` : "Draft"}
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
        <Spinner /> Drafting fixes for {counted(last.files, "file")}, started {ago(last.started)}.
      </p>
    );
  const refused = last.results.filter((r) => r.state !== "drafted").length;
  return (
    <p className={cn("type-support flex flex-wrap items-center gap-x-2", className)} role="status">
      <span>
        {last.state === "failed" ? `The last run failed: ${last.error ?? "no reason given"}` : `Last run drafted ${last.drafted} of ${counted(last.files, "file")}`}
        {refused > 0 && last.state !== "failed" && `; ${refused} didn't pass the checks`} · {dollars(last.cost_usd)} · {ago(last.started)}
      </span>
      {last.proposal?.state === "proposed" && (
        <Button variant="ghost" onClick={() => review(last.proposal!.id)}>
          Review <Icon name="chevron_right" />
        </Button>
      )}
    </p>
  );
}
