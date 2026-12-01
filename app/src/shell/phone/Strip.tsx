// The phone's status strip (the briefs' Y-02; cross-app decisions 1 and 2): one strip above the
// bottom row on every screen, pushed ones too. Yellow for the first thing that waits on you,
// with its one action as a button of its own; the live colour for what is running; and, once the
// Overview or Checks has scrolled with nothing waiting or running, how many checks fail. Its text
// is one button that opens the Now sheet, and a swipe up does the same. It is never dismissed.
import { useState } from "react";
import { useRouterState } from "@tanstack/react-router";
import { AppFrameAccessory, formatPromptCountdown, useAppFrame } from "@unicron/ui";
import { openApprovals, secondsLeft, serviceName } from "@/lib/approvals";
import { HEALTH_TOOLS } from "@/lib/tools";
import { useLive, useNavCounts, useNeedsYou } from "@/shared/hooks";
import { useAskFirstOpen } from "../ask-first/open";
import { hrefTo, placeOf } from "../nav";
import type { Go } from "../needs-you-words";
import { useWorkspaceSwitch } from "../workspaces";
import { goTo, useNow } from "./clock";
import { NowSheet } from "./NowSheet";
import { stripOwn, stripWords } from "./stripWords";

export const toolLabel = (tool: string, run: string) => HEALTH_TOOLS.find((t) => t.tool === tool && t.run === run)?.label;

/** Follows an action: the Ask first layer, or an address. */
export const follow = (go: Go) => ("ask" in go ? openApprovals() : goTo(hrefTo(go.to, go.search)));

export function Strip() {
  const location = useRouterState({ select: (s) => s.location });
  const path = location.pathname;
  // What this place lists itself, and while the Ask first layer is open its calls, stay out of the strip.
  const asking = useAskFirstOpen();
  const needs = useNeedsYou(stripOwn(path, location.search as Record<string, unknown>, asking));
  const live = useLive();
  const nav = useNavCounts();
  const sw = useWorkspaceSwitch();
  const frame = useAppFrame();
  const [now, setNow] = useState(false);
  const words = stripWords({ needs, live, opening: sw.opening, place: placeOf(path), failing: nav.counts.checks, service: serviceName, toolLabel });
  const clock = useNow(words?.deadline !== undefined);
  const left = words?.deadline === undefined ? undefined : secondsLeft(words.deadline, clock);

  return (
    <>
      {words && (
        <AppFrameAccessory
          // The redesign's needs-you strip is neutral (canvas G8): the yellow's small ink falls under APCA Bronze.
          tone={words.tone === "needs-you" ? "neutral" : words.tone}
          meta={
            <>
              {words.meta}
              {/* The countdown is for the eye; a screen reader is told of the call, not each second. */}
              {left !== undefined && <span aria-hidden> · {formatPromptCountdown(left * 1000)}</span>}
              {words.more ? ` · +${words.more}` : null}
            </>
          }
          title={words.title}
          // The word, as drawn. In the strip's compact form (in the scrolled bottom row, and on a short
          // screen) there is only room for a glyph, which the word names.
          action={words.action ? { label: words.action.label, icon: frame.minimized || frame.layout === "rail" ? "arrow--right" : undefined, onClick: () => follow(words.action!.go) } : undefined}
          progress={words.progress ? { value: words.progress.value, max: words.progress.max } : undefined}
          onOpen={() => setNow(true)}
          openLabel="Open what needs you and what is running"
          announce={words.announce}
          scrolledOnly={words.scrolledOnly}
          // The action is a shortcut to what the strip already opens, never an undo: toasts stack
          // above the strip (answer confirmations, errors) instead of waiting for it to end.
          holdsToasts={false}
        />
      )}
      <NowSheet open={now} onOpenChange={setNow} />
    </>
  );
}
