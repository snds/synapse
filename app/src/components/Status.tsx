import { Icon, type IconName, Tooltip, TooltipContent, TooltipTrigger, cn } from "@unicron/ui";
import type { Health, Severity } from "@/mock/data";

// Status always carries a word and an icon, never color alone (D84). Colors come from
// Emphasis Engine's status roles (D82): a level-2 surface with level-4 text.
const SEVERITY: Record<Severity, { label: string; icon: IconName; tone: string }> = {
  critical: { label: "Critical", icon: "report", tone: "bg-danger-surface text-danger-text" },
  high: { label: "High", icon: "warning", tone: "bg-warning-surface text-warning-text" },
  medium: { label: "Medium", icon: "error", tone: "bg-caution-surface text-caution-text" },
  low: { label: "Low", icon: "info", tone: "bg-info-surface text-info-text" },
  info: { label: "Info", icon: "notes", tone: "bg-neutral-surface text-neutral-text" },
};

export const SEVERITIES = Object.keys(SEVERITY) as Severity[];

// A tool run's state (Health's tools, item 7), in the same word-and-icon form.
const RUN = {
  passed: { label: "Passed", icon: "check_circle", tone: "bg-positive-surface text-positive-text" },
  failed: { label: "Failed", icon: "error", tone: "bg-danger-surface text-danger-text" },
  running: { label: "Running", icon: "progress_activity", tone: "bg-info-surface text-info-text" },
  never: { label: "Not run", icon: "radio_button_unchecked", tone: "bg-neutral-surface text-neutral-text" },
} as const satisfies Record<string, { label: string; icon: IconName; tone: string }>;

export type RunState = keyof typeof RUN;

export function RunBadge({ state, label, className }: { state: RunState; label?: string; className?: string }) {
  const s = RUN[state];
  return (
    <span className={cn("inline-flex h-5 shrink-0 items-center gap-1 rounded-full px-2 text-xs font-medium", s.tone, className)}>
      <Icon name={s.icon} fill={state !== "never"} />
      {label ?? s.label}
    </span>
  );
}

export function SeverityBadge({ severity, count, className }: { severity: Severity; count?: number; className?: string }) {
  const s = SEVERITY[severity];
  return (
    <span className={cn("inline-flex h-5 shrink-0 items-center gap-1 rounded-full px-2 text-xs font-medium", s.tone, className)}>
      <Icon name={s.icon} fill />
      {count !== undefined && <span className="tabular-nums">{count.toLocaleString()}</span>}
      {s.label}
    </span>
  );
}

/**
 * Severity as its icon alone, for rows where the chip took too much width (Sean's notes, 2026-11-07,
 * f-severity-icon). Each level has its own shape as well as its color, and the word is still there:
 * in the tooltip and to screen readers (D84 keeps the word; it moves off the row).
 */
export function SeverityIcon({ severity, className }: { severity: Severity; className?: string }) {
  const s = SEVERITY[severity];
  const tone = s.tone.split(" ").find((c) => c.startsWith("text-"));
  return (
    <Tooltip>
      <TooltipTrigger render={<span role="img" aria-label={s.label} className={cn("inline-flex shrink-0", tone, className)} />}>
        <Icon name={s.icon} fill />
      </TooltipTrigger>
      <TooltipContent>{s.label}</TooltipContent>
    </Tooltip>
  );
}

const HEALTH: Record<Health, { label: string; icon: IconName; tone: string }> = {
  ok: { label: "Healthy", icon: "check_circle", tone: "text-positive-text" },
  warning: { label: "Needs a look", icon: "warning", tone: "text-warning-text" },
  critical: { label: "Critical", icon: "report", tone: "text-danger-text" },
};

export function HealthLabel({ health, compact = false }: { health: Health; compact?: boolean }) {
  const h = HEALTH[health];
  return (
    <span className={cn("inline-flex items-center gap-1 text-xs font-medium", h.tone)}>
      <Icon name={h.icon} fill />
      {compact ? <span className="sr-only">{h.label}</span> : h.label}
    </span>
  );
}
