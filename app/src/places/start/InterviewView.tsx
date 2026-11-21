// The interview (Stage L item L6.2; plan 18 §7.2, D243, D263; SY-82, SY-84).
// - The interview (SY-82): the live chat first, the question being asked always last, right above
//   the box to answer it; on the right, progress three ways (question n of 7, a bar, minutes left),
//   every topic of the script, and the follow-ups so far. "Skip to starter personas" stays in the
//   footer (D263).
// - The tailored setup (SY-84): a table of each part, what it gives, and the answer it came from;
//   the setup's size on the right; the closest persona named only as context. No persona pick.
//
// The engine decides every step (`interview_next`) and builds the setup from the answers with no
// model (`interview_plan`). The agent's part is saying each step in its own words
// (`interview_ask`, followed with `bridge_run`, read with `interview_said`); with no agent app
// connected, or when its run gives nothing usable, the script's own words are shown.
//
// Unicron parts the designs use that the code library doesn't have yet: the horizontal Stepper
// (StepsFolio stands in, as on the other start screens) and the compact vertical Stepper for the
// script (Steps stands in, a taller row).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import {
  Button, ChatMessage, Composer, EmptyState, ListRow, Metric, Progress as Meter, SectionHeader, Skeleton, Step, Steps, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, TextField, Tile, buttonVariants, cn,
} from "@unicron/ui";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeRun } from "@/generated/BridgeRun";
import type { InterviewStep } from "@/generated/InterviewStep";
import type { Placement } from "@/generated/Placement";
import type { StartOptions } from "@/generated/StartOptions";
import type { TailoredRow } from "@/generated/TailoredRow";
import type { TailoredSize } from "@/generated/TailoredSize";
import type { Spec } from "@/lib/create";
import { chatAccount, clock } from "@/lib/chat";
import { api } from "@/lib/engine";
import {
  PART_LABEL, answer, ask, changed, closestLine, fromCell, isAsked, load, meta, minutesLeft, questionLine, repliesOf, save, share, shortCount, skillsLine, stepKey, storage, thread, topicStep, type Session,
} from "@/lib/interview";
import { counted } from "@/lib/remedy";
import { kept, loadSkills, saveSkills, skillsParam, type KeptSkills } from "@/lib/interview-skills";
import { useSkillDraft } from "@/lib/skill-draft";
import { stepOverline, type FlowStep } from "@/lib/start";
import { extraOf, linksIn, load as loadResearch } from "@/lib/research";
import { Frame, Head } from "./StartView";
import { PATH } from "./route";

/** `interview_plan`'s answer. */
export type InterviewPlan = {
  spec: Spec;
  placements: Placement[];
  rows: TailoredRow[];
  size: TailoredSize;
  closest: { id: string; name: string };
  runner_up: { id: string; name: string | null } | null;
  session_tokens: number;
  named: boolean;
  complete: boolean;
  files: { path: string; purpose: string | null; bytes: number }[];
  errors: unknown[];
};

const accountsQuery = { queryKey: ["bridge_agents"], queryFn: () => api<{ accounts: BridgeAccount[] }>("bridge_agents"), staleTime: 30_000 };
const optionsQuery = { queryKey: ["start_options"], queryFn: () => api<StartOptions>("start_options"), staleTime: Infinity };

// What the person kept from "Research my public work" (L6.3, SY-83), or their pasted bio, goes
// with the replies; nothing else from that step reaches the setup.
// The skills drafted from the answers that the person kept go too (X16 fixes).
export const interviewPlanQuery = (replies: ReturnType<typeof repliesOf>, name = "", extra = { ...extraOf(loadResearch(storage())), ...skillsParam(loadSkills(storage())) }) => ({
  queryKey: ["interview_plan", replies, name, extra],
  queryFn: () => api<InterviewPlan>("interview_plan", { ...(name ? { replies, name } : { replies }), ...extra }),
  staleTime: Infinity,
});

/** The interview as this window holds it, saved on every change so "Save and exit" can come back. */
function useSession(): [Session, (f: (s: Session) => Session) => void] {
  const [session, setSession] = useState<Session>(() => load(storage()));
  useEffect(() => save(storage(), session), [session]);
  const update = useCallback((f: (s: Session) => Session) => setSession((s) => f(s)), []);
  return [session, update];
}

/** Whether an interview has been started and saved in this window. */
export const hasSavedInterview = (): boolean => load(storage()).replies.length > 0;

/** The saved interview's replies, for the preview's plan. */
export const savedReplies = () => repliesOf(load(storage()));

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Links given for "Research my public work": the setup comes after that step (SY-83). */
const researchFirst = (s: Session): boolean => linksIn(s.replies.find((r) => r.question === "research" && !r.follow_up)?.text ?? "").length > 0;

/** SY-82: the interview. */
export function Interview() {
  const navigate = useNavigate();
  const [session, update] = useSession();
  const replies = useMemo(() => repliesOf(session), [session]);
  const next = useQuery({ queryKey: ["interview_next", replies], queryFn: () => api<InterviewStep>("interview_next", { replies }), placeholderData: keepPreviousData });
  const accounts = useQuery(accountsQuery);
  const options = useQuery(optionsQuery);
  const account = chatAccount(accounts.data?.accounts ?? []);
  const step = next.data;
  const key = step?.question ? stepKey(step.question, step.follow_up) : null;
  const [saying, setSaying] = useState<string | null>(null);
  const [text, setText] = useState("");
  const live = useRef(true);
  useEffect(() => () => void (live.current = false), []);
  const end = useRef<HTMLDivElement>(null);

  // A step not put to the person yet: the agent says it, or the script's own words stand.
  useEffect(() => {
    if (!step || step.kind !== "ask" || !key || !step.question || next.isPlaceholderData || isAsked(session, key) || saying === key || accounts.isPending) return;
    const question = step.question;
    setSaying(key);
    void (async () => {
      let words = step.text;
      let agent = false;
      if (account) {
        try {
          const started = await api<{ run: BridgeRun }>("interview_ask", { id: account.id, replies });
          for (let run = started.run; run.state === "running" && live.current; run = await api<BridgeRun>("bridge_run", { id: run.id })) await wait(800);
          const said = await api<{ text: string; agent: boolean }>("interview_said", { run: started.run.id });
          words = said.text;
          agent = said.agent;
        } catch {
          // The script's own words.
        }
      }
      if (!live.current) return;
      update((s) => ask(s, { key, question, follow_up: step.follow_up, text: words, agent, at: new Date().toISOString() }));
      setSaying(null);
    })();
  }, [step, key, session, saying, account, accounts.isPending, next.isPlaceholderData, replies, update]);

  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [session, saying]);

  const send = (value: string) => {
    update((s) => answer(s, value, new Date().toISOString()));
    setText("");
  };
  const waiting = !!key && !isAsked(session, key);
  const done = step?.kind === "done";
  const suggested = step?.suggest ? options.data?.personas.find((p) => p.id === step.suggest?.persona) : undefined;
  const p = step?.progress;
  const skills = useDraftedSkills(replies);
  // Where the person is: the section, and the question within it.
  const at: FlowStep = { current: 2, total: 4, title: "About you", ...(p ? { sub: { current: done ? p.total : p.current, total: p.total } } : {}) };

  return (
    <Frame
      step={at}
      action={<Link to={PATH} className={cn(buttonVariants({ variant: "secondary" }))}>Save and exit</Link>}
      footer={
        <>
          <p className="type-caption flex-1 text-text-secondary">Answers stay on this Mac · skip any question</p>
          <Button variant="secondary" onClick={() => void navigate({ to: PATH, search: { view: "personas" } })}>Skip to starter personas</Button>
        </>
      }
    >
      <Head overline={stepOverline(at, "question")} title="Tell me how you work" line="Answer in your own words, as briefly as you like." />
      {next.isError ? (
        <EmptyState tone="critical" overline="Interview // not started" title="Couldn't start the interview." body={String(next.error)} actionLabel="Try again" onAction={() => void next.refetch()} />
      ) : (
        <div className="flex flex-col gap-12 lg:flex-row lg:items-start">
          <section aria-label="Interview" className="flex min-w-0 flex-1 flex-col gap-4">
            {thread(session).map((x) =>
              x.kind === "asked" ? (
                <ChatMessage key={x.asked.key} role="agent" meta={meta(brand.name, clock(x.asked.at), x.asked.follow_up)}>{x.asked.text}</ChatMessage>
              ) : (
                <ChatMessage key={`${x.reply.question}:${x.reply.follow_up}:reply`} role="user" meta={meta("You", clock(x.reply.at))}>{x.reply.text}</ChatMessage>
              ),
            )}
            {(waiting || !step) && <ChatMessage role="agent" meta={brand.name} state="streaming" phase="writing" />}
            {done && (
              <ChatMessage role="agent" meta={meta(brand.name, clock(new Date()))}>
                That's everything. Your setup is ready to look over.
              </ChatMessage>
            )}
            {suggested && !done && (
              <div className="flex flex-wrap items-center gap-3">
                <p className="type-caption flex-1 text-text-secondary">Closest starter persona so far: {suggested.name}</p>
                <Button variant="secondary" onClick={() => void navigate({ to: PATH, search: { view: "preview", pick: suggested.id } })}>Use {suggested.name}</Button>
              </div>
            )}
            {done ? (
              <div>
                <Button onClick={() => void navigate({ to: PATH, search: { view: researchFirst(session) ? "research" : "setup" } })}>See your setup</Button>
              </div>
            ) : (
              // Unicron's Composer draws its field 40 px tall; on a touch screen it takes 44 (contract 6.6) until Unicron does.
              <div className="pointer-coarse:[&_[data-slot=composer-field]]:min-h-11">
                <Composer value={text} onValueChange={setText} onSend={send} label="Your answer" placeholder={'Type your answer, or say "skip"'} sending={waiting} />
              </div>
            )}
            <div ref={end} />
          </section>
          {p && (
            <div className="w-full shrink-0 lg:w-85">
            <Tile edge="none">
              <div className="flex flex-col gap-4">
                <p className="type-overline text-text-label">Progress</p>
                <p className="type-subtitle text-text-body">{done ? "All questions answered" : questionLine(p)}</p>
                <Meter value={share(p)} aria-label="Questions answered" />
                <p className="type-caption text-text-secondary">{minutesLeft(p)}</p>
                <SectionHeader title="The script" />
                <Steps>
                  {p.topics.map((t, n) => {
                    const s = topicStep(t);
                    return <Step key={t.id} index={String(n + 1).padStart(2, "0")} title={t.topic} status={s.status} statusLabel={s.label} />;
                  })}
                </Steps>
                <p className="type-caption text-text-secondary">Follow-ups so far: {p.follow_ups}</p>
                <DraftedSkills {...skills} />
              </div>
            </Tile>
            </div>
          )}
        </div>
      )}
    </Frame>
  );
}

const SETUP_STEP: FlowStep = { current: 3, total: 4, title: "Your setup" };

/** What the person does, from their answers so far: the work they ship and what they use agents for. */
const aboutOf = (replies: ReturnType<typeof repliesOf>) => {
  const said = (id: string) => replies.filter((r) => r.question === id).map((r) => r.text).join(". ");
  return { role: said("ship"), summary: said("use"), interests: "" };
};

/**
 * The first skills, drafted by an agent from the answers once the person stops typing (X16
 * fixes), kept in this window with the ones they dropped.
 */
function useDraftedSkills(replies: ReturnType<typeof repliesOf>) {
  const about = useMemo(() => aboutOf(replies), [replies]);
  const draft = useSkillDraft(about);
  const [k, setK] = useState<KeptSkills>(() => loadSkills(storage()));
  useEffect(() => {
    if (draft.skills) setK((was) => ({ skills: draft.skills ?? [], dropped: was.dropped }));
  }, [draft.skills]);
  useEffect(() => saveSkills(storage(), k), [k]);
  const drop = (name: string) => setK((was) => ({ ...was, dropped: [...was.dropped, name] }));
  return { shown: kept(k), drafting: draft.drafting, drop };
}

/** The drafted skills in the progress panel: each can be dropped. */
function DraftedSkills({ shown, drafting, drop }: ReturnType<typeof useDraftedSkills>) {
  if (!drafting && shown.length === 0) return null;
  return (
    <section aria-label="Your first skills" className="flex flex-col">
      <SectionHeader title="Your first skills" count={shown.length} />
      {drafting && <p role="status" className="type-caption text-text-secondary">Drafting skills from your answers…</p>}
      <ul className="flex flex-col">
        {shown.map((s) => (
          <ListRow key={s.name} render={<li />} size="compact" title={s.name} meta={s.desc} metaStyle="plain" action={<Button variant="ghost" onClick={() => drop(s.name)}>Drop</Button>} />
        ))}
      </ul>
    </section>
  );
}

/** SY-84: what the interview built, and the answer each part came from. */
export function Setup() {
  const navigate = useNavigate();
  const [session, update] = useSession();
  const replies = useMemo(() => repliesOf(session), [session]);
  const plan = useQuery({ ...interviewPlanQuery(replies), placeholderData: keepPreviousData, enabled: replies.length > 0 });
  const next = useQuery({ queryKey: ["interview_next", replies], queryFn: () => api<InterviewStep>("interview_next", { replies }), enabled: replies.length > 0 });
  const [editing, setEditing] = useState(false);
  const p = plan.data;
  return (
    <Frame
      step={SETUP_STEP}
      action={<Link to={PATH} className={cn(buttonVariants({ variant: "secondary" }))}>Save and exit</Link>}
      footer={
        <>
          <p className="type-caption flex-1 text-text-secondary">Step 3 of 4 · nothing is written yet</p>
          <Button variant="secondary" disabled={!p} onClick={() => setEditing((e) => !e)}>{editing ? "Done changing" : "Change something"}</Button>
          <Button disabled={!p || !p.complete} onClick={() => void navigate({ to: PATH, search: { view: "preview", pick: "interview" } })}>
            Preview {p ? counted(p.files.length, "file") : "the files"}
          </Button>
        </>
      }
    >
      <Head overline={stepOverline(SETUP_STEP)} title="Your setup, built from your answers" line="Change anything here." />
      {replies.length === 0 || (p && !p.complete) ? (
        <EmptyState overline="Setup // not built" title="The interview isn't finished." body="Answer the rest, or skip them." actionLabel="Back to the interview" onAction={() => void navigate({ to: PATH, search: { view: "interview" } })} />
      ) : plan.isPending ? (
        <Skeleton variant="row" />
      ) : plan.isError ? (
        <EmptyState tone="critical" overline="Setup // not built" title="Couldn't build the setup." body={String(plan.error)} actionLabel="Try again" onAction={() => void plan.refetch()} />
      ) : p ? (
        <div className="flex flex-col gap-12 lg:flex-row lg:items-start">
          <div className="flex min-w-0 flex-1 flex-col gap-8">
            <Table label="What it built" containerClassName="flex-1">
              <TableHeader>
                <TableRow>
                  <TableHead>Part</TableHead>
                  <TableHead>What you get</TableHead>
                  <TableHead>From your answer</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {p.rows.map((r) => (
                  <TableRow key={r.part}>
                    <TableCell>{PART_LABEL[r.part] ?? r.part}</TableCell>
                    <TableCell>{r.gives}</TableCell>
                    <TableCell>{fromCell(r)}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
            {editing && <ChangeAnswers session={session} topics={next.data?.progress.topics ?? []} onChange={update} />}
          </div>
          <aside aria-label="At a glance" className="flex w-full shrink-0 flex-col gap-4 lg:w-75">
            <SectionHeader title="At a glance" />
            <div className="grid grid-cols-2 gap-4">
              <Metric label="Skills" value={String(p.size.skills)} delta={skillsLine(p.size)} />
              <Metric label="Sources" value={String(p.size.sources)} delta={p.size.licensed ? "All licensed" : "Licences to check"} />
            </div>
            <Metric label="Read at each session start" value={shortCount(p.session_tokens)} delta="tokens" />
            <p className="type-caption text-text-secondary">{closestLine(p.closest, p.runner_up, p.size.added_defaults.length)}</p>
          </aside>
        </div>
      ) : null}
    </Frame>
  );
}

/** Each answer as a field: a change rebuilds the setup from the new words, with no model. */
function ChangeAnswers({ session, topics, onChange }: { session: Session; topics: { id: string; topic: string }[]; onChange: (f: (s: Session) => Session) => void }) {
  const mains = session.replies.filter((r) => !r.follow_up);
  const [draft, setDraft] = useState<Record<string, string>>(() => Object.fromEntries(mains.map((r) => [r.question, r.text])));
  return (
    <form
      aria-label="Change your answers"
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        onChange((s) => changed(s, draft));
      }}
    >
      <SectionHeader title="Your answers" count={mains.length} />
      {mains.map((r) => (
        <TextField key={r.question} label={topics.find((t) => t.id === r.question)?.topic ?? r.question} value={draft[r.question] ?? ""} onChange={(e) => setDraft((d) => ({ ...d, [r.question]: e.target.value }))} />
      ))}
      <div>
        <Button type="submit" variant="secondary">Rebuild the setup</Button>
      </div>
    </form>
  );
}

/** The preview after the interview: the setup's spec under the person's name. */
export function useInterviewPreview(name: string) {
  const replies = useMemo(() => savedReplies(), []);
  return useQuery({ ...interviewPlanQuery(replies, name), enabled: !!name && replies.length > 0 });
}
