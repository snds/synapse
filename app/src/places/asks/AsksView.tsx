// Agents ask (the approved Overview, 2027-01-01, decision 10): everything agents ask that can wait,
// in one list beside the open request. The first is open; once you answer, it leaves and the next
// one opens. The words are the agent's own (shared/agent-asks.ts).
import { useEffect } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { AppFrameInset, StatusOrb, TruncatedText, toast, useAppFrame } from "@unicron/ui";
import { useSearch } from "@tanstack/react-router";
import { RunDecisions } from "@/components/HarnessesView";
import { api, proposalQuery } from "@/lib/engine";
import type { SetupPlan, SetupRun } from "@/lib/setup";
import { appName } from "@/places/coordination/words";
import { useAgentAsks } from "@/shared/hooks";
import type { Ask } from "@/shared/agent-asks";
import { ClockTime, metaLine } from "@/shared/ClockTime";
import { DetailColumn, Gone, ListDetail, NothingChosen, choosesFirst, useAddressSelection, useBlockInHead, useCopyItemLink } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";
import { harnessesQuery, setupQuery } from "@/shared/queries";
import { REJECT_CHANGE, ReviewLayout, decidedWords, splitDiff, useProposalCalls } from "@/shared/review";
import { RowWithActions } from "@/shared/row-actions";

/** Who asks, as a person reads it. */
export const asker = (a: Pick<Ask, "by">) => (a.by ? appName(a.by) : "an agent");

const link = (a: Ask) => ({ to: "/asks", search: { ask: a.key } });
const From = ({ ask }: { ask: Ask }) => metaLine(`From ${asker(ask)}`, <ClockTime at={ask.at} />);

const warningOf = (a: Ask): string | undefined =>
  a.failedFirst ? "This loosens a check its own run just failed." : a.risk === "loosens a check" ? "This loosens a check." : a.risk === "changes GitHub" ? "This changes GitHub." : undefined;

function AskRow({ ask, selected, onOpen }: { ask: Ask; selected: boolean; onOpen: () => void }) {
  const copy = useCopyItemLink(link(ask));
  const who = asker(ask);
  return (
    <RowWithActions
      leading={<StatusOrb state="needs-you" />}
      title={<TruncatedText lines={2}>{ask.title}</TruncatedText>}
      meta={<TruncatedText lines={2}>{ask.why}</TruncatedText>}
      detail={metaLine(who[0].toUpperCase() + who.slice(1), ask.risk)}
      selected={selected}
      onClick={onOpen}
      actions={{ leading: { label: "Open", icon: "document", run: onOpen, reversible: true }, menu: [{ label: "Copy link", icon: "link", run: copy }] }}
    />
  );
}

/** A change to files: what it says, Approve or Reject, then the change. */
function ChangeAsk({ ask }: { ask: Ask }) {
  const detail = useQuery(proposalQuery(ask.id));
  const calls = useProposalCalls(ask.id, ask.title);
  return (
    <ReviewLayout
      as="column"
      overline={<From ask={ask} />}
      title={ask.title}
      link={link(ask)}
      facts={[]}
      lead={{ reason: ask.why, warning: warningOf(ask) }}
      change={{
        files: detail.data?.diff !== undefined ? splitDiff(detail.data.diff) : undefined,
        pending: detail.isPending,
        error: detail.isError ? detail.error : undefined,
        retry: () => void detail.refetch(),
      }}
      decision={{ approve: { label: "Approve", icon: "checkmark", run: calls.approve }, reject: { label: "Reject", icon: "close", words: REJECT_CHANGE, run: calls.reject } }}
    />
  );
}

/** A setup change: previewed without writing, then approved exactly as previewed (D147). */
function SetupAsk({ ask }: { ask: Ask }) {
  const queries = useQueryClient();
  const setup = useQuery(setupQuery);
  const request = setup.data?.requests.find((r) => r.id === ask.id);
  const target = { name: request?.installer ?? "", arg: request?.arg ?? null, action: request?.action ?? "install" };
  const plan = useQuery({ queryKey: ["setup_plan", target], queryFn: () => api<SetupPlan>("setup_plan", target), enabled: !!request, staleTime: 0, gcTime: 0 });
  const done = (word: "approved" | "rejected") => async () => {
    await queries.invalidateQueries({ queryKey: ["setup"] });
    toast(decidedWords(word, ask.title));
  };
  const p = plan.data;
  const approve = async () => {
    const run = await api<SetupRun>("setup_apply", { ...target, plan_sha: p!.plan_sha, request: ask.id });
    if (!run.ok) throw new Error(run.output.trim().split("\n").at(-1) || "the installer stopped");
    await done("approved")();
  };
  const reject = async () => {
    await api<boolean>("setup_dismiss", { id: ask.id });
    await done("rejected")();
  };
  return (
    <ReviewLayout
      as="column"
      overline={<From ask={ask} />}
      title={ask.title}
      link={link(ask)}
      facts={[]}
      lead={{ reason: ask.why, warning: p?.risk === "walls" ? "This changes sign-ins, or what agents may do." : undefined }}
      change={{ files: p ? splitDiff(p.changes ? p.text : "") : undefined, pending: plan.isPending, error: plan.isError ? plan.error : undefined, retry: () => void plan.refetch() }}
      decision={{
        // Only what was previewed can be approved.
        approve: setup.data?.approvals && p?.changes && p.plan_sha ? { label: "Approve", icon: "checkmark", run: approve } : undefined,
        reject: { label: "Reject", icon: "close", run: reject },
      }}
    />
  );
}

/** A run held for you: each point that is yours, with its two answers. */
function RunAsk({ ask }: { ask: Ask }) {
  const harnesses = useQuery(harnessesQuery);
  const r = harnesses.data?.runs.find((x) => x.run === ask.id);
  if (!r) return null;
  return (
    <DetailColumn overline={<From ask={ask} />} title={ask.title} link={link(ask)}>
      <RunDecisions r={r} h={harnesses.data?.harnesses.find((x) => x.id === r.harness)} />
    </DetailColumn>
  );
}

const BODY = { change: ChangeAsk, setup: SetupAsk, run: RunAsk };

export function AsksView() {
  const frame = useAppFrame();
  const { ask: wanted } = useSearch({ from: "/asks" });
  const { asks, all, read } = useAgentAsks();
  const [, select] = useAddressSelection("ask");
  const blockHere = useBlockInHead();
  const known = read.data !== undefined;
  const named = asks.find((a) => a.key === wanted);
  // An answered request leaves the list, and the address lets go of it: the next one opens.
  const answered = known && !!wanted && !named && all.has(wanted);
  useEffect(() => {
    if (answered) select(undefined, { quiet: true });
  }, [answered, select]);
  const first = choosesFirst({ needsFirst: true, split: frame.split, selected: answered ? undefined : wanted, first: asks[0]?.key });
  const open = named ?? (first ? asks[0] : undefined);
  const lost = known && !!wanted && !named && !answered;
  const Body = open && BODY[open.kind];

  const list = (
    <>
      <PlaceHead title="Agents ask" count={known ? asks.length : undefined} waiting={blockHere} />
      <div className="pb-8">
        <ListRead name="Agents ask" loadingLabel="Reading what agents ask" read={read} empty={asks.length === 0} emptyWords={{ title: "Nothing waits." }} failedTitle="Couldn't read what agents ask">
          <ul aria-label="Agents ask" className="flex flex-col">
            {asks.map((a) => <AskRow key={a.key} ask={a} selected={frame.split && open?.key === a.key} onOpen={() => select(a.key)} />)}
          </ul>
        </ListRead>
      </div>
    </>
  );
  const detail = open && Body ? <Body key={open.key} ask={open} /> : <AppFrameInset>{lost ? <Gone onBack={() => select(undefined)} /> : asks.length > 0 ? <NothingChosen section="Agents ask" thing="a request" /> : null}</AppFrameInset>;
  return <ListDetail label="Agents ask" thing="a request" list={list} detail={detail} open={!!named || lost} onBack={() => select(undefined)} />;
}
