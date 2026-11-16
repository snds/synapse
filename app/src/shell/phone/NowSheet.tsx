// The Now sheet (the briefs' Y-02): what the strip stands for, in full. Everything waiting on
// you, one row each with its own button, calls first; then everything running, each with its
// progress, and "Stop" where the service can stop it. A tap or a swipe up on the strip opens it.
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, EmptyState, ListRow, SectionHeader, Sheet, SheetBody, SheetContent, SheetHeader, SheetOverline, SheetTitle, toast } from "@unicron/ui";
import { approvalsQuery, serviceName, timeLeft } from "@/lib/approvals";
import { agentFixJobsQuery, api, proposalsQuery } from "@/lib/engine";
import { useLive } from "@/shared/hooks";
import { harnessesQuery, setupQuery } from "@/shared/queries";
import { useNow } from "./clock";
import { runningRows, waitingRows } from "./now";
import { follow, toolLabel } from "./Strip";

export function NowSheet({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const queries = useQueryClient();
  const calls = useQuery(approvalsQuery);
  const proposals = useQuery(proposalsQuery);
  const harnesses = useQuery(harnessesQuery);
  const setup = useQuery(setupQuery);
  const live = useLive();
  const waiting = waitingRows(
    { calls: calls.data?.waiting, proposals: proposals.data, harnessChanges: harnesses.data?.proposals, setup: setup.data?.requests, runs: harnesses.data?.runs },
    serviceName,
  );
  const running = runningRows(live, toolLabel);
  const now = useNow(open && waiting.some((r) => r.deadline !== undefined));

  const stop = (id: string) =>
    void api("agent_fix_stop", { id })
      .then(() => queries.invalidateQueries({ queryKey: agentFixJobsQuery.queryKey }))
      .catch((e) => toast.error(`Couldn't stop it: ${e instanceof Error ? e.message : String(e)}`));

  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      {/* As tall as what it lists, up to the screen; then its body scrolls. */}
      <SheetContent side="bottom">
        <SheetHeader>
          <SheetOverline>Now</SheetOverline>
          <SheetTitle>What needs you</SheetTitle>
        </SheetHeader>
        <SheetBody>
          {waiting.length + running.length === 0 ? (
            <EmptyState overline="Now // 000" title="Nothing needs you." body="Nothing is running either." />
          ) : (
            <div className="flex flex-col gap-8 pb-4">
              {waiting.length > 0 && (
                <section className="flex flex-col gap-3">
                  <SectionHeader title="Waiting on you" count={waiting.length} level={3} />
                  <ul className="flex flex-col">
                    {waiting.map((r) => (
                      <ListRow
                        key={r.key}
                        render={<li />}
                        size="compact"
                        title={r.title}
                        meta={r.meta}
                        // The time left is for the eye: a call is said aloud when it arrives and at three points, not each second.
                        status={r.deadline === undefined ? undefined : <span aria-hidden>{timeLeft(r.deadline, now)}</span>}
                        action={
                          // A row that waits on you: a secondary button at the default 40 (cross-app §2; Synapse 17).
                          <Button
                            variant="secondary"
                            aria-label={`${r.action}: ${r.title}`}
                            onClick={() => {
                              onOpenChange(false);
                              follow(r.go);
                            }}
                          >
                            {r.action}
                          </Button>
                        }
                      />
                    ))}
                  </ul>
                </section>
              )}
              {running.length > 0 && (
                <section className="flex flex-col gap-3">
                  <SectionHeader title="Running" count={running.length} level={3} />
                  <ul className="flex flex-col">
                    {running.map((r) => (
                      <ListRow
                        key={r.key}
                        render={<li />}
                        tone="live"
                        title={r.title}
                        progress={r.progress ? { value: r.progress.value, min: 0, max: r.progress.max } : undefined}
                        action={r.stop ? <Button variant="secondary" onClick={() => stop(r.stop!)}>Stop</Button> : undefined}
                      />
                    ))}
                  </ul>
                </section>
              )}
            </div>
          )}
        </SheetBody>
      </SheetContent>
    </Sheet>
  );
}
