// Harnesses › make or edit a harness (Stage L L4.6; Figma "Synapse — Stage L designs", SY-44
// `9:919`). The chat leads, on the left, because the request starts as a sentence: it asks only
// what it needs and stops. The draft sits beside it as one table of reads, steps and gates, each
// with a status word. Gaps, the parts the harness needs that the workspace doesn't have, come last
// with a way to fill each one and the choice to accept it instead. "Save harness" is the one
// primary action; it saves a proposal, reviewed where proposals are (SY-04).
//
// The same page edits a harness: the draft starts as the copy the gate uses, and every change the
// intent gate sees is listed, with a reason asked for each loosening. The form (a sheet) is the
// other way in: it shows the same harness field by field.
//
// The service holds the draft (`harness_author_*`); this page follows it. Nothing is written until
// a proposal is applied.
import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, ChatMessage, Composer, EmptyState, Field, FieldLabel, IconButton, Input, NativeSelect, NativeSelectOption,
  Prose, SectionHeader, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, Textarea, Tile,
} from "@unicron/ui";
import { DetailSheet, SheetSection } from "@/components/DetailSheet";
import { api, proposalsQuery } from "@/lib/engine";
import { chatAccount, clock } from "@/lib/chat";
import {
  agentMeta, blankForm, blankGate, chatScope, folio, gapActions, gapState, gapTitle, listOf, listText, overline, pageTitle, partCounts, partWord, readsOf, readsText,
  saveBlocked, statusWord, subtitle, weightWord, withGate, withoutGate,
  type HarnessAuthoring, type HarnessDraftGap, type HarnessForm,
} from "@/lib/harness-author";
import { accountsQuery } from "@/shared/gather";
import { useOpenPeek } from "@/shared/peek/open";
import { PlaceHead } from "@/shared/PlaceHead";
import { harnessCatalogQuery } from "@/shared/queries";

const key = (draft: string) => ["harness_author_get", draft] as const;

/** A service answer in plain words. */
const words = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function AuthorView({ draft }: { draft: string }) {
  const queries = useQueryClient();
  const read = useQuery({
    queryKey: key(draft),
    queryFn: () => api<HarnessAuthoring>("harness_author_get", { draft }),
    refetchInterval: (q) => (q.state.data?.state === "drafting" ? 800 : false),
  });
  const a = read.data;
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [formOpen, setFormOpen] = useState(false);
  const openPeek = useOpenPeek();
  const navigate = useNavigate({ from: "/harnesses" });

  /** One call to the service; its answer is the draft as it now stands. */
  const act = async (method: string, params: Record<string, unknown>, what: string) => {
    setBusy(what);
    setError(null);
    try {
      const next = await api<HarnessAuthoring>(method, { draft, ...params });
      queries.setQueryData(key(draft), next);
      return next;
    } catch (e) {
      setError(words(e));
      return null;
    } finally {
      setBusy(null);
    }
  };

  // A saved draft, or a filled gap, shows in the proposals list too.
  const proposed = `${a?.proposal ?? ""}:${Object.keys(a?.fills ?? {}).length}`;
  useEffect(() => {
    void queries.invalidateQueries({ queryKey: proposalsQuery.queryKey });
  }, [proposed, queries]);

  if (!a) {
    return (
      <AppFrameColumn>
        <div className="flex flex-col pb-16">
          <PlaceHead overline="Harnesses // New" title="New harness" waiting={false} plain />
          <AppFrameInset>
            {read.isError ? (
              <EmptyState
                tone="critical"
                title="Couldn't read this draft."
                body={words(read.error)}
                actionLabel="Back to the harnesses"
                onAction={() => void navigate({ search: {} })}
              />
            ) : (
              <EmptyState title="Reading the draft…" />
            )}
          </AppFrameInset>
        </div>
      </AppFrameColumn>
    );
  }

  const blocked = saveBlocked(a);
  const d = a.draft;
  const actions = (
    <>
      {a.state !== "saved" && (
        <Button variant="secondary" onClick={() => setFormOpen(true)} disabled={a.state === "drafting"}>
          {d ? "Edit the form" : "Fill in the form"}
        </Button>
      )}
      {a.proposal ? (
        <Button onClick={() => openPeek("proposal", a.proposal!)}>Review proposal</Button>
      ) : (
        <Button
          loading={busy === "save"}
          disabled={!!blocked}
          disabledReason={blocked ?? undefined}
          onClick={async () => {
            const next = await act("harness_author_save", {}, "save");
            if (next?.proposal) void queries.invalidateQueries({ queryKey: harnessCatalogQuery.queryKey });
          }}
        >
          Save harness
        </Button>
      )}
    </>
  );

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-6 pb-16">
        <PlaceHead
          overline={overline(a)}
          title={pageTitle(a)}
          actions={actions}
          below={<p className="type-body text-text-secondary">{subtitle(a)}</p>}
          waiting={false}
          plain
        />
        <AppFrameInset>
          <div className="flex flex-col gap-6">
            {(error || a.problems.length > 0) && (
              <Banner tone="warning" title="Not changed">
                <ul className="flex flex-col gap-1">
                  {error && <li className="whitespace-pre-wrap">{error}</li>}
                  {a.problems.map((p, i) => (
                    <li key={i} className="whitespace-pre-wrap">{p}</li>
                  ))}
                </ul>
              </Banner>
            )}
            {a.proposal && (
              <Banner tone="success" title="Saved as a proposal">
                Nothing changes until you apply it.
              </Banner>
            )}
            {/* SY-44: the conversation is 400 wide on the left; the draft takes the rest. Stacked when narrow. */}
            <div className="flex flex-col gap-8 lg:flex-row lg:items-start">
              <Conversation a={a} busy={busy} onSay={(say, account) => void act("harness_author_say", { id: account, say }, "say")} onClose={() => void navigate({ search: {} })} />
              <div className="flex min-w-0 flex-1 flex-col gap-3">
                {d ? (
                  <>
                    <Parts a={a} />
                    {a.mode === "edit" && <Changes a={a} busy={busy} onReasons={(reasons) => void act("harness_author_form", { reasons }, "reasons")} />}
                    <Gaps
                      gaps={d.gaps}
                      busy={busy}
                      saved={a.state === "saved"}
                      onGap={(g, action) => void act("harness_author_gap", { gap: g.key, action }, `gap:${g.key}`)}
                      onReview={(id) => openPeek("proposal", id)}
                    />
                  </>
                ) : (
                  <EmptyState
                    title="Nothing drafted yet."
                    body="Say what the harness is for in the chat, or fill in the form."
                    actionLabel="Fill in the form"
                    onAction={() => setFormOpen(true)}
                  />
                )}
              </div>
            </div>
          </div>
        </AppFrameInset>
      </div>
      <FormSheet
        open={formOpen}
        a={a}
        busy={busy === "form"}
        onClose={() => setFormOpen(false)}
        onApply={async (form) => {
          const next = await act("harness_author_form", { form }, "form");
          if (next && next.problems.length === 0) setFormOpen(false);
        }}
      />
    </AppFrameColumn>
  );
}

/** The chat on the left: SY-44's scope header, the turns, and the composer. */
function Conversation({ a, busy, onSay, onClose }: {
  a: HarnessAuthoring;
  busy: string | null;
  onSay: (say: string, account: string) => void;
  onClose: () => void;
}) {
  const accounts = useQuery(accountsQuery);
  const account = chatAccount(accounts.data?.accounts ?? []);
  const [text, setText] = useState("");
  const end = useRef<HTMLDivElement>(null);
  const drafting = a.state === "drafting";
  useEffect(() => {
    end.current?.scrollIntoView?.({ block: "nearest" });
  }, [a.turns.length, drafting]);
  return (
    <div className="w-full lg:w-100 lg:shrink-0">
      <Tile edge="none" size="compact">
        <div className="flex flex-col gap-4">
          <header className="flex items-center gap-3 pb-3 rule-b">
            <div className="flex min-w-0 flex-1 flex-col gap-0.5">
              <p className="type-overline text-text-label">Chat about</p>
              <h2 className="type-ui-emphasis truncate">{chatScope(a)}</h2>
            </div>
            <Badge>{a.state === "saved" ? "Saved" : "Not saved"}</Badge>
            <IconButton icon="close" label="Close the draft" variant="ghost" size="icon-sm" onClick={onClose} />
          </header>
          <div className="flex flex-col gap-4" aria-live="polite">
            {a.turns.length === 0 && !drafting && (
              <p className="type-body text-text-secondary">
                {a.mode === "edit" ? "Say what to change. Anything it changes waits for you here." : "Say what the harness is for, such as \"I want reviews of my specs to be strict\"."}
              </p>
            )}
            {a.turns.map((t, i) =>
              t.who === "you" ? (
                <ChatMessage key={i} role="user" meta={`You // ${clock(t.at)}`}>
                  {t.text}
                </ChatMessage>
              ) : (
                <ChatMessage key={i} role="agent" meta={agentMeta(t.agent)}>
                  <Prose variant="response">
                    <p>{t.text}</p>
                  </Prose>
                </ChatMessage>
              ),
            )}
            {drafting && <ChatMessage role="agent" meta="Synapse" state="streaming" phase="waiting" />}
            <div ref={end} />
          </div>
          {a.state !== "saved" && (
            <Composer
              value={text}
              onValueChange={setText}
              onSend={(v) => {
                if (!account || !v.trim()) return;
                onSay(v.trim(), account.id);
                setText("");
              }}
              placeholder={a.draft ? "Ask to change the draft…" : "What should it hold work to?"}
              label="Ask the agent about this harness"
              sending={busy === "say"}
              streaming={drafting}
              sendDisabled={!account || drafting}
              disabledReason={
                accounts.isSuccess && !account ? (
                  <span>
                    No agent app is connected. <Link to="/agents">Connect one</Link>
                  </span>
                ) : undefined
              }
            />
          )}
        </div>
      </Tile>
    </div>
  );
}

/** The draft's table: reads, steps and gates, each with its status (SY-44's 72 / 180 / rest / 92). */
function Parts({ a }: { a: HarnessAuthoring }) {
  const d = a.draft!;
  return (
    <section aria-labelledby="author-parts" className="flex flex-col">
      <SectionHeader id="author-parts" title="The draft // reads, steps and gates" count={folio(d.parts.length)} inset />
      <p className="sr-only">{partCounts(d.parts)}</p>
      <Table label="The draft: reads, steps and gates">
        <colgroup>
          <col className="w-18" />
          <col className="w-45" />
          <col />
          <col className="w-23" />
        </colgroup>
        <TableHeader>
          <TableRow>
            <TableHead>Part</TableHead>
            <TableHead>Name</TableHead>
            <TableHead>What it does</TableHead>
            <TableHead>Status</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {d.parts.map((p, i) => (
            <TableRow key={`${p.part}:${p.name}:${i}`}>
              <TableCell>{partWord(p)}</TableCell>
              <TableCell>
                <span className="block break-words">{p.name}</span>
              </TableCell>
              <TableCell>{p.does}</TableCell>
              <TableCell>{statusWord(p)}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </section>
  );
}

/** An edit's changes, as the intent gate sees them, with a reason field for each loosening. */
function Changes({ a, busy, onReasons }: { a: HarnessAuthoring; busy: string | null; onReasons: (r: Record<string, string>) => void }) {
  const changes = a.draft!.changes;
  const given = useMemo(() => Object.fromEntries(changes.filter((c) => c.reason).map((c) => [c.key, c.reason!])), [changes]);
  const [reasons, setReasons] = useState<Record<string, string>>(given);
  useEffect(() => setReasons(given), [given]);
  if (changes.length === 0) {
    return <p className="type-caption text-text-secondary">No changes yet. Change it in the chat or the form.</p>;
  }
  const dirty = changes.some((c) => (reasons[c.key] ?? "") !== (c.reason ?? ""));
  return (
    <section aria-labelledby="author-changes" className="flex flex-col gap-3 pt-3">
      <SectionHeader id="author-changes" title="Changes // what the gate sees" count={folio(changes.length)} inset />
      <ul className="flex flex-col gap-3">
        {changes.map((c) => (
          <li key={c.key} className="flex flex-col gap-2 pb-3 rule-b">
            <div className="flex flex-wrap items-center gap-2">
              <Badge tone={c.weight === "loosens" ? "warning" : "neutral"}>{weightWord(c)}</Badge>
              <span className="type-ui">{c.what}</span>
            </div>
            {c.needs_reason && (
              <Field>
                <FieldLabel htmlFor={`why-${c.key}`}>Why</FieldLabel>
                <Input
                  id={`why-${c.key}`}
                  value={reasons[c.key] ?? ""}
                  placeholder="One sentence a reviewer can check"
                  disabled={a.state === "saved"}
                  onChange={(e) => setReasons({ ...reasons, [c.key]: e.target.value })}
                />
              </Field>
            )}
          </li>
        ))}
      </ul>
      {changes.some((c) => c.needs_reason) && a.state !== "saved" && (
        <div>
          <Button variant="secondary" disabled={!dirty} loading={busy === "reasons"} onClick={() => onReasons(reasons)}>
            Keep these reasons
          </Button>
        </div>
      )}
    </section>
  );
}

/** The gaps: each with its fill, and the choice to accept it instead. */
function Gaps({ gaps, busy, saved, onGap, onReview }: {
  gaps: HarnessDraftGap[];
  busy: string | null;
  saved: boolean;
  onGap: (g: HarnessDraftGap, action: string) => void;
  onReview: (proposal: string) => void;
}) {
  if (gaps.length === 0) return null;
  return (
    <section aria-labelledby="author-gaps" className="flex flex-col gap-3 pt-3">
      <SectionHeader id="author-gaps" title="Gaps // parts it needs that you don't have yet" count={folio(gaps.length)} inset />
      <ul className="flex flex-col gap-3">
        {gaps.map((g) => {
          const state = gapState(g);
          return (
            <li key={g.key}>
              <Tile edge="none" size="compact">
                <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:gap-6">
                  <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <span className="flex flex-wrap items-center gap-2">
                      <span className="type-ui-emphasis">{gapTitle(g)}</span>
                      {state && <Badge>{state}</Badge>}
                    </span>
                    <span className="type-caption text-text-secondary">{g.fill}</span>
                  </div>
                  {!saved && (
                    <div className="flex shrink-0 flex-wrap gap-2">
                      {g.proposal && (
                        <Button variant="secondary" onClick={() => onReview(g.proposal!)}>
                          Review proposal
                        </Button>
                      )}
                      {gapActions(g).map((x) => (
                        <Button key={x.action} variant="secondary" loading={busy === `gap:${g.key}`} disabled={!!busy && busy !== `gap:${g.key}`} onClick={() => onGap(g, x.action)}>
                          {x.label}
                        </Button>
                      ))}
                    </div>
                  )}
                </div>
              </Tile>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** The form: the same harness, field by field. Applying it replaces the draft; nothing is saved. */
function FormSheet({ open, a, busy, onClose, onApply }: {
  open: boolean;
  a: HarnessAuthoring;
  busy: boolean;
  onClose: () => void;
  onApply: (f: HarnessForm) => void;
}) {
  const start = a.draft?.form ?? blankForm();
  const [f, setF] = useState<HarnessForm>(start);
  // Each time it opens it starts from the draft as it stands.
  useEffect(() => {
    if (open) setF(a.draft?.form ?? blankForm());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);
  const editing = a.mode === "edit";
  const text = (id: keyof HarnessForm, label: string, hint?: string, disabled?: boolean) => (
    <Field>
      <FieldLabel htmlFor={`form-${id}`}>{label}</FieldLabel>
      <Input id={`form-${id}`} value={String(f[id] ?? "")} placeholder={hint} disabled={disabled} onChange={(e) => setF({ ...f, [id]: e.target.value })} />
    </Field>
  );
  return (
    <DetailSheet open={open} onClose={onClose} kind="Harness" title={editing ? `The form // ${a.draft?.id ?? ""}` : "The form"} description="Fill in what the harness holds work to." link={false}>
      <form
        className="flex flex-col gap-2 pb-6"
        onSubmit={(e) => {
          e.preventDefault();
          onApply(f);
        }}
      >
        <SheetSection title="What it's for" defaultOpen>
          <div className="flex flex-col gap-4">
            {text("title", "Title", "Spec review")}
            {text("domain", "Domain", "product", editing)}
            {text("area", "Area", "product", editing)}
            {text("output", "Output", "spec", editing)}
            <Field>
              <FieldLabel htmlFor="form-triggers">Requests that pick it</FieldLabel>
              <Input id="form-triggers" value={listText(f.triggers)} placeholder="review my spec, spec review" onChange={(e) => setF({ ...f, triggers: listOf(e.target.value) })} />
            </Field>
            <Field>
              <FieldLabel htmlFor="form-retries">Tries before you're asked</FieldLabel>
              <Input id="form-retries" type="number" min={0} max={10} value={f.retry_cap} onChange={(e) => setF({ ...f, retry_cap: Math.max(0, Math.min(10, Number(e.target.value) || 0)) })} />
            </Field>
          </div>
        </SheetSection>
        <SheetSection title="Gates" count={f.gates.length} defaultOpen>
          <ol className="flex flex-col gap-6">
            {f.gates.map((g, i) => (
              <li key={i} className="flex flex-col gap-3 pb-4 rule-b">
                <div className="flex items-center gap-2">
                  <span className="type-overline text-text-label flex-1">{g.id || `New gate ${i + 1}`}</span>
                  <IconButton icon="close" label={`Remove gate ${i + 1}`} variant="ghost" size="icon-sm" disabled={f.gates.length <= 1} onClick={() => setF(withoutGate(f, i))} />
                </div>
                <Field>
                  <FieldLabel htmlFor={`gate-${i}-statement`}>What must be true</FieldLabel>
                  <Textarea id={`gate-${i}-statement`} value={g.statement} rows={2} onChange={(e) => setF(withGate(f, i, { statement: e.target.value }))} />
                </Field>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <Field>
                    <FieldLabel htmlFor={`gate-${i}-level`}>If it fails</FieldLabel>
                    <NativeSelect id={`gate-${i}-level`} value={g.level} onChange={(e) => setF(withGate(f, i, { level: e.target.value }))}>
                      <NativeSelectOption value="must">Block</NativeSelectOption>
                      <NativeSelectOption value="must-not">Block (must not)</NativeSelectOption>
                      <NativeSelectOption value="should">Warn</NativeSelectOption>
                    </NativeSelect>
                  </Field>
                  <Field>
                    <FieldLabel htmlFor={`gate-${i}-decided`}>Decided by</FieldLabel>
                    <NativeSelect
                      id={`gate-${i}-decided`}
                      value={g.decided}
                      onChange={(e) => setF(withGate(f, i, { decided: e.target.value, by: e.target.value === "person" ? "owner" : "" }))}
                    >
                      <NativeSelectOption value="check">A check</NativeSelectOption>
                      <NativeSelectOption value="judge">A judge</NativeSelectOption>
                      <NativeSelectOption value="person">A person</NativeSelectOption>
                      <NativeSelectOption value="none">Nothing yet</NativeSelectOption>
                    </NativeSelect>
                  </Field>
                </div>
                {g.decided !== "none" && (
                  <Field>
                    <FieldLabel htmlFor={`gate-${i}-by`}>{g.decided === "check" ? "The check's id" : g.decided === "judge" ? "The judge's question" : "Who"}</FieldLabel>
                    <Input id={`gate-${i}-by`} value={g.by} placeholder={g.decided === "check" ? "research.citations-resolve" : g.decided === "person" ? "owner" : ""} onChange={(e) => setF(withGate(f, i, { by: e.target.value }))} />
                  </Field>
                )}
                <Field>
                  <FieldLabel htmlFor={`gate-${i}-reads`}>Reads first</FieldLabel>
                  <Input id={`gate-${i}-reads`} value={readsText(g)} placeholder="skills: write spec; knowledge: product specs" onChange={(e) => setF(withGate(f, i, { reads: readsOf(e.target.value) }))} />
                </Field>
              </li>
            ))}
          </ol>
          <div className="pt-3">
            <Button variant="secondary" disabled={f.gates.length >= 20} onClick={() => setF({ ...f, gates: [...f.gates, blankGate()] })}>
              Add a gate
            </Button>
          </div>
        </SheetSection>
        <div className="flex gap-2 px-4 pt-2">
          <Button type="submit" loading={busy}>
            Use this form
          </Button>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
        </div>
      </form>
    </DetailSheet>
  );
}
