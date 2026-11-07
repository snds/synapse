import { cn } from "@unicron/ui";

/**
 * A determinate progress bar (D192): how much of a run is done, for anyone watching it. The
 * design system has no progress component yet, so this one is built from its tokens: a muted
 * track and a primary fill, with `role="progressbar"` and its values for assistive tech.
 */
export function Progress({ value, max, label, className }: {
  value: number;
  max: number;
  /** What's progressing, for assistive tech: "Fixing files". */
  label: string;
  className?: string;
}) {
  const pct = max > 0 ? Math.min(100, Math.round((value / max) * 100)) : 0;
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={max}
      aria-valuenow={value}
      aria-valuetext={`${value} of ${max}`}
      className={cn("h-1.5 w-full overflow-hidden rounded-full bg-muted", className)}
    >
      <div className="h-full rounded-full bg-primary transition-[width] duration-300 motion-reduce:transition-none" style={{ width: `${pct}%` }} />
    </div>
  );
}
