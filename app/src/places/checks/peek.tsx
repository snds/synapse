// Checks' kinds of peek (the briefs' Y-03): a check, a fix (the review pattern, Y-09), and a fix run's own words. Each opens
// over whatever place you're in, with "Open in Checks" as the way to its own page.
import { useQuery } from "@tanstack/react-query";
import { CodeBlock } from "@unicron/ui";
import { useRemedyContext } from "@/components/Remedies";
import { agentFixJobsQuery, proposalsQuery } from "@/lib/engine";
import { ago } from "@/lib/resume";
import { fixRunWords } from "@/shared/agent-fix";
import { definePeeks, Peek, PeekPending } from "@/shared/peek";
import { ProposalReview } from "@/shared/review";
import { CheckDetail } from "./CheckDetail";
import { findRow, sectionsOf } from "./model";

/** A check, by one of its issues (as `?issue=` names it) or by its row's key. */
function CheckPeek({ id }: { id: string }) {
  const { overview, hints, ctx } = useRemedyContext();
  if (!overview.data) return <PeekPending />;
  const sections = sectionsOf(overview.data.issues, hints, ctx);
  const row = findRow(sections, { issue: id, check: id });
  if (!row) return <PeekPending gone />;
  return <CheckDetail row={row} issue={row.group.issues.some((i) => i.id === id) ? id : undefined} as="peek" />;
}

/** A fix, in the one review pattern (Y-09): what it does, the change, then Approve or Reject. */
function FixPeek({ id }: { id: string }) {
  const proposals = useQuery(proposalsQuery);
  if (!proposals.data) return <PeekPending />;
  const p = proposals.data.find((x) => x.id === id);
  if (!p) return <PeekPending gone />;
  return <ProposalReview proposal={p} all={proposals.data} kind="fix" as="peek" />;
}

/** A run of agent fixes, in its own words: the engine's error, or each file it couldn't fix and why (D192's Details). */
function FixRunPeek({ id }: { id: string }) {
  const jobs = useQuery(agentFixJobsQuery);
  if (!jobs.data) return <PeekPending />;
  const job = jobs.data.find((j) => j.id === id);
  if (!job) return <PeekPending gone />;
  const words = fixRunWords(job);
  const title = job.commit_failed ? "Why it wasn't committed" : "What happened";
  return (
    <Peek title={title} overline={<>Fix run // <span className="normal-case">{job.id}</span> // {ago(job.started)}</>}>
      <div className="selectable flex flex-col gap-6">
        <p className="type-body type-measure">
          {job.commit_failed
            ? "The fixes are in the files and nothing is left staged. Fix the cause, then commit again."
            : job.error
              ? "The run's own words."
              : words
                ? "Each file the agent couldn't fix, and why. Their issues stay in Checks."
                : "The run finished with nothing more to say."}
        </p>
        {words && <CodeBlock code={words} label="Details" wrap />}
      </div>
    </Peek>
  );
}

export default definePeeks([
  { kind: "check", label: "Check", section: "Checks", to: (id) => ({ to: "/health", search: { issue: id } }), Body: CheckPeek },
  { kind: "fix", label: "Fix", section: "Checks", to: (id) => ({ to: "/health", search: { tab: "fixes", fix: id } }), Body: FixPeek },
  { kind: "fixrun", label: "Fix run", section: "Checks", to: () => ({ to: "/health", search: {} }), Body: FixRunPeek },
]);
