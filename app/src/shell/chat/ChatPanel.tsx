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
// proposal card. Its draft column and sources table come with L1.7.
import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useRouterState } from "@tanstack/react-router";
import { AppFrameSidePanel, ArtifactCard, Badge, Button, ChatMessage, Composer, EmptyState, IconButton, Prose, useAppFrame } from "@unicron/ui";
import { api, proposalsQuery } from "@/lib/engine";
import {
  agentLabel, askPlaceholder, bridgeScope, chatAccount, clock, proposalMeta, proposalsOf, replyOf, scopeFor, type ChatScope,
} from "@/lib/chat";
import { useOpenPeek } from "@/shared/peek/open";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeRun } from "@/generated/BridgeRun";

/** One thing the person asked, and the run that answers it. */
type Turn = { prompt: string; at: string; run: BridgeRun | null; error: string | null };

type ChatState = {
  open: boolean;
  setOpen: (open: boolean) => void;
  toggle: () => void;
};

const ChatContext = createContext<ChatState | null>(null);

/** Opens and closes the chat from anywhere in the shell (the rail, the command menu, ⌘J). */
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
  const value = useMemo(() => ({ open, setOpen, toggle }), [open, toggle]);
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

/**
 * The panel, as the last column of the content. Closed at the expanded width it is a rail with
 * one button, so the chat is a press away on every screen.
 */
export function ChatPanel() {
  const { open, setOpen } = useChat();
  const frame = useAppFrame();
  const location = useRouterState({ select: (s) => s.location });
  const scope = scopeFor(location.pathname, location.search as Record<string, unknown>);
  return (
    <>
      <AppFrameSidePanel open={open} onOpenChange={setOpen} title={`Chat about ${scope.title}`} minContent="detail">
        <ChatBody scope={scope} onClose={() => setOpen(false)} />
      </AppFrameSidePanel>
      {!open && frame.split && !frame.phone && (
        <div data-slot="chat-rail" className="flex shrink-0 flex-col items-center ps-3 pt-2 rule-l">
          <IconButton icon="chat" label={`Chat about ${scope.title}`} shortcut="⌘J" variant="ghost" onClick={() => setOpen(true)} />
        </div>
      )}
    </>
  );
}

function ChatBody({ scope, onClose }: { scope: ChatScope; onClose: () => void }) {
  const queries = useQueryClient();
  const threads = useContext(ThreadsContext)!;
  const turns = threads.turns(scope.key);
  const accounts = useQuery(accountsQuery);
  const account = chatAccount(accounts.data?.accounts ?? []);
  const [text, setText] = useState("");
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

  const send = async (prompt: string) => {
    if (!account || !prompt.trim()) return;
    const at = new Date().toISOString();
    const key = scope.key;
    threads.update(key, (t) => [...t, { prompt, at, run: null, error: null }]);
    setText("");
    setSending(true);
    try {
      const run = await api<BridgeRun>("bridge_start", { id: account.id, prompt, scope: bridgeScope(scope) });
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
  const onRun = useCallback(
    (at: string, run: BridgeRun) => {
      threads.update(scope.key, (t) => t.map((x) => (x.at === at ? { ...x, run } : x)));
      if (run.state !== "running") void queries.invalidateQueries({ queryKey: proposalsQuery.queryKey });
    },
    [threads, scope.key, queries],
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
        {turns.length === 0 ? (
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
          turns.map((t) => <TurnView key={t.at} turn={t} onRun={onRun} />)
        )}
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
function TurnView({ turn, onRun }: { turn: Turn; onRun: (at: string, run: BridgeRun) => void }) {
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

  return (
    <>
      <ChatMessage role="user" meta={`You // ${clock(turn.at)}`}>
        {turn.prompt}
      </ChatMessage>
      {turn.error ? (
        <ChatMessage role="agent" meta="Not started" state="error" error={turn.error} />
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
