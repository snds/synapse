// A time in a row, by the four apps' rule (lib/clock-time.ts): the clock time, the weekday or the
// date, with how long ago in its tooltip, which a screen reader hears as the time's description.
import { Fragment, type ReactNode } from "react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@unicron/ui";
import { ageWords, rowTime, toMs, type Moment } from "@/lib/clock-time";

export function ClockTime({ at, prefix }: { at: Moment | null | undefined; prefix?: string }) {
  const ms = toMs(at);
  if (ms === null) return prefix ? <>{prefix}</> : null;
  const when = rowTime(ms);
  const ago = ageWords(ms);
  return (
    <Tooltip>
      <TooltipTrigger render={<time dateTime={new Date(ms).toISOString()} aria-description={ago} />}>{prefix ? `${prefix} ${when}` : when}</TooltipTrigger>
      <TooltipContent>{ago}</TooltipContent>
    </Tooltip>
  );
}

/** A row's meta line, its parts joined with ` // `: the drawn separator. Empty parts drop out. */
export function metaLine(...parts: (ReactNode | false | null | undefined)[]): ReactNode {
  const shown = parts.filter((p) => p !== false && p !== null && p !== undefined && p !== "");
  return shown.map((p, i) => <Fragment key={i}>{i > 0 && " // "}{p}</Fragment>);
}
