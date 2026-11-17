// SY-05, confirm a destructive action (Stage L item L1.6, LS2, X4): an agent asks to retire or
// move items, and nothing is proposed until the person says yes here. The dialog opens by itself
// when an ask arrives. It names every file that goes and where its text is kept, never a count
// alone; the yes repeats the verb and the number ("Archive 3 items"); Cancel is the safe default
// and takes focus. Cancel, Escape or closing is a no; no answer in 2 minutes is a no.
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ConfirmDialog, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, toast } from "@unicron/ui";
import { askNotice, askRows, askWords, currentAsk, guard, guardAnsweredWords, guardQuery, guardReachMessage, WHY_LABEL, type TimedAsk } from "@/lib/guard";
import { errorText } from "@/lib/approvals";
import { useNow } from "../phone/clock";

export function ConfirmDestructive() {
  const queries = useQueryClient();
  const view = useQuery(guardQuery);
  const ask = currentAsk(view.data);
  // The ask the person closed, so the dialog stays shut for it while the no goes through.
  const [closed, setClosed] = useState<number | null>(null);
  const open = !!ask && ask.n !== closed;
  const now = useNow(open);

  useEffect(() => {
    if (!ask) setClosed(null);
  }, [ask]);

  const answer = useMutation({
    mutationFn: ({ a, yes }: { a: TimedAsk; yes: boolean }) => guard.answer(a.n, yes, a.plan),
    onSuccess: (answered, { a, yes }) => {
      void queries.invalidateQueries({ queryKey: guardQuery.queryKey });
      if (answered) toast(guardAnsweredWords(yes, a));
    },
  });

  if (!ask) return null;
  const words = askWords(ask);
  const problem = guardReachMessage(view.data);

  return (
    <ConfirmDialog
      key={ask.n}
      open={open}
      onOpenChange={(next) => {
        if (!next) setClosed(ask.n);
      }}
      // 720, as SY-05 is drawn: two long paths side by side.
      size="compose"
      tone="destructive"
      overline={words.overline}
      title={words.title}
      description={words.description}
      confirmLabel={words.confirmLabel}
      confirmDisabled={!!problem}
      disabledReason={problem ?? undefined}
      error={answer.isError ? `Couldn't answer: ${errorText(answer.error)}` : undefined}
      onConfirm={() => answer.mutateAsync({ a: ask, yes: true })}
      onCancel={() => answer.mutate({ a: ask, yes: false })}
    >
      <div className="flex flex-col gap-4">
        <Table label={words.title} containerClassName="max-h-96" stickyHeader>
          <TableHeader>
            <TableRow>
              <TableHead>Item</TableHead>
              <TableHead>{words.keptAt}</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {askRows(ask).map((r) => (
              <TableRow key={r.item}>
                <TableCell>{r.item}</TableCell>
                <TableCell>{r.kept}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {/* Who asks, and the time left (not a live region, so a screen reader isn't told each tick). */}
        <p className="type-caption text-text-secondary">
          {askNotice(ask, ask.deadline, now)}
        </p>
        {ask.why && (
          <blockquote className="flex flex-col gap-1">
            <p className="type-overline text-text-label">{WHY_LABEL}</p>
            <p className="type-body text-text-secondary">{ask.why}</p>
          </blockquote>
        )}
      </div>
    </ConfirmDialog>
  );
}
