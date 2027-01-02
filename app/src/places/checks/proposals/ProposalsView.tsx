// Checks › Proposals (SY-52; Stage L items L7.1 and L7.3): every change Synapse suggests, in the
// growth loop's order (to review, on trial, archived), with "make this a skill" leading.
//
// - The list follows the loop. Trials count their days, so a proposal never just disappears.
// - A make-skill offer opens with the one needs-you block, then the evidence (the sessions the same
//   steps came from) and the draft with its guess, test and window, so it can be judged here.
// - An offer not drafted yet asks to draft it; drafting runs the agent once, on that press.
// - Any other proposal opens the one review pattern (SY-04).
import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AppFrameInset, Banner, Button, CodeBlock, FieldRow, FieldRowValue, FilterChip, FilterChipGroup, NeedsYou, SectionHeader, Table, TableBody, TableCell,
  TableHead, TableHeader, TableRow, TruncatedText, toast, useAppFrame,
} from "@unicron/ui";
import { api, growthQuery, makeSkillQuery, proposalsQuery } from "@/lib/engine";
import type { GrowthStage } from "@/generated/GrowthStage";
import type { MakeSkillOffer } from "@/generated/MakeSkillOffer";
import type { Gathering } from "@/generated/Gathering";
import { accountsQuery } from "@/shared/gather";
import { chatAccount } from "@/lib/chat";
import { DraftInWarpcore } from "@/shared/DraftInWarpcore";
import { Gone, ListDetail, NothingChosen, useAddressSelection } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { ProposalReview, count3 } from "@/shared/review";
import { RowWithActions } from "@/shared/row-actions";
import { usePlaceFact } from "@/shell/Shell";
import { ChecksHead } from "../ChecksView";
import { STAGES, STAGE_WORD, draftHead, eachTime, needsYouBody, rowMetaOf, rowStatusOf, rowsByStage, seenDay, skillName, windowWords, type Row } from "./model";

/** The evidence: each session the same steps were done in, then the steps themselves. */
function Evidence({ offer }: { offer: MakeSkillOffer }) {
  return (
    <section aria-labelledby="make-skill-evidence" className="flex min-w-0 flex-col">
      <SectionHeader id="make-skill-evidence" title="Evidence · same steps" count={offer.seen.length} level={3} />
      <Table label="Sessions with the same steps">
        <colgroup>
          <col className="w-[72px]" />
          <col />
          <col className="w-[124px]" />
        </colgroup>
        <TableHeader>
          <TableRow>
            <TableHead>Date</TableHead>
            <TableHead>App</TableHead>
            <TableHead>Project</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {offer.seen.map((s) => (
            <TableRow key={s.session}>
              <TableCell>{seenDay(s.date)}</TableCell>
              <TableCell>{s.app}</TableCell>
              <TableCell>
                <span className="block break-all">{s.project}</span>
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      <p className="type-caption pt-2 pb-3 text-text-secondary">{eachTime(offer.steps)}</p>
    </section>
  );
}

/** The draft skill and its change record: guess, test, window. */
function DraftSide({ offer }: { offer: MakeSkillOffer }) {
  const d = offer.draft;
  if (!d) return null;
  return (
    <section aria-label="The draft" className="flex min-w-0 flex-col gap-3">
      <CodeBlock code={draftHead(d.text)} label={`${d.path.split("/").slice(-2).join("/")} · draft`} copyLabel="Copy the draft" wrap />
      <div className="flex flex-col">
        <FieldRow label="Guess">
          <FieldRowValue truncate="wrap">{d.guess}</FieldRowValue>
        </FieldRow>
        <FieldRow label="Test">
          <FieldRowValue truncate="wrap">{d.test}</FieldRowValue>
        </FieldRow>
        <FieldRow label="Window">
          <FieldRowValue truncate="wrap">{windowWords(d.window_days, new Date())}</FieldRowValue>
        </FieldRow>
      </div>
    </section>
  );
}

/** A make-skill offer: the needs-you block, the evidence and the draft (SY-52's selected proposal). */
function OfferDetail({ offer }: { offer: MakeSkillOffer }) {
  const queries = useQueryClient();
  const accounts = useQuery(accountsQuery);
  const account = chatAccount(accounts.data?.accounts ?? []);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const refresh = () => Promise.all(["make_skill", "growth", "proposals", "proposal", "overview"].map((key) => queries.invalidateQueries({ queryKey: [key] })));
  // Drafting runs the agent; the view polls until the proposal is saved.
  useQuery({
    queryKey: ["gather_run", offer.gathering],
    queryFn: async () => {
      const g = await api<Gathering>("gather_run", { id: offer.gathering });
      if (g.state !== "drafting") {
        await refresh();
        if (g.state === "refused" || g.state === "failed") setError(g.reasons.join(" ") || "The draft wasn't made.");
      }
      return g;
    },
    enabled: !!offer.gathering,
    refetchInterval: 1000,
  });
  const run = async (what: () => Promise<unknown>, done: string) => {
    setBusy(true);
    setError(null);
    try {
      await what();
      await refresh();
      toast(done);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };
  const drafted = !!offer.proposal;
  const action = drafted ? (
    <Button variant="default" loading={busy} onClick={() => void run(() => api("apply", { id: offer.proposal }), `${offer.title}: on trial`)}>
      Apply on trial
    </Button>
  ) : (
    <Button
      variant="default"
      loading={busy || !!offer.gathering}
      disabled={!account}
      disabledReason={account ? undefined : "Connect an agent app first"}
      onClick={() => void run(() => api("make_skill_draft", { key: offer.key, id: account!.id }), "Drafting the skill")}
    >
      {offer.gathering ? "Drafting" : "Draft the skill"}
    </Button>
  );
  // Not now: a draft is turned down and these steps aren't offered again; an offer not drafted
  // comes back after three more sessions.
  const later = (
    <>
      {!drafted && !offer.gathering && <DraftInWarpcore make="skill" about={offer.topic} seen={`${offer.summary}\n${eachTime(offer.steps)}`} />}
      <Button
        variant="secondary"
        disabled={busy}
        onClick={() =>
          void run(
            () => (drafted ? api("dismiss", { id: offer.proposal }) : api("make_skill_later", { key: offer.key })),
            drafted ? `${offer.title}: turned down` : `${offer.title}: later`,
          )
        }
      >
        Not now
      </Button>
    </>
  );
  return (
    <AppFrameInset>
      <div className="flex flex-col gap-6 pb-12">
        <NeedsYou look="card" title="Needs you · make this a skill" body={needsYouBody(offer)} action={action} secondaryAction={later} announce={false} />
        {error && <Banner tone="critical" title="Couldn't do that">{error}</Banner>}
        <div className="grid grid-cols-1 gap-8 lg:grid-cols-2">
          <Evidence offer={offer} />
          <DraftSide offer={offer} />
        </div>
        {drafted && offer.draft && (
          <p className="type-caption text-text-secondary">
            The full change for {skillName(offer.draft.path)} is under Fixes.
          </p>
        )}
      </div>
    </AppFrameInset>
  );
}

export function ProposalsView({ fix, offer: offerKey }: { fix?: string; offer?: string }) {
  const frame = useAppFrame();
  const growth = useQuery(growthQuery);
  const offersQ = useQuery(makeSkillQuery);
  const proposals = useQuery(proposalsQuery);
  const [, selectFix] = useAddressSelection("fix", ["offer"]);
  const [, selectOffer] = useAddressSelection("offer", ["fix"]);
  const offers = offersQ.data?.offers ?? [];
  const rows = rowsByStage(growth.data?.items ?? [], offers);
  const [picked, setPicked] = useState<GrowthStage | null>(null);
  const selectedKey = fix ?? offerKey;
  const own = STAGES.find((s) => rows[s].some((r) => r.key === selectedKey));
  const stage: GrowthStage = picked ?? own ?? "review";
  const known = !!growth.data;
  const waiting = rows.review.length;
  usePlaceFact(known ? `${count3(waiting)} to review` : null);

  const all = rows.review.concat(rows.trial, rows.archived);
  const chosen = all.find((r) => r.key === selectedKey);
  // Beside the detail, the first row to review opens by itself.
  const open: Row | undefined = chosen ?? (frame.split && stage === "review" ? rows.review[0] : undefined);
  const select = (r: Row) => (r.kind === "offer" ? selectOffer(r.key) : selectFix(r.key));

  const list = (
    <>
      <ChecksHead
        overline={known ? `Proposals · ${count3(waiting)} to review` : "Proposals"}
        title="Proposals"
        count={known ? waiting : undefined}
        sub="Changes Synapse suggests to your rules, skills and harnesses."
      />
      {known && (
        <AppFrameInset>
          <div className="flex flex-wrap items-center gap-2 pb-6">
            <FilterChipGroup label="Show" value={stage} onValueChange={(v) => setPicked(STAGES.includes(v as GrowthStage) ? (v as GrowthStage) : "review")}>
              {STAGES.map((s) => (
                <FilterChip key={s} value={s} count={rows[s].length}>
                  {STAGE_WORD[s]}
                </FilterChip>
              ))}
            </FilterChipGroup>
          </div>
        </AppFrameInset>
      )}
      <div className="flex flex-col gap-8 pb-8">
        <ListRead
          name="Proposals"
          loadingLabel="Reading the proposals"
          read={growth}
          empty={rows[stage].length === 0}
          emptyWords={{ overline: `${STAGE_WORD[stage]} · 0`, title: stage === "review" ? "Nothing to review." : stage === "trial" ? "Nothing on trial." : "Nothing archived yet." }}
          failedTitle="Couldn't read the proposals"
        >
          <AppFrameInset>
            <SectionHeader title={STAGE_WORD[stage]} count={rows[stage].length} level={3} />
          </AppFrameInset>
          <ul aria-label={STAGE_WORD[stage]} className="flex flex-col">
            {rows[stage].map((r) => (
              <RowWithActions
                key={r.key}
                title={<TruncatedText lines={2}>{r.title}</TruncatedText>}
                meta={rowMetaOf(r)}
                status={rowStatusOf(r)}
                selected={frame.split && open?.key === r.key}
                onClick={() => select(r)}
                actions={{ leading: { label: "Open", icon: "document", run: () => select(r), reversible: true } }}
              />
            ))}
          </ul>
        </ListRead>
      </div>
    </>
  );

  const saved = proposals.data?.find((p) => open?.kind === "proposal" && p.id === open.key);
  const offer = open?.kind === "offer" ? open.offer : open?.kind === "proposal" && open.item.stage === "review" ? open.offer : undefined;
  const lost = !!selectedKey && !chosen && known && !!offersQ.data;
  const detail = offer ? (
    <OfferDetail key={offer.key} offer={offer} />
  ) : saved && proposals.data ? (
    <ProposalReview key={saved.id} proposal={saved} all={proposals.data} kind="fix" as="column" onOpen={(id) => selectFix(id)} />
  ) : (
    <AppFrameInset>{lost ? <Gone onBack={() => selectFix(undefined)} /> : <NothingChosen section="Proposals" thing="a proposal" />}</AppFrameInset>
  );

  return <ListDetail label="Proposals" thing="a proposal" open={!!chosen || lost} onBack={() => selectFix(undefined)} list={list} detail={detail} />;
}
