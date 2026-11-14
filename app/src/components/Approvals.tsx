import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Badge, Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, Item, ItemActions, ItemContent, ItemDescription,
  ItemFooter, ItemGroup, ItemTitle, Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle, Tooltip, TooltipContent, TooltipTrigger, cn,
} from "@unicron/ui";
import { toast } from "@unicron/ui";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { CountBadge } from "@/components/Rail";
import {
  approvals, approvalsQuery, argumentsShown, ARGUMENTS_LABEL, callSummary, errorText, onOpenApprovals, openApprovals, reachMessage, secondsLeft,
  serviceName, timeLeft, timeLeftSpoken, toastText, TOO_LATE, URGENT_S, waitingCount, type Timed,
} from "@/lib/approvals";

/**
 * "Ask first" (Stage 4 item 12, D199): an agent's call that may change something waits for you.
 * You're told without losing your place: a toast and the rail's count in the window, and a
 * notification when the window is behind others. Nothing takes the keyboard until you open the
 * list. There, each call shows what it is, who it runs as, the agent's own words (unchecked), and
 * the time left of its 2 minutes, with Deny first and the default.
 */
/** A toast for a call that just started waiting: it takes no focus, and Review opens the list. */
export function announceWaiting(w: Timed): void {
  const t = toastText(w);
  toast.warning(t.title, {
    id: `approval-${w.n}`,
    description: t.description,
    duration: Math.max(1000, w.deadline - Date.now()),
    action: { label: "Review", onClick: openApprovals },
  });
}

/** The list of waiting calls, over any page, opened on request; a finished call takes its toast with it. */
export function Approvals() {
  const [open, setOpen] = useState(false);
  useEffect(() => onOpenApprovals(() => setOpen(true)), []);
  const view = useQuery(approvalsQuery);
  const waiting = view.data?.waiting;
  const shown = useRef(new Set<number>());
  useEffect(() => {
    const now = new Set((waiting ?? []).map((w) => w.n));
    for (const n of shown.current) if (!now.has(n)) toast.dismiss(`approval-${n}`);
    shown.current = now;
  }, [waiting]);
  return <ApprovalsSheet open={open} onOpenChange={setOpen} />;
}

/** The page's clock, every second while something counts down. */
function useNow(running: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!running) return;
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [running]);
  return now;
}

function ApprovalsSheet({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const view = useQuery(approvalsQuery);
  const waiting = view.data?.waiting ?? [];
  const now = useNow(open && waiting.length > 0);
  const firstDeny = useRef<HTMLButtonElement>(null);
  const problem = reachMessage(view.data);
  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent size="lg" initialFocus={waiting.length > 0 ? firstDeny : undefined} beforeContent={<TitleBarDragStrip />}>
        <SheetHeader>
          <SheetTitle>Waiting for your answer</SheetTitle>
          <SheetDescription>
            An agent wants to run a tool that may change something. Each answer covers that one call. No answer in 2 minutes is a no.
          </SheetDescription>
        </SheetHeader>
        <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pb-4">
          {problem ? (
            <Empty>
              <EmptyHeader>
                <EmptyMedia variant="icon"><Icon name="locked" /></EmptyMedia>
                <EmptyTitle>{problem.title}</EmptyTitle>
                <EmptyDescription>{problem.body}</EmptyDescription>
              </EmptyHeader>
            </Empty>
          ) : waiting.length === 0 ? (
            <Empty>
              <EmptyHeader>
                <EmptyMedia variant="icon"><Icon name="task" /></EmptyMedia>
                <EmptyTitle>Nothing is waiting</EmptyTitle>
                <EmptyDescription>When an agent asks first, its call shows here and in a notification.</EmptyDescription>
              </EmptyHeader>
            </Empty>
          ) : (
            <ItemGroup>
              {waiting.map((w, i) => <WaitingCall key={w.n} w={w} now={now} denyRef={i === 0 ? firstDeny : undefined} />)}
            </ItemGroup>
          )}
        </div>
      </SheetContent>
    </Sheet>
  );
}

function WaitingCall({ w, now, denyRef }: { w: Timed; now: number; denyRef?: React.Ref<HTMLButtonElement> }) {
  const queries = useQueryClient();
  const answer = useMutation({
    mutationFn: (allow: boolean) => approvals.answer(w.n, allow),
    onSuccess: (answered, allow) => {
      if (!answered) toast(TOO_LATE);
      else toast(allow ? `Allowed once: ${callSummary(w)}` : `Denied: ${callSummary(w)}`);
      void queries.invalidateQueries({ queryKey: approvalsQuery.queryKey });
    },
    onError: (e) => toast.error(`Couldn't answer: ${errorText(e)}`),
  });
  const args = argumentsShown(w);
  const left = secondsLeft(w.deadline, now);
  const over = left === 0;
  return (
    <Item role="listitem" variant="outline">
      <ItemContent>
        <ItemTitle>
          <span className="font-mono">{w.tool}</span>
          <span className="font-normal text-muted-foreground">on {serviceName(w.service)}</span>
        </ItemTitle>
        <ItemDescription>
          As <span className="font-mono">{w.identity}</span>, the identity your rules chose
        </ItemDescription>
      </ItemContent>
      <ItemActions>
        <Tooltip>
          <TooltipTrigger
            render={
              <span
                role="timer"
                aria-label={timeLeftSpoken(w.deadline, now)}
                className={cn("type-meta tabular-nums", left <= URGENT_S ? "text-warning-text" : "text-muted-foreground")}
              />
            }
          >
            {timeLeft(w.deadline, now)}
          </TooltipTrigger>
          <TooltipContent>Refused if no one answers in time</TooltipContent>
        </Tooltip>
      </ItemActions>
      <ItemFooter>
        <div className="flex w-full flex-col gap-3">
          <figure className="flex flex-col gap-1">
            <figcaption className="flex items-center gap-1.5 type-meta text-muted-foreground">
              <Icon name="warning--alt" /> {ARGUMENTS_LABEL}
            </figcaption>
            {args.empty ? (
              <p className="type-support text-muted-foreground">{args.text}</p>
            ) : (
              <pre className="max-h-40 overflow-auto rounded-md bg-accent p-2 font-mono type-meta break-all whitespace-pre-wrap">{args.text}</pre>
            )}
          </figure>
          <div className="flex items-center justify-end gap-2">
            {over && <Badge variant="outline">Out of time</Badge>}
            <Button variant="outline" disabled={over || answer.isPending} onClick={() => answer.mutate(true)}>
              Allow once
            </Button>
            <Button ref={denyRef} disabled={over || answer.isPending} onClick={() => answer.mutate(false)}>
              Deny
            </Button>
          </div>
        </div>
      </ItemFooter>
    </Item>
  );
}

/**
 * The rail's entry while calls wait: the same circle as Health's count (warning), and the list a
 * click away. Collapsed to icons, the count sits on the icon's corner.
 */
export function ApprovalsRailEntry({ collapsed }: { collapsed: boolean }) {
  const view = useQuery(approvalsQuery);
  const n = waitingCount(view.data);
  if (n === 0) return null;
  const label = n === 1 ? "An agent is waiting for your answer" : "Agents are waiting for your answer";
  const button = (
    <button
      type="button"
      onClick={openApprovals}
      aria-label={collapsed ? label : undefined}
      className={cn(
        "flex h-8 items-center gap-2.5 rounded-md text-left type-support text-sidebar-foreground outline-none hover:bg-sidebar-accent/60 focus-visible:ring-2 focus-visible:ring-sidebar-ring",
        collapsed ? "w-8 justify-center" : "w-full px-2",
      )}
    >
      <span className="relative flex">
        <Icon name="user--feedback" />
        {collapsed && <CountBadge n={n} onIcon label="calls waiting for your answer" />}
      </span>
      {!collapsed && <span className="flex-1 truncate">Waiting for you</span>}
      {!collapsed && <CountBadge n={n} onIcon={false} label="calls waiting for your answer" />}
    </button>
  );
  return (
    <div className={cn("flex pb-1", collapsed ? "justify-center px-1" : "px-2")}>
      {collapsed ? (
        <Tooltip>
          <TooltipTrigger render={button} />
          <TooltipContent side="right">{label}</TooltipContent>
        </Tooltip>
      ) : button}
    </div>
  );
}
