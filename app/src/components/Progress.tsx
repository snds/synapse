import { cn } from "@unicron/ui";

/**
 * A determinate progress bar (D192): how much of a run is done, for anyone watching it. The
 * app drew this one before the design system had a progress bar: a quiet track and the live
 * fill (it shows an agent's run), with `role="progressbar"` and its values for assistive tech.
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
      className={cn("h-1.5 w-full overflow-hidden rounded bg-accent", className)}
    >
      <div className="h-full rounded bg-secondary-live transition-[width] duration-300 motion-reduce:transition-none" style={{ width: `${pct}%` }} />
    </div>
  );
}
