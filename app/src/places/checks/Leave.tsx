// "Leave it for now" (Sean's design decision 2, 2027-01-01): a problem put aside until a day you
// pick. It leaves the list and every count until then (`issue_leave`, sy-service's left.rs), and the
// filter's "Left for later" holds it meanwhile.
//
// Unicron has no date picker yet, so the day is a Text Field of type `date` (a Unicron gap).
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { AdaptiveDialog, Button, TextField, toast } from "@unicron/ui";
import { api, overviewQuery, type OverviewData } from "@/lib/engine";
import { dayKey, dayWords } from "./days";

/** Leaves issues until a day, or brings them back with none. The list changes at once. */
export function useLeave() {
  const queries = useQueryClient();
  const leave = useMutation({
    mutationFn: (a: { ids: string[]; until: string | null }) => api<{ left: Record<string, string> }>("issue_leave", a),
    onSuccess: ({ left }, a) => {
      queries.setQueryData<OverviewData>(overviewQuery.queryKey, (was) => was && { ...was, left });
      if (a.until) toast(`Left until ${dayWords(a.until)}`, { action: { label: "Undo", onClick: () => leave.mutate({ ids: a.ids, until: null }) } });
      else toast("Back in the list");
    },
    onError: (e) => toast.error(`Nothing changed: ${e instanceof Error ? e.message : String(e)}`),
  });
  return leave;
}

const later = (days: number) => dayKey(new Date(Date.now() + days * 86_400_000));

/** The day picker for some issues; `slot` goes anywhere in the tree. `onLeft` runs once they are put aside. */
export function useLeaveDialog(ids: string[], onLeft?: () => void) {
  const [open, setOpen] = useState(false);
  const [day, setDay] = useState("");
  const leave = useLeave();
  const first = later(1);
  const ok = /^\d{4}-\d{2}-\d{2}$/.test(day) && day >= first;
  return {
    open: () => { setDay(later(7)); setOpen(true); },
    bringBack: () => leave.mutate({ ids, until: null }),
    slot: (
      <AdaptiveDialog
        open={open}
        onOpenChange={setOpen}
        title="Leave it until"
        footer={
          <>
            <Button variant="secondary" onClick={() => setOpen(false)}>Cancel</Button>
            <Button disabled={!ok} loading={leave.isPending} onClick={() => leave.mutate({ ids, until: day }, { onSuccess: () => { setOpen(false); onLeft?.(); } })}>Leave it</Button>
          </>
        }
      >
        <TextField type="date" label="Date" min={first} value={day} onChange={(e) => setDay(e.target.value)} error={day && !ok ? "Pick a day after today." : undefined} />
      </AdaptiveDialog>
    ),
  };
}
