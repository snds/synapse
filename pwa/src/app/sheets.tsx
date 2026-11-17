// The phone's two sheets: an approval's detail (SY-P5) and a live session's status (SY-S09).
// Figma "Synapse — Stage L designs", page 09 Phone, frame 8:6988, and page 10 States, frame 20:2959.
// An approval is never made by a swipe: only this sheet's button, and it asks for a passkey touch.
import { Button, DiffBlock, FieldRow, FieldRowValue, Icon, parseUnifiedDiff, Sheet, SheetBody, SheetContent, SheetFooter, SheetHeader, SheetOverline, SheetTitle } from "@unicron/ui";
import { useState } from "react";
import type { PhoneVerdict } from "../phone/decide.ts";
import type { AskOf, SessionOf } from "../phone/view.ts";
import { ago, appName, hhmm, sessionTitle } from "./words.ts";

export function ApprovalSheet({
  ask, session, onClose, onAnswer, offline,
}: {
  ask: AskOf | null;
  /** The title of the session that asked, when the phone knows it. */
  session?: string;
  onClose: () => void;
  onAnswer: (a: AskOf, v: PhoneVerdict) => Promise<void>;
  offline: boolean;
}) {
  const [busy, setBusy] = useState<PhoneVerdict | null>(null);
  const [error, setError] = useState<string | null>(null);
  const join = ask?.kind === "undo-join";
  const go = async (v: PhoneVerdict) => {
    if (!ask) return;
    setBusy(v);
    setError(null);
    try {
      await onAnswer(ask, v);
      onClose();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(null);
    }
  };
  const overline = ask ? [ask.app ?? (join ? "Synapse" : null), ask.hubName, ask.project].filter(Boolean).join(" // ") : "";
  return (
    <Sheet open={!!ask} onOpenChange={(o) => !o && onClose()}>
      <SheetContent side="bottom" height="full">
        {ask && (
          <>
            <SheetHeader>
              <SheetOverline>{overline}</SheetOverline>
              <SheetTitle>{join ? "Undo this join?" : "Approve this change?"}</SheetTitle>
            </SheetHeader>
            <SheetBody>
              <div className="flex flex-col gap-5 pb-4">
                <div className="flex flex-col gap-2">
                  <p className="type-overline text-text-label">{join ? "What happened" : "What it does"}</p>
                  <p className="type-body text-text-body">{ask.summary}</p>
                </div>
                {ask.diff &&
                  // One block per file, headed by its path and counts; the hunk lines are left out, as drawn.
                  parseUnifiedDiff(ask.diff).map((f) => (
                    <DiffBlock key={f.path} path={f.path} previousPath={f.previousPath} state={f.state} lines={f.lines.filter((l) => l.kind !== "hunk")} stats />
                  ))}
                <div className="flex flex-col">
                  {ask.session && (
                    <FieldRow label="Session">
                      <FieldRowValue truncate="wrap">{session ?? ask.session}</FieldRowValue>
                    </FieldRow>
                  )}
                  <FieldRow label={join ? "Joined" : "Asked"}>{`${hhmm(ask.asked)}, ${ago(ask.asked)}`}</FieldRow>
                  <FieldRow label={join ? "Undo until" : "Runs out"}>{join ? hhmm(ask.deadline) : `${hhmm(ask.deadline)}, then declined`}</FieldRow>
                </div>
                {error && <p className="type-caption text-critical-text">{error}</p>}
              </div>
            </SheetBody>
            <SheetFooter>
              <div className="flex w-full flex-col gap-3">
                <Button
                  block
                  loading={busy === "approve"}
                  disabled={!!busy || offline}
                  disabledReason={offline ? "Offline. It waits until the relay answers." : undefined}
                  onClick={() => void go("approve")}
                >
                  <Icon name="fingerprint-recognition" /> {join ? "Undo with Face ID" : "Approve with Face ID"}
                </Button>
                <Button block variant="outline" loading={busy === "decline"} disabled={!!busy || offline} onClick={() => void go("decline")}>
                  {join ? "Keep it" : "Decline"}
                </Button>
                <p className="type-caption text-text-label">Face ID confirms each approval.</p>
              </div>
            </SheetFooter>
          </>
        )}
      </SheetContent>
    </Sheet>
  );
}

export function StatusSheet({ session, onClose, onOpen }: { session: SessionOf | null; onClose: () => void; onOpen: (s: SessionOf) => void }) {
  return (
    <Sheet open={!!session} onOpenChange={(o) => !o && onClose()}>
      <SheetContent side="bottom">
        {session && (
          <>
            <SheetHeader>
              <SheetOverline>{`${appName(session.surface)} // ${session.machine}`}</SheetOverline>
              <SheetTitle>{sessionTitle(session)}</SheetTitle>
            </SheetHeader>
            <SheetBody>
              <div className="flex flex-col">
                <FieldRow size="stacked" label="Working on">{session.title ?? "—"}</FieldRow>
                <FieldRow size="stacked" label="Claimed">
                  {session.claimed.length ? `${session.claimed[0]}${session.claimed.length > 1 ? ` and ${session.claimed.length - 1} more` : ""}` : "Nothing"}
                </FieldRow>
                <FieldRow size="stacked" label="Project">{session.project}</FieldRow>
                <FieldRow size="stacked" label="Started">{`${hhmm(session.started)}, ${ago(session.started)}`}</FieldRow>
              </div>
            </SheetBody>
            <SheetFooter>
              <div className="flex w-full flex-col gap-2">
                <Button block onClick={() => onOpen(session)}>Open session</Button>
                <Button block variant="outline" disabled disabledReason="Pause it from the Mac.">Pause this session</Button>
              </div>
            </SheetFooter>
          </>
        )}
      </SheetContent>
    </Sheet>
  );
}
