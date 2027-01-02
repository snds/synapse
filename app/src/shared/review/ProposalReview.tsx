// A saved proposal under review (the briefs' Y-09): a fix drafted for Checks, or a change to a
// harness. Both are the service's proposals and are decided the same way: Approve writes it
// (`apply`, compare and swap: nothing is written if a file changed since the draft), Reject asks
// first and closes it for good (`dismiss`), Undo puts an applied one back (`undo`). Nothing is
// called before a button is pressed.
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Badge, Banner, Button, FieldRow, FieldRowValue, SectionHeader, toast } from "@unicron/ui";
import { agentFixJobsQuery, api, proposalQuery, type SavedProposal } from "@/lib/engine";
import { ago } from "@/lib/resume";
import { harnessesQuery } from "@/shared/queries";
import { asState, contextRows, decidedWords, overlineParts, recordRows, replacementOf, reviewRow, splitDiff, STATE_WORDS, STATUS_WORD, type ChangeRecord } from "./model";
import type { ReviewContext } from "@/lib/engine";
import { REJECT_CHANGE, REJECT_FIX } from "./RejectConfirm";
import { ReviewLayout, ReviewOverline, type ReviewDecision, type ReviewFact } from "./ReviewLayout";

/** Which list a proposal stands in: Checks' Fixes, or Harnesses' Review. */
export type ProposalKind = "fix" | "harness";

/** The address of a proposal's review, by its kind. */
export const reviewAddress = (kind: ProposalKind, id: string) =>
  kind === "harness" ? { to: "/harnesses", search: { tab: "review", proposal: id } } : { to: "/health", search: { tab: "fixes", fix: id } };

/** Who filed it, when the app knows: an agent fix run's proposal is Claude Code's (Y-09, row 1). */
export function useFiledBy(id: string | undefined): string | null {
  const jobs = useQuery(agentFixJobsQuery);
  return id && jobs.data?.some((j) => j.proposal?.id === id) ? "Claude Code" : null;
}

const sentence = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);
const drafted = (iso: string) => {
  const t = Date.parse(iso);
  return Number.isNaN(t) ? iso : new Date(t).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
};

/** One column of SY-04's pair: a section header over its field rows. */
function Column({ title, rows }: { title: string; rows: { label: string; value: string }[] }) {
  return (
    <section className="flex min-w-0 flex-col">
      <SectionHeader title={title} level={3} />
      {rows.map((r) => (
        <FieldRow key={r.label} size="stacked" label={r.label}>
          <FieldRowValue truncate="wrap">{r.value}</FieldRowValue>
        </FieldRow>
      ))}
    </section>
  );
}

/**
 * SY-04's two columns under the diff (Stage L L1.5): the review context (plan 12) and the change
 * record (plan 16: the guess, the test that checks it, and the window before a verdict). Side by
 * side on a desktop, one above the other on a phone.
 */
export function ContextAndRecord({ context, record }: { context?: ReviewContext; record: ChangeRecord }) {
  const rows = contextRows(context);
  return (
    <div data-slot="context-and-record" className="grid grid-cols-1 gap-6 md:grid-cols-2">
      {rows.length > 0 && <Column title="Review context" rows={rows} />}
      <Column title="Change record" rows={recordRows(record)} />
    </div>
  );
}

/** The calls behind the buttons, and what each says when it is done (cross-app decisions 1 and 12). */
export function useProposalCalls(id: string, title: string) {
  const queries = useQueryClient();
  const refresh = () => Promise.all(["proposals", "proposal", "overview", "harnesses"].map((key) => queries.invalidateQueries({ queryKey: [key] })));
  const call = async (method: "apply" | "dismiss" | "undo") => {
    await api<SavedProposal>(method, { id });
    await refresh();
  };
  const undo = async () => {
    await call("undo");
    toast("Undone");
  };
  return {
    approve: async () => {
      await call("apply");
      toast(decidedWords("approved", title), { action: { label: "Undo", onClick: () => void undo().catch((e) => toast.error(`Nothing was put back: ${String(e)}`)) } });
    },
    reject: async () => {
      await call("dismiss");
      toast(decidedWords("rejected", title));
    },
    undo,
  };
}

export function ProposalReview({ proposal: p, all, kind, as, onOpen }: {
  proposal: SavedProposal;
  /** Every proposal the service lists, to name the one that replaced this. */
  all: readonly SavedProposal[];
  kind: ProposalKind;
  as: "column" | "peek";
  /** Opens another proposal's review (the replacement). */
  onOpen?: (id: string) => void;
}) {
  const detail = useQuery(proposalQuery(p.id));
  const harnesses = useQuery(harnessesQuery);
  const by = useFiledBy(p.id);
  const calls = useProposalCalls(p.id, p.title);
  const state = asState(p.state);
  const row = reviewRow(state);

  const context = detail.data?.context ?? detail.data?.proposed_with;
  const record = detail.data?.record ?? p.record;
  const weigh = !record && context?.needed
    ? [context.reason, ...context.parts.map((part) => `${part.title}: ${part.items.join("; ")}`)].filter(Boolean).join("\n")
    : undefined;
  const facts: ReviewFact[] =
    kind === "harness"
      ? [
          // The drawn Adds and Runs on have no data behind them (app spec gap 8's neighbours): left out.
          { label: "Why", value: sentence(p.why) },
          { label: "What to weigh", value: weigh },
          { label: "State", value: state === "proposed" ? undefined : STATE_WORDS[state] },
        ]
      : [
          { label: "What it does", value: sentence(p.why) },
          { label: "What to weigh", value: weigh },
          { label: "State", value: STATE_WORDS[state] },
          { label: "Drafted", value: drafted(p.created) },
        ];

  // The run that filed it is held at its gate: said, compact, and Approve stays (Y-09, states).
  const held = harnesses.data?.runs.find((r) => r.result === "blocked" && r.proposals.includes(p.id));
  const replacement = replacementOf(p, all);
  const notices = (
    <>
      {state === "superseded" && (
        <Banner
          tone="info"
          title={replacement ? `Replaced by “${replacement.title}”` : "Replaced by a newer draft"}
          body="The file changed after this was drafted, so a fresh change was made."
          action={replacement && onOpen ? <Button variant="ghost" size="sm" onClick={() => onOpen(replacement.id)}>Open it</Button> : undefined}
        />
      )}
      {held && state === "proposed" && (
        <Banner size="compact" tone="warning" title="The run that filed this is held." body={held.blocked?.note ?? "Its gate is waiting."} />
      )}
    </>
  );

  const decision: ReviewDecision = {
    approve: row.primary === "approve" ? { label: "Approve", icon: "checkmark", run: calls.approve } : undefined,
    reject: row.secondary.includes("reject") ? { label: "Reject", icon: "close", words: kind === "harness" ? REJECT_CHANGE : REJECT_FIX, run: calls.reject } : undefined,
    undo: row.secondary.includes("undo") ? { label: "Undo", icon: "undo", run: calls.undo } : undefined,
  };

  const address = reviewAddress(kind, p.id);
  return (
    <ReviewLayout
      as={as}
      overline={<ReviewOverline parts={overlineParts({ id: p.id, files: p.files.length, drafted: ago(p.created), by })} />}
      title={p.title}
      status={state === "proposed" ? undefined : <Badge>{STATUS_WORD[state]}</Badge>}
      link={{ ...address, webPath: p.files[0] }}
      webPath={p.files[0]}
      facts={facts}
      notices={notices}
      change={{
        files: detail.data?.diff !== undefined ? splitDiff(detail.data.diff) : undefined,
        pending: detail.isPending,
        error: detail.isError ? detail.error : undefined,
        retry: () => void detail.refetch(),
      }}
      afterChange={record ? <ContextAndRecord context={context} record={record} /> : undefined}
      decision={decision}
    />
  );
}
