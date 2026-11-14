import { Icon, Tooltip, TooltipContent, TooltipTrigger } from "@unicron/ui";
import { SEVERITY_MARK, type Severity } from "@/shared/severity-marks";

/**
 * A severity as its mark alone (Y-07): each level has its own shape, critical also takes the
 * critical ink, and the word is in the tooltip and read aloud (D84 keeps the word; it moves off
 * the row). The glyphs and words are `SEVERITY_MARK` (severity-marks.ts).
 */
export function SeverityMark({ severity }: { severity: Severity }) {
  const s = SEVERITY_MARK[severity];
  return (
    <Tooltip>
      <TooltipTrigger render={<span role="img" aria-label={s.word} data-severity={severity} className={s.critical ? "inline-flex shrink-0 text-critical-text" : "inline-flex shrink-0"} />}>
        <Icon name={s.icon} />
      </TooltipTrigger>
      <TooltipContent>{s.word}</TooltipContent>
    </Tooltip>
  );
}
