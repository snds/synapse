import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Icon, Input, Label, Spinner } from "@unicron/ui";
import { toast } from "sonner";
import { agentFixEstimateQuery, agentFixJobsQuery, api, overviewQuery, proposalsQuery, type AgentFixJob, type FixScope, type SavedProposal } from "@/lib/engine";
import { dollars, tokens } from "@/lib/imports";
import { blindKey, counted, type Context } from "@/lib/remedy";
import { ago } from "@/lib/resume";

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

/** Opens a waiting fix in Health's review, where it's accepted or rejected. */
export function useReview() {
  const navigate = useNavigate();
  return (id?: string) => void navigate({ to: "/health", search: { tab: "fixes", fix: id } });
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

/** The run that's drafting now, if any. */
export const runningJob = (jobs?: AgentFixJob[]) => jobs?.find((j) => j.state === "running");

/**
 * Asks an agent to draft the fixes in `scope` (F22, D114). It opens the cost first: the files, the
 * issues, what's left out and why, and the expected tokens. The run starts only from there.
 */
export function AgentFix({ scope, label = "Draft with an agent", variant = "default" }: {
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
        {running ? <Spinner /> : <Icon name="smart_toy" />} {running ? "An agent is drafting" : `${label}…`}
      </Button>
      {open && <ConfirmAgentFix scope={scope} onClose={() => setOpen(false)} />}
    </>
  );
}

function ConfirmAgentFix({ scope, onClose }: { scope: FixScope; onClose: () => void }) {
  const queries = useQueryClient();
  const est = useQuery(agentFixEstimateQuery(scope));
  const [budget, setBudget] = useState("1");
  const [total, setTotal] = useState("");
  const e = est.data;
  const start = useMutation({
    mutationFn: () =>
      api<AgentFixJob>("agent_fix", { ...scope, confirm_tokens: e?.tokens, budget_usd: Number(budget) || 1, total_usd: total ? Number(total) : undefined }),
    onSuccess: (job) => {
      void queries.invalidateQueries({ queryKey: ["agent_fix_jobs"] });
      toast(`An agent is drafting fixes for ${counted(job.files, "file")}. They'll wait for your review when it's done.`);
      onClose();
    },
    onError: (err) => toast.error(`The agent didn't start: ${String(err)}`),
  });
  // Why files were left out, said once per reason.
  const reasons = [...new Map((e?.left_out ?? []).map((l) => [l.why, (e?.left_out ?? []).filter((x) => x.why === l.why).length])).entries()];
  return (
    <Dialog open onOpenChange={(next) => !next && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{e ? `Draft fixes for ${counted(e.files, "file")}?` : "Draft fixes with an agent?"}</DialogTitle>
          <DialogDescription>
            {est.isPending
              ? "Working out which issues an agent can fix and the app can check…"
              : est.isError
                ? `Couldn't work out the cost: ${String(est.error)}`
                : e && e.files === 0
                  ? "Nothing here an agent can fix and the app can check."
                  : e &&
                    `Claude Code, with no tools, writes the edits for ${counted(e.issues, "issue")}: about ${tokens(e.tokens)} of your Claude use. The checks run on each file before and after, and only edits that fix their issues are kept. Nothing is written until you accept the change.`}
          </DialogDescription>
        </DialogHeader>
        {reasons.length > 0 && (
          <div className="flex flex-col gap-1 rounded-md bg-muted px-3 py-2">
            <p className="type-overline text-muted-foreground">Left out</p>
            <ul className="type-support flex flex-col gap-0.5">
              {reasons.map(([why, n]) => (
                <li key={why}>
                  <span className="tabular-nums">{counted(n, "file")}</span>: {why}
                </li>
              ))}
            </ul>
          </div>
        )}
        {!!e?.files && (
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="fix-budget">Stop each file at ($)</Label>
              <Input id="fix-budget" inputMode="decimal" value={budget} onChange={(ev) => setBudget(ev.target.value)} />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="fix-total">Stop starting files at ($, optional)</Label>
              <Input id="fix-total" inputMode="decimal" value={total} onChange={(ev) => setTotal(ev.target.value)} placeholder="No cap" />
            </div>
          </div>
        )}
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button disabled={!e?.files || start.isPending} onClick={() => start.mutate()}>
            {start.isPending ? <Spinner /> : <Icon name="smart_toy" />} {e?.files ? `Draft ${counted(e.files, "fix", "fixes")}` : "Draft"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** The latest run of agent fixes in a line: drafting now, or what it drafted, with its review. */
export function AgentFixStatus() {
  const jobs = useQuery(agentFixJobsQuery);
  const review = useReview();
  const last = jobs.data?.[0];
  if (!last) return null;
  if (last.state === "running")
    return (
      <p className="type-support flex items-center gap-2 text-muted-foreground" role="status">
        <Spinner /> An agent is drafting fixes for {counted(last.files, "file")}, started {ago(last.started)}.
      </p>
    );
  const refused = last.results.filter((r) => r.state !== "drafted").length;
  return (
    <p className="type-support flex flex-wrap items-center gap-x-2 text-muted-foreground" role="status">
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
