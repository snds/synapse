import { Tooltip, TooltipContent, TooltipTrigger } from "@unicron/ui";

/**
 * A control the engine can't act on yet (mercury-flows rec 17): it's shown disabled, and the
 * reason is on hover and focus, so nothing looks like it works until it's pressed. `why` comes
 * from `useWrite` or `laterWhy`; without one, the control is passed through untouched.
 */
export function Later({ why, className = "inline-flex", children }: { why?: string; className?: string; children: React.ReactNode }) {
  if (!why) return <>{children}</>;
  return (
    <Tooltip>
      {/* A disabled control takes no pointer or focus, so its wrapper holds the tooltip. */}
      <TooltipTrigger render={<span className={className} tabIndex={0} />}>
        {children}
        <span className="sr-only">{why}</span>
      </TooltipTrigger>
      <TooltipContent>{why}</TooltipContent>
    </Tooltip>
  );
}
