// The needs-you block on desktop (the briefs' Y-04; cross-app decisions 1 and 2, §2 as amended
// by Synapse 4): one yellow block at the top of the content, for the first thing that waits, with
// `// +n` when things of another kind wait too. An agent's call shows it on every screen; what can
// wait shows it on the Overview only, and as a count beside its place everywhere. A place that
// lists that kind itself leaves it out, so nothing is shown twice.
import { useEffect, useState } from "react";
import { useRouterState } from "@tanstack/react-router";
import { Button, NeedsYou, formatCountdown } from "@unicron/ui";
import { openApprovals, serviceName } from "@/lib/approvals";
import { useNeedsYou } from "@/shared/hooks";
import { blockShows, type Own } from "@/shared/needs-you";
import { useAskFirstOpen } from "./ask-first/open";
import { hrefTo } from "./nav";
import { blockWords, ownAt, type Go } from "./needs-you-words";

/** Seconds until `deadline` on this page's clock, ticking once a second while there is one. */
function useSecondsLeft(deadline: number | undefined): number | undefined {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (deadline === undefined) return;
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [deadline]);
  return deadline === undefined ? undefined : Math.max(0, Math.ceil((deadline - now) / 1000));
}

/** An action of the block: a link to where the thing is reviewed, or the button that opens Ask first. */
function action(a: { label: string; go: Go }, variant: "needs-you" | "needs-you-text") {
  return "ask" in a.go ? (
    <Button variant={variant} onClick={openApprovals}>{a.label}</Button>
  ) : (
    <Button variant={variant} nativeButton={false} render={<a href={hrefTo(a.go.to, a.go.search)} />}>{a.label}</Button>
  );
}

/**
 * The block, or nothing when nothing waits here. `own` adds to what the address already says the
 * place lists (a place that knows better than its address passes it).
 */
export function WaitingBlock({ own }: { own?: Own }) {
  const location = useRouterState({ select: (s) => s.location });
  // While the Ask first layer is open the calls are its own: the block shows the next kind, or nothing.
  const asking = useAskFirstOpen();
  const needs = useNeedsYou({ ...ownAt(location.pathname, location.search as Record<string, unknown>), ...(asking ? { calls: true } : {}), ...own });
  const words = blockShows(needs.first, location.pathname === "/") ? blockWords(needs.first!, serviceName) : null;
  const left = useSecondsLeft(words?.deadline);
  if (!words) return null;
  return (
    <NeedsYou
      title={
        left === undefined ? words.title : (
          <>
            {words.title}
            {/* The countdown is for the eye; a screen reader is told of the call once, not each second. */}
            <span aria-hidden> // {formatCountdown(left)}</span>
          </>
        )
      }
      more={needs.more || undefined}
      body={words.body}
      action={action(words.action, "needs-you")}
      secondaryAction={words.secondary ? action(words.secondary, "needs-you-text") : undefined}
    />
  );
}
