// "Ask first" (Stage 4 item 12, D199; the briefs' Y-26; cross-app decisions 2): an agent wants to
// run a tool that may change something, for an identity whose rules say "ask first". The person
// has 2 minutes to say yes or no, without losing their place; no answer is a no.
//
// It arrives by itself as the needs-you block (the strip on a phone) and, with the window behind
// others, a notification. Each opens this layer: a review dialog, a sheet on a phone. The first
// call is the agent's prompt, in the needs-you look; "Deny" is the safe answer, so it is the
// solid button and takes focus, and "Allow once" is a text button. Keys answer by meaning (N
// denies, Y allows), never by place. The other calls wait in a list under it, and each can be
// made the prompt. Nothing here runs from a swipe, a link or a notification.
import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AdaptiveDialog, AgentPrompt, Button, CodeBlock, EmptyState, ListRow, SectionHeader, agentPromptStateCopy, toast } from "@unicron/ui";
import {
  answeredWords, approvals, approvalsQuery, argumentsShown, ARGUMENTS_LABEL, ASK_FIRST_LINE, callSummary, errorText, onOpenApprovals, OUT_OF_TIME,
  reachMessage, secondsLeft, serviceName, setApprovalsLayerOpen, spokenAt, spokenPoint, timeLeft, TOO_LATE, type Timed,
} from "@/lib/approvals";
import { two } from "../status";
import { useNow } from "../phone/clock";

// The prompt's own word for a call that ran out is this app's (Unicron keeps its words in a table to swap).
agentPromptStateCopy.timedOut = OUT_OF_TIME;

const DENY = "deny";
const ALLOW = "allow";
/** Deny is the safe answer: solid, focused, and what no answer does. Each names its key, so a key means the same wherever its button sits. */
const OPTIONS = [
  { id: DENY, label: "Deny", safe: true, key: "n" },
  { id: ALLOW, label: "Allow once", key: "y" },
] as const;

/** The layer, over any place; and the three moments a waiting call is said aloud. */
export function AskFirst() {
  const [open, setOpen] = useState(false);
  useEffect(() => onOpenApprovals(() => setOpen(true)), []);
  // While the layer is open it shows the calls itself: the block and the strip leave them out.
  useEffect(() => {
    setApprovalsLayerOpen(open);
    return () => setApprovalsLayerOpen(false);
  }, [open]);
  const view = useQuery(approvalsQuery);
  const waiting = useMemo(() => [...(view.data?.waiting ?? [])].sort((a, b) => a.deadline - b.deadline), [view.data]);
  return (
    <>
      <AskFirstLayer open={open} onOpenChange={setOpen} waiting={waiting} problem={reachMessage(view.data)} />
      <Spoken waiting={waiting} />
    </>
  );
}

function AskFirstLayer({ open, onOpenChange, waiting, problem }: { open: boolean; onOpenChange: (open: boolean) => void; waiting: Timed[]; problem: { title: string; body: string } | null }) {
  const queries = useQueryClient();
  // The call that is the prompt: the one chosen from the list, else the one that runs out first.
  const [picked, setPicked] = useState<number | null>(null);
  const current = waiting.find((w) => w.n === picked) ?? waiting[0];
  const others = waiting.filter((w) => w !== current);
  const now = useNow(open && others.length > 0);
  /** A call that had gone by the time it was answered: said in place, since nothing is left to answer. */
  const [gone, setGone] = useState(false);
  const body = useRef<HTMLDivElement>(null);

  const answer = useMutation({
    mutationFn: ({ w, allow }: { w: Timed; allow: boolean }) => approvals.answer(w.n, allow),
    onMutate: () => setGone(false),
    onSuccess: (answered, { w, allow }) => {
      void queries.invalidateQueries({ queryKey: approvalsQuery.queryKey });
      if (!answered) return setGone(true);
      toast(answeredWords(allow, w));
      setPicked(null);
      // The next call becomes the prompt; with none left the layer has done its job.
      if (waiting.every((x) => x.n === w.n)) onOpenChange(false);
    },
  });
  const sent = answer.isPending || answer.isSuccess ? answer.variables : undefined;
  const mine = sent && current && sent.w.n === current.n;

  const change = (next: boolean) => {
    if (!next) {
      setGone(false);
      setPicked(null);
      answer.reset();
    }
    onOpenChange(next);
  };

  return (
    <AdaptiveDialog
      open={open}
      onOpenChange={change}
      size="review"
      // Focus starts on the safe answer; with nothing to answer, on the close button.
      initialFocus={{ get current() { return body.current?.querySelector<HTMLElement>("button[data-safe]") ?? null; } }}
      overline={`Ask first // ${two(waiting.length)} waiting`}
      title="Waiting for your answer"
      description={ASK_FIRST_LINE}
    >
      <div ref={body} className="flex flex-col gap-6">
        {problem ? (
          <EmptyState overline="Ask first" title={problem.title} body={problem.body} />
        ) : !current ? (
          <EmptyState overline="Ask first // 00" title="Nothing is waiting." />
        ) : (
          <>
            <AgentPrompt
              // One prompt per call: the next call starts fresh, with focus on its own Deny.
              key={current.n}
              kind="permission"
              // In place on a phone too: the layer is already a sheet there.
              layout="inline"
              overline={serviceName(current.service)}
              options={OPTIONS}
              expiresAt={current.deadline}
              // Spoken (below) already says every waiting call at 60, 30 and 10 seconds left, with the
              // layer open or not. The prompt's own announcement (Unicron 33, from 1.1) would say the
              // open call twice, so it is off here.
              announceAt={[]}
              safeAnswer={DENY}
              // The access process refuses a call that ran out by itself; the page answers nothing for it.
              onExpire={() => {}}
              onAnswer={(id) => answer.mutate({ w: current, allow: id === ALLOW })}
              answer={mine && answer.isPending ? (sent.allow ? ALLOW : DENY) : undefined}
              pending={!!mine && answer.isPending}
              error={answer.isError && answer.variables?.w.n === current.n ? `Couldn't answer: ${errorText(answer.error)}` : undefined}
            >
              <p>
                <code className="type-code-inline">{current.tool}</code> on {serviceName(current.service)}
              </p>
              <p>
                As <code className="type-code-inline">{current.identity}</code>, the identity your rules chose.
              </p>
            </AgentPrompt>
            <Written w={current} />
          </>
        )}
        {gone && <p role="status" className="type-caption text-text-secondary">{TOO_LATE}</p>}
        {!problem && others.length > 0 && (
          <section className="flex flex-col gap-3">
            <SectionHeader title="Waiting on you" count={others.length} level={3} />
            <ul className="flex flex-col">
              {others.map((w) => (
                <ListRow
                  key={w.n}
                  render={<li />}
                  size="compact"
                  title={callSummary(w)}
                  meta={`As ${w.identity}`}
                  // The time left is for the eye: a call is said aloud when it arrives and at three points.
                  status={<span aria-hidden>{secondsLeft(w.deadline, now) === 0 ? OUT_OF_TIME : timeLeft(w.deadline, now)}</span>}
                  action={
                    <Button variant="ghost" size="sm" aria-label={`Answer: ${callSummary(w)}`} onClick={() => setPicked(w.n)}>
                      Answer
                    </Button>
                  }
                />
              ))}
            </ul>
          </section>
        )}
      </div>
    </AdaptiveDialog>
  );
}

/**
 * What the agent wrote, exactly, as text that can never render as anything else: a quotation,
 * labelled as the agent's and as unchecked. At most 400 characters; a sentence when it sent none.
 */
function Written({ w }: { w: Timed }) {
  const args = argumentsShown(w);
  if (args.empty) {
    return (
      <div className="flex flex-col gap-1">
        <p className="type-overline text-text-label">{ARGUMENTS_LABEL}</p>
        <p className="type-body text-text-secondary">{args.text}</p>
      </div>
    );
  }
  return (
    <blockquote>
      <CodeBlock code={args.text} label={ARGUMENTS_LABEL} codeLabel="What the agent wrote, not checked" copy={false} wrap />
    </blockquote>
  );
}

/**
 * The countdown on screen is hidden from a screen reader, which hears each call when it arrives
 * (the needs-you block, or the strip, says it) and here at 60, 30 and 10 seconds left: one polite
 * region, never each tick (contract 5.1c C7).
 */
function Spoken({ waiting }: { waiting: Timed[] }) {
  const [message, setMessage] = useState("");
  const before = useRef(new Map<number, number>());
  useEffect(() => {
    const look = () => {
      const seen = new Map<number, number>();
      for (const w of waiting) {
        const left = secondsLeft(w.deadline, Date.now());
        const was = before.current.get(w.n);
        const point = was === undefined ? null : spokenPoint(was, left);
        if (point !== null) setMessage(spokenAt(point, w));
        seen.set(w.n, left);
      }
      before.current = seen;
    };
    look();
    if (waiting.length === 0) return setMessage("");
    const t = setInterval(look, 1000);
    return () => clearInterval(t);
  }, [waiting]);
  return <p role="status" aria-live="polite" className="sr-only">{message}</p>;
}
