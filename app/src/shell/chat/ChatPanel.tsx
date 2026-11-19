// The chat panel on every screen (Stage L item L1.3, plan 18 §3.1; SY-02, SY-03). It docks on the
// right as the last column of the content, scoped to what the screen has open, and collapses to a
// rail. Where there's no room for a column (medium width, a phone) it opens as a sheet.
//
// - **Scoped.** The header names the item ("figma-use (skill)") or the whole workspace. Each scope
//   keeps its own thread while the app is open, so going back to an item finds its chat.
// - **Runs through the agent bridge** (L1.2): `bridge_start` with the scope; `bridge_run` is asked
//   every 0.8 s while the run goes on. The bridge packs the item and its directions (the packer,
//   in sy-service) before the person's words.
// - **Writes come back as proposals.** A reply that proposed shows a card for each proposal it
//   left, and Review proposal opens it where proposals are reviewed (the review itself is L1.5's).
//   The chat never writes.
//
// SY-03's chat (drafting from local knowledge) is this same thread: several replies, then the
// proposal card. "Gather what I already know about …" opens the draft page (L1.7,
// places/draft), which drafts from local sources and shows each one it drew from.
//
// - **Combine through chat** (L2.8, SY-24): `combine(overlap)` opens the chat scoped to an
//   overlap's cluster until the address changes. Its message runs `overlap_combine_start`; when the
//   run ends, `overlap_combine_finish` turns the draft into one proposal, and the card shows each
//   line with the source it came from and what each source lost. Review draft opens the proposal.
import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Diff } from "@/components/Diff";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useRouterState } from "@tanstack/react-router";
import { AppFrameSidePanel, ArtifactCard, Badge, Button, ChatMessage, Composer, EmptyState, IconButton, Prose, useAppFrame } from "@unicron/ui";
import { api, proposalsQuery } from "@/lib/engine";
import {
  agentLabel, askPlaceholder, bridgeScope, chatAccount, clock, proposalMeta, proposalsOf, replyOf, scopeFor, type ChatScope,
} from "@/lib/chat";
import {
  COMBINE_ASK, combineMeta, combineScope, draftDiff, replyWords, takenSummary, type CombineResult, type CombineTarget, type OverlapRecord,
} from "@/lib/combine";
import { gatherTopic } from "@/lib/gather";
import { useStartGathering } from "@/shared/gather";
import { useOpenPeek } from "@/shared/peek/open";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeRun } from "@/generated/BridgeRun";

/** A combine's draft, once its run ended: the proposal it became, or why it didn't. */
type Combine = { result: CombineResult | null; error: string | null; finishing: boolean };

/** One thing the person asked, and the run that answers it. */
type Turn = { prompt: string; at: string; run: BridgeRun | null; error: string | null; combine?: Combine };

type ChatState = {
  open: boolean;
  setOpen: (open: boolean) => void;
  toggle: () => void;
  /** A scope that holds over the address's until the address changes: an overlap being combined. */
  focus: ChatScope | null;
  /** Opens the chat scoped to an overlap's cluster, to draft the combined item (L2.8). */
  combine: (overlap: OverlapRecord) => void;
  /**
   * Opens the chat scoped to something the address doesn't name (a harness diagram's node, L4.7),
   * until the address changes. A scope's `prompt` waits in the composer for the person to send.
   */
  ask: (scope: ChatScope) => void;
  clearFocus: () => void;
};

const ChatContext = createContext<ChatState | null>(null);

/** Opens and closes the chat from anywhere in the shell (the status line's button, the command menu, ⌘J). */
export function useChat(): ChatState {
  const c = useContext(ChatContext);
  if (!c) throw new Error("useChat is only for parts inside the Shell");
  return c;
}

const accountsQuery = {
  queryKey: ["bridge_agents"],
  queryFn: () => api<{ accounts: BridgeAccount[] }>("bridge_agents"),
  staleTime: 30_000,
};

const errorWords = (e: unknown) => (e instanceof Error ? e.message : String(e));

/**
 * The open state (the shell keeps it, for ⌘J and the command menu) and every scope's thread, kept
 * above the panel so both survive it closing.
 */
export function ChatProvider({ open, setOpen, children }: { open: boolean; setOpen: (open: boolean) => void; children: ReactNode }) {
  const toggle = useCallback(() => setOpen(!open), [open, setOpen]);
  const [focus, setFocus] = useState<ChatScope | null>(null);
  const combine = useCallback(
    (overlap: OverlapRecord) => {
      setFocus(combineScope(overlap));
      setOpen(true);
    },
    [setOpen],
  );
  const ask = useCallback(
    (scope: ChatScope) => {
      setFocus(scope);
      setOpen(true);
    },
    [setOpen],
  );
  const clearFocus = useCallback(() => setFocus(null), []);
  const value = useMemo(() => ({ open, setOpen, toggle, focus, combine, ask, clearFocus }), [open, setOpen, toggle, focus, combine, ask, clearFocus]);
  return (
    <ChatContext.Provider value={value}>
      <ThreadsProvider>{children}</ThreadsProvider>
    </ChatContext.Provider>
  );
}

type Threads = { turns: (key: string) => Turn[]; update: (key: string, f: (t: Turn[]) => Turn[]) => void };
const ThreadsContext = createContext<Threads | null>(null);

function ThreadsProvider({ children }: { children: ReactNode }) {
  const [all, setAll] = useState<Record<string, Turn[]>>({});
  const value = useMemo<Threads>(
    () => ({
      turns: (key) => all[key] ?? [],
      update: (key, f) => setAll((prev) => ({ ...prev, [key]: f(prev[key] ?? []) })),
    }),
    [all],
  );
  return <ThreadsContext.Provider value={value}>{children}</ThreadsContext.Provider>;
}

/** What the chat is about now: the scope it holds (an overlap), or what the address shows. */
function useChatScope(): ChatScope {
  const { focus } = useChat();
  const location = useRouterState({ select: (s) => s.location });
  return focus ?? scopeFor(location.pathname, location.search as Record<string, unknown>);
}

/**
 * The panel, as the last column of the content while it is open. Closed, it takes no room: the
 * way in is the chat button at the end of the status line (ChatButton), ⌘J, or the command menu.
 * (Until Stage L's layout review it stood closed as a rail of its own, a column with a full-height
 * rule; the design has no such gutter.)
 */
export function ChatPanel() {
  const { open, setOpen, clearFocus } = useChat();
  const location = useRouterState({ select: (s) => s.location });
  const scope = useChatScope();
  // An overlap's scope holds until the person goes somewhere else.
  const href = location.href;
  const seen = useRef(href);
  useEffect(() => {
    if (seen.current !== href) {
      seen.current = href;
      clearFocus();
    }
  }, [href, clearFocus]);
  return (
    <AppFrameSidePanel open={open} onOpenChange={setOpen} title={`Chat about ${scope.title}`} minContent="detail">
      <ChatBody scope={scope} onClose={() => setOpen(false)} />
    </AppFrameSidePanel>
  );
}

/**
 * The chat's button on a desktop, at the end of the status line (the design's top bar draws it
 * there): it opens and closes the panel, scoped to what's on screen, and says which it does.
 */
export function ChatButton() {
  const { open, toggle } = useChat();
  const frame = useAppFrame();
  const scope = useChatScope();
  if (frame.phone) return null;
  return (
    <IconButton
      data-slot="chat-button"
      icon="chat"
      label={open ? "Close the chat" : `Chat about ${scope.title}`}
      shortcut="⌘J"
      variant="ghost"
      size="icon-sm"
      aria-expanded={open}
      onClick={toggle}
    />
  );
}

function ChatBody({ scope, onClose }: { scope: ChatScope; onClose: () => void }) {
  const queries = useQueryClient();
  const threads = useContext(ThreadsContext)!;
  const turns = threads.turns(scope.key);
  const accounts = useQuery(accountsQuery);
  const account = chatAccount(accounts.data?.accounts ?? []);
  const [text, setText] = useState("");
  // A scope that brings words (a gate's Fix) puts them in the composer; the person sends them.
  useEffect(() => {
    if (scope.prompt) setText(scope.prompt);
  }, [scope.prompt]);
  const [sending, setSending] = useState(false);
  const last = turns[turns.length - 1];
  const running = last?.run?.state === "running";
  const end = useRef<HTMLDivElement>(null);
  // As a sheet (no room for a column), the sheet's own title and close stand for the header's.
  const box = useRef<HTMLDivElement>(null);
  const [inSheet, setInSheet] = useState(false);
  useLayoutEffect(() => {
    setInSheet(!!box.current?.closest("[data-slot=sheet-content]"));
  }, []);

  // A new message, or a reply's next words, brings the end of the thread into view.
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [turns]);

  const gather = useStartGathering();
  const send = async (prompt: string) => {
    if (!account || !prompt.trim()) return;
    // "Gather what I already know about X" drafts a note from local sources on its own page.
    const topic = scope.overlap ? null : gatherTopic(prompt);
    if (topic) {
      setText("");
      return gather.start(topic, "note");
    }
    const at = new Date().toISOString();
    const key = scope.key;
    const overlap = scope.overlap;
    const combine: Combine | undefined = overlap ? { result: null, error: null, finishing: false } : undefined;
    threads.update(key, (t) => [...t, { prompt, at, run: null, error: null, combine }]);
    setText("");
    setSending(true);
    try {
      const run = overlap
        ? (await api<{ run: BridgeRun; target: CombineTarget }>("overlap_combine_start", { id: account.id, overlap, prompt: prompt === COMBINE_ASK ? "" : prompt })).run
        : await api<BridgeRun>("bridge_start", { id: account.id, prompt, scope: bridgeScope(scope) });
      threads.update(key, (t) => t.map((x) => (x.at === at ? { ...x, run } : x)));
    } catch (e) {
      threads.update(key, (t) => t.map((x) => (x.at === at ? { ...x, error: errorWords(e) } : x)));
    } finally {
      setSending(false);
    }
  };

  const stop = () => {
    if (last?.run) void api<boolean>("bridge_stop", { id: last.run.id }).catch(() => undefined);
  };

  // A run's progress, asked for while it goes on; when it ends, the proposals are read again.
  const key = scope.key;
  const onRun = useCallback(
    (at: string, run: BridgeRun) => {
      threads.update(key, (t) => t.map((x) => (x.at === at ? { ...x, run } : x)));
      if (run.state !== "running") void queries.invalidateQueries({ queryKey: proposalsQuery.queryKey });
    },
    [threads, key, queries],
  );

  // A combine's run ended with an answer: the service checks the draft and saves one proposal.
  const finishCombine = useCallback(
    async (at: string, run: BridgeRun) => {
      const set = (c: Combine) => threads.update(key, (t) => t.map((x) => (x.at === at ? { ...x, combine: c } : x)));
      set({ result: null, error: null, finishing: true });
      try {
        const result = await api<CombineResult>("overlap_combine_finish", { run: run.id });
        set({ result, error: null, finishing: false });
        void queries.invalidateQueries({ queryKey: proposalsQuery.queryKey });
      } catch (e) {
        set({ result: null, error: errorWords(e), finishing: false });
      }
    },
    [threads, key, queries],
  );

  const read = turns.some((t) => t.run);
  const noAgent = accounts.isSuccess && !account;

  return (
    <div ref={box} data-slot="chat-panel" className="flex h-full min-h-0 flex-col">
      {/* The scope header (DESIGN-L G13): what the chat is about, and the way to close it. */}
      {inSheet ? (
        scope.item && read && (
          <div className="shrink-0 pb-4">
            <Badge>Directions read</Badge>
          </div>
        )
      ) : (
        <header className="flex shrink-0 items-start justify-between gap-2 pb-4 rule-b">
          <div className="min-w-0">
            <p className="type-overline text-text-label">Chat about</p>
            <h2 className="type-ui-emphasis truncate">{scope.title}</h2>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            {scope.item && read && <Badge>Directions read</Badge>}
            <IconButton icon="close" label="Close the chat" variant="ghost" size="icon-sm" onClick={onClose} />
          </div>
        </header>
      )}
      <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto py-4" aria-live="polite">
        {turns.length === 0 && scope.overlap ? (
          <EmptyState
            size="sm"
            title={`Combine ${scope.title}`}
            body="The agent drafts one item from these copies and quotes what it takes from each. The draft comes back as a proposal: nothing is written until you accept it."
            actionLabel={account ? "Draft the combined item" : undefined}
            onAction={account ? () => void send(COMBINE_ASK) : undefined}
          />
        ) : turns.length === 0 ? (
          <EmptyState
            size="sm"
            title={scope.item ? `Ask about ${scope.title}` : "Ask about this workspace"}
            body={
              scope.item
                ? "The agent starts with this item and its directions. Anything it would change comes back as a proposal for you to review."
                : "The agent starts with the workspace's rules. Anything it would change comes back as a proposal for you to review."
            }
          />
        ) : (
          turns.map((t) => <TurnView key={t.at} turn={t} onRun={onRun} onCombine={finishCombine} />)
        )}
        {gather.error && <ChatMessage role="agent" meta="Gathering not started" state="error" error={gather.error} />}
        <div ref={end} />
      </div>
      <div className="shrink-0">
        <Composer
          value={text}
          onValueChange={setText}
          onSend={(v) => void send(v)}
          placeholder={askPlaceholder(scope)}
          label={`Ask about ${scope.title}`}
          sending={sending}
          streaming={running}
          onStop={stop}
          sendDisabled={!account}
          disabledReason={
            noAgent ? (
              <span>
                No agent app is connected. <Link to="/agents">Connect one</Link>
              </span>
            ) : undefined
          }
        />
      </div>
    </div>
  );
}

/** One question and its reply; the reply's run is followed while it goes on. */
function TurnView({
  turn, onRun, onCombine,
}: {
  turn: Turn;
  onRun: (at: string, run: BridgeRun) => void;
  onCombine: (at: string, run: BridgeRun) => Promise<void>;
}) {
  const id = turn.run?.id;
  const live = turn.run?.state === "running";
  const followed = useQuery({
    queryKey: ["bridge_run", id],
    queryFn: () => api<BridgeRun>("bridge_run", { id }),
    enabled: !!id && live,
    refetchInterval: 800,
  });
  useEffect(() => {
    if (followed.data && followed.data !== turn.run) onRun(turn.at, followed.data);
    // Only a new answer from the service matters here.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [followed.data]);
  // A combine's run that answered is turned into its proposal, once.
  const c = turn.combine;
  useEffect(() => {
    if (c && turn.run?.state === "done" && !c.result && !c.error && !c.finishing) void onCombine(turn.at, turn.run);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [turn.run?.state, c]);

  return (
    <>
      <ChatMessage role="user" meta={`You // ${clock(turn.at)}`}>
        {turn.prompt}
      </ChatMessage>
      {turn.error ? (
        <ChatMessage role="agent" meta="Not started" state="error" error={turn.error} />
      ) : turn.run && c ? (
        <CombineReply run={turn.run} combine={c} />
      ) : turn.run ? (
        <Reply run={turn.run} />
      ) : (
        <ChatMessage role="agent" meta="Starting" state="streaming" phase="waiting" />
      )}
    </>
  );
}

function Reply({ run }: { run: BridgeRun }) {
  const reply = replyOf(run);
  const proposals = useQuery({ ...proposalsQuery, enabled: reply.proposed });
  const left = proposalsOf(run, proposals.data ?? []);
  const openPeek = useOpenPeek();
  const paragraphs = reply.text.split(/\n{2,}/).filter((p) => p.trim());
  return (
    <>
      <ChatMessage
        role="agent"
        meta={`${agentLabel(run.kind)} // ${clock(run.started)}`}
        state={reply.state}
        phase={reply.phase ?? undefined}
        error={reply.error ?? undefined}
        endMarks={reply.ended ? [reply.ended] : undefined}
      >
        {paragraphs.length > 0 && (
          <Prose variant="response">
            {paragraphs.map((p, i) => (
              <p key={i}>{p}</p>
            ))}
          </Prose>
        )}
      </ChatMessage>
      {left.map((p) => (
        <div key={p.id} className="flex flex-col gap-3">
          <ArtifactCard icon="document" title={p.title} meta={proposalMeta(p)} onClick={() => openPeek("proposal", p.id)} />
          <div>
            <Button onClick={() => openPeek("proposal", p.id)}>
              Review proposal
            </Button>
          </div>
        </div>
      ))}
    </>
  );
}

/** A combine's reply (SY-24): the agent's own words, then the draft as one proposal, each line with its source. */
function CombineReply({ run, combine }: { run: BridgeRun; combine: Combine }) {
  const reply = replyOf(run);
  const openPeek = useOpenPeek();
  const words = replyWords(reply.text);
  const paragraphs = words.split(/\n{2,}/).filter((p) => p.trim());
  const r = combine.result;
  return (
    <>
      <ChatMessage
        role="agent"
        meta={`${agentLabel(run.kind)} // ${clock(run.started)}`}
        state={combine.finishing ? "streaming" : reply.state}
        phase={combine.finishing ? "writing" : (reply.phase ?? undefined)}
        error={reply.error ?? undefined}
        endMarks={reply.ended ? [reply.ended] : undefined}
      >
        {paragraphs.length > 0 && (
          <Prose variant="response">
            {paragraphs.map((p, i) => (
              <p key={i}>{p}</p>
            ))}
          </Prose>
        )}
      </ChatMessage>
      {combine.error && <ChatMessage role="agent" meta="Draft not proposed" state="error" error={combine.error} />}
      {r && (
        <div className="flex flex-col gap-3">
          <ArtifactCard icon="document" title={r.proposal.title} meta={combineMeta(r)} onClick={() => openPeek("proposal", r.proposal.id)} />
          <Diff lines={draftDiff(r)} />
          <ul className="flex flex-col gap-1 type-meta text-text-label">
            {takenSummary(r).map((line) => (
              <li key={line}>{line}</li>
            ))}
            {r.draft.notes.map((n) => (
              <li key={n}>{n}</li>
            ))}
          </ul>
          <div>
            <Button onClick={() => openPeek("proposal", r.proposal.id)}>Review draft</Button>
          </div>
        </div>
      )}
    </>
  );
}
