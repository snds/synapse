import { cn } from "@unicron/ui";

/**
 * One row of Health's issue list (Sean's app feedback, 2026-10-28). The whole row highlights and
 * clicks, whether or not it has a button. The optional trailing button (`action`, hidden by
 * `hideAction`) runs its own action and never the row's.
 *
 * The row's own button stretches over the row (a `before:` layer), so the trailing button can sit
 * beside it rather than inside it: a button inside a button isn't allowed, and a screen reader
 * hears two separate controls.
 */
export function HealthRow({ onClick, current, expanded, controls, nested, action, hideAction, children }: {
  onClick: () => void;
  /** The row's issue is the one open in the sheet. */
  current?: boolean;
  /** For a row that opens a group: whether it's open, and the list it opens. */
  expanded?: boolean;
  controls?: string;
  /** Indented under a group's row. */
  nested?: boolean;
  /** A button at the row's end, such as a fix for the row's issues. */
  action?: React.ReactNode;
  hideAction?: boolean;
  /** The row's content, laid out by the caller. */
  children: React.ReactNode;
}) {
  const showAction = !!action && !hideAction;
  return (
    <div
      className={cn(
        "relative flex w-full items-center gap-3 pr-6",
        nested ? "pl-12" : "pl-6",
        current ? "bg-primary-soft text-foreground edge-l" : "hover:bg-state-hover",
        "has-[>button:focus-visible]:bg-accent",
      )}
    >
      <button
        type="button"
        aria-current={current ? "true" : undefined}
        aria-expanded={expanded}
        aria-controls={controls}
        onClick={onClick}
        className="min-w-0 flex-1 py-2.5 text-left outline-none before:absolute before:inset-0 before:content-['']"
      >
        {children}
      </button>
      {showAction && (
        // Above the row's stretched layer, and its clicks stop here, so they never reach the row.
        <div className="relative z-10 flex shrink-0" onClick={(e) => e.stopPropagation()}>
          {action}
        </div>
      )}
    </div>
  );
}
