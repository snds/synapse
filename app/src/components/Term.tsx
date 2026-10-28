import { Tooltip, TooltipContent, TooltipTrigger } from "@unicron/ui";
import { GLOSSARY, type TermId } from "@/lib/glossary";

/**
 * A word with its plain meaning on hover or focus. The dotted underline says there's more; it's a
 * tab stop, so keyboard and screen-reader users reach the meaning too (aria-description).
 */
export function Term({ id, children }: { id: TermId; children?: React.ReactNode }) {
  const g = GLOSSARY[id];
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <span
            tabIndex={0}
            aria-description={g.means}
            className="cursor-help rounded-sm underline decoration-dotted decoration-from-font underline-offset-2 outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
        }
      >
        {children ?? g.term}
      </TooltipTrigger>
      <TooltipContent>{g.means}</TooltipContent>
    </Tooltip>
  );
}
