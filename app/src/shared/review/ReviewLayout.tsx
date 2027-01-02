// The one review pattern (the briefs' Y-09; the drawn Desktop / 02 `43:1066` and Mobile / 02
// `42:232`, generalised): every change an agent or the app proposes is read and decided the same
// way. Shared by Checks › Fixes and Harnesses › Review, and frozen for the other uses (a fact
// changed everywhere, a project's proposal, a merge, connecting an agent app, an installer's
// preview, an external's change), which set their own verbs and calls through the props.
//
//   1  the head: an overline of facts (`{id} // {n} FILES // DRAFTED {ago}`), the title as a sentence
//   2  FieldRows: the facts a person weighs; a row with nothing to say is left out
//   3  the change: a DiffBlock per file (FileDiffs)
//   4  the action row: the primary (Approve), then the secondary (Reject, which asks first; or Undo)
//
// Nothing is written before the primary is pressed: the calls are the caller's, and run only from
// these buttons. A refused primary whose file changed since the draft shows a critical Banner at the
// top ("Nothing was written."); any other refusal is one critical line beside the buttons, in the
// service's words. A working button keeps its label.
//
// On a phone the action row is the bottom row (cross-app decisions 10): the secondary as a neutral
// extended float button at the start, the primary as the extended primary at the end, each with
// its word. Reject asks in a sheet there (ConfirmDialog's phone form).
import { useState, type ReactNode } from "react";
import { Banner, Button, FieldRow, FieldRowValue, FloatButton, Icon, SectionHeader, useAppFrame, type IconName } from "@unicron/ui";
import { DetailColumn, type LinkTo } from "@/shared/list-detail";
import { Peek } from "@/shared/peek";
import { usePhoneActions } from "@/shared/phone-actions";
import { FileDiffs, type ChangeRead } from "./FileDiffs";
import { changedSinceDraft, serviceWords, type overlineParts } from "./model";
import { RejectConfirm, type RejectWords } from "./RejectConfirm";

/** A verb on a button: its words, its word on a phone's float button, its glyph. */
export type ReviewVerb = { label: string; short?: string; icon?: IconName };

export type ReviewDecision = {
  /** The primary: "Approve" for a proposal; "Change in 3 files", "Bring in 12 files", "Connect", "Apply", "Trust this version" for the other uses. */
  approve?: ReviewVerb & { run: () => Promise<unknown> };
  /** The secondary that refuses the change. With `words` it asks first (a rejected proposal isn't offered again). */
  reject?: ReviewVerb & { words?: RejectWords; run: () => Promise<unknown> };
  /** The secondary that takes an applied change back. */
  undo?: ReviewVerb & { run: () => Promise<unknown> };
  /** A plain way out, for the uses that stand in a dialog ("Cancel"). Writes nothing. */
  cancel?: ReviewVerb & { run: () => void };
};

/** A fact a person weighs. A fact with no value is left out. */
export type ReviewFact = { label: string; value: ReactNode };

export type ReviewLayoutProps = {
  /** Where it stands: a list's detail column, or a peek over another place (a pushed screen on a phone). */
  as: "column" | "peek";
  /** Mono caps with ` // ` between facts. `ReviewOverline` writes one from its parts. */
  overline: ReactNode;
  /** What the change does, as a sentence. */
  title: string;
  /** The state's word, as a Badge after the title, when the change is no longer waiting. */
  status?: ReactNode;
  /** What Copy link copies, in a detail column. */
  link?: LinkTo;
  /** The file the change is about, for Copy link's web form in a peek. */
  webPath?: string;
  facts: readonly ReviewFact[];
  /** Messages about this change, at the top of the detail: a replacement, the run that filed it being blocked. */
  notices?: ReactNode;
  change: ChangeRead;
  /** What sits under the change, beside it in the reading order: SY-04's review context and change record (Stage L L1.5). */
  afterChange?: ReactNode;
  decision: ReviewDecision;
  /**
   * The decision before the change, for a request (places/asks): the reason in a line, the buttons,
   * what to be warned about, then what changes. Its buttons stay in the page on a phone too.
   */
  lead?: { reason: ReactNode; warning?: string };
  /** One line under the action row. */
  caption?: ReactNode;
};

/** An overline from `overlineParts`: ids keep the case they are written in; the rest take the overline's capitals. */
export function ReviewOverline({ parts }: { parts: ReturnType<typeof overlineParts> }) {
  return (
    <>
      {parts.map((p, i) => (
        <span key={i}>
          {i > 0 && " · "}
          {p.asWritten ? <span className="normal-case">{p.text}</span> : p.text}
        </span>
      ))}
    </>
  );
}

type Busy = "approve" | "reject" | "undo" | null;

/** The decision's state: which call is working, and what the last one that failed said. */
function useDecision(decision: ReviewDecision) {
  const [busy, setBusy] = useState<Busy>(null);
  const [failed, setFailed] = useState<{ verb: Exclude<Busy, null>; error: unknown } | null>(null);
  const [asking, setAsking] = useState(false);
  const run = (verb: Exclude<Busy, null>, call: () => Promise<unknown>) => async () => {
    setBusy(verb);
    setFailed(null);
    try {
      await call();
    } catch (e) {
      setFailed({ verb, error: e });
      if (verb === "reject") throw e;
    } finally {
      setBusy(null);
    }
  };
  return {
    busy,
    failed,
    asking,
    setAsking,
    approve: decision.approve ? run("approve", decision.approve.run) : undefined,
    undo: decision.undo ? run("undo", decision.undo.run) : undefined,
    reject: decision.reject ? run("reject", decision.reject.run) : undefined,
  };
}

/** The action row's buttons, where the content ends (a desktop and medium width). */
function InlineActions({ decision, d, lead }: { decision: ReviewDecision; d: ReturnType<typeof useDecision>; lead?: boolean }) {
  const frame = useAppFrame();
  const { approve, reject, undo, cancel } = decision;
  if (!approve && !reject && !undo && !cancel) return null;
  const working = d.busy !== null;
  // In the page on a phone they are the screen's main actions, so a finger gets the larger size.
  const size = lead && frame.phone ? "lg" : "default";
  return (
    <div data-slot="detail-actions" className={lead ? "flex flex-wrap items-center gap-3" : "flex flex-wrap items-center gap-3 pt-6"}>
      {approve && (
        <Button size={size} loading={d.busy === "approve"} disabled={working && d.busy !== "approve"} onClick={() => void d.approve?.()}>
          <Icon name={approve.icon ?? "checkmark"} /> {approve.label}
        </Button>
      )}
      {reject && (
        <Button variant="secondary" size={size} loading={d.busy === "reject"} disabled={working && d.busy !== "reject"} onClick={() => (reject.words ? d.setAsking(true) : void d.reject?.().catch(() => {}))}>
          <Icon name={reject.icon ?? "close"} /> {reject.label}
        </Button>
      )}
      {undo && (
        <Button variant="secondary" size={size} loading={d.busy === "undo"} disabled={working && d.busy !== "undo"} onClick={() => void d.undo?.()}>
          <Icon name={undo.icon ?? "undo"} /> {undo.label}
        </Button>
      )}
      {cancel && (
        <Button variant="ghost" disabled={working} onClick={cancel.run}>
          {cancel.label}
        </Button>
      )}
    </div>
  );
}

/** The action row on a phone: said to the chrome, which draws it as the bottom row. Draws nothing itself. */
function PhoneActions({ decision, d }: { decision: ReviewDecision; d: ReturnType<typeof useDecision> }) {
  const { approve, reject, undo, cancel } = decision;
  const working = d.busy !== null;
  const second = reject
    ? { ...reject, icon: reject.icon ?? ("close" as IconName), press: () => (reject.words ? d.setAsking(true) : void d.reject?.().catch(() => {})) }
    : undo
      ? { ...undo, icon: undo.icon ?? ("undo" as IconName), press: () => void d.undo?.() }
      : cancel
        ? { ...cancel, icon: cancel.icon ?? ("close" as IconName), press: cancel.run }
        : null;
  usePhoneActions({
    start: second ? <FloatButton size="l" extended icon={second.icon} label={second.short ?? second.label} disabled={working} onClick={second.press} /> : undefined,
    end: approve ? <FloatButton kind="primary" size="l" extended icon={approve.icon ?? "checkmark"} label={approve.short ?? approve.label} disabled={working} onClick={() => void d.approve?.()} /> : undefined,
  });
  return null;
}

export function ReviewLayout({ as, overline, title, status, link, webPath, facts, notices, change, afterChange, lead, decision, caption }: ReviewLayoutProps) {
  const frame = useAppFrame();
  const d = useDecision(decision);
  const words = d.failed ? serviceWords(d.failed.error) : "";
  // The writer refused because a file changed since the draft: nothing was written, and the
  // proposal stays. Told once, at the top, where the person reads first.
  const moved = d.failed?.verb === "approve" && changedSinceDraft(words);
  const shown = facts.filter((f) => f.value !== undefined && f.value !== null && f.value !== "" && f.value !== false);
  const failedLine =
    d.failed && !moved && d.failed.verb !== "reject" ? (
      <p role="alert" className="type-body pt-3 text-critical-text">
        {d.failed.verb === "undo" ? "Nothing was put back" : "Nothing was written"}: {words}
      </p>
    ) : null;

  const body = (
    <div className="selectable flex flex-col gap-8">
      {(moved || notices) && (
        <div className="flex flex-col gap-3 empty:hidden">
          {moved && <Banner tone="critical" title="The file changed since this was drafted. Nothing was written." body={words} />}
          {notices}
        </div>
      )}
      {lead && (
        <div className="flex flex-col gap-5">
          <p className="type-body">{lead.reason}</p>
          <InlineActions decision={decision} d={d} lead />
          {failedLine}
        </div>
      )}
      {lead?.warning && <Banner size="compact" tone="warning" title={lead.warning} />}
      {shown.length > 0 && (
        <div className="flex flex-col">
          {shown.map((f) => (
            <FieldRow key={f.label} size={frame.phone ? "stacked" : "default"} label={f.label}>
              <FieldRowValue truncate="wrap">{f.value}</FieldRowValue>
            </FieldRow>
          ))}
        </div>
      )}
      {lead ? (
        <section aria-label="What changes" className="flex flex-col gap-3">
          <SectionHeader title="What changes" />
          <FileDiffs change={change} title={title} inline />
        </section>
      ) : (
        <FileDiffs change={change} title={title} />
      )}
      {afterChange}
    </div>
  );

  const after = (
    <>
      {!frame.phone && !lead && <InlineActions decision={decision} d={d} />}
      {!lead && failedLine}
      {caption && <p className="type-caption pt-3 text-text-label">{caption}</p>}
      {decision.reject?.words && (
        <RejectConfirm
          open={d.asking}
          onOpenChange={d.setAsking}
          words={decision.reject.words}
          onReject={() => d.reject!()}
          error={d.failed?.verb === "reject" ? d.failed.error : undefined}
        />
      )}
    </>
  );

  return (
    <>
      {as === "peek" ? (
        <Peek title={title} overline={overline} webPath={webPath}>
          {body}
          {after}
        </Peek>
      ) : (
        <DetailColumn overline={overline} title={title} status={status} link={link}>
          {body}
          {after}
        </DetailColumn>
      )}
      {/* After the column, so its bottom row is the one the phone's chrome draws. */}
      {frame.phone && !lead && <PhoneActions decision={decision} d={d} />}
    </>
  );
}
