// Reject asks first (the briefs' Y-09, row 4; cross-app decisions 10): a rejected proposal is not
// offered again, and the service can't take a rejection back, so the question comes before it.
// A question-size dialog on a desktop, a sheet on a phone (ConfirmDialog's own). Focus starts on
// Cancel; the yes repeats the verb. Nothing is rejected until the yes is pressed.
import { ConfirmDialog } from "@unicron/ui";
import { serviceWords } from "./model";

export type RejectWords = {
  /** The question: "Reject this fix?". */
  title: string;
  /** What follows: "It won't be offered again." */
  description: string;
  /** The yes, repeating the verb: "Reject". */
  confirmLabel: string;
};

export const REJECT_FIX: RejectWords = { title: "Reject this fix?", description: "It won't be offered again.", confirmLabel: "Reject" };
export const REJECT_CHANGE: RejectWords = { title: "Reject this change?", description: "It won't be offered again.", confirmLabel: "Reject" };

export function RejectConfirm({ open, onOpenChange, words, overline, onReject, error }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  words: RejectWords;
  /** The proposal's id, as written. */
  overline?: string;
  /** Runs on the yes. The question stays open, its yes busy, until it settles; it stays open on a failure. */
  onReject: () => Promise<unknown>;
  /** A failed reject, in the service's words. */
  error?: unknown;
}) {
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={onOpenChange}
      overline={overline}
      title={words.title}
      description={words.description}
      confirmLabel={words.confirmLabel}
      confirmIcon="close"
      onConfirm={onReject}
      error={error ? `Nothing was rejected: ${serviceWords(error)}` : undefined}
    />
  );
}
