import { Icon, type IconName, Spinner, Tooltip, TooltipContent, TooltipTrigger, cn } from "@unicron/ui";
import type { Health, Severity } from "@/mock/data";

// Status always carries a word and an icon, never color alone (D84). Colors come from
// Emphasis Engine's status roles (D82): a level-2 surface with level-4 text.
const SEVERITY: Record<Severity, { label: string; icon: IconName; tone: string }> = {
  critical: { label: "Critical", icon: "warning--hex", tone: "bg-danger-surface text-danger-text" },
  high: { label: "High", icon: "warning--alt", tone: "bg-warning-surface text-warning-text" },
  medium: { label: "Medium", icon: "warning", tone: "bg-caution-surface text-caution-text" },
  low: { label: "Low", icon: "information", tone: "bg-info-surface text-info-text" },
  info: { label: "Info", icon: "text--long-paragraph", tone: "bg-neutral-surface text-neutral-text" },
};

export const SEVERITIES = Object.keys(SEVERITY) as Severity[];

// A tool run's state (Health's tools, item 7), in the same word-and-icon form. A run under way has
// no icon: it shows the spinner (Unicron 1.0: a spinner is not an icon).
const RUN = {
  passed: { label: "Passed", icon: "checkmark--outline", tone: "bg-positive-surface text-positive-text" },
  failed: { label: "Failed", icon: "warning", tone: "bg-danger-surface text-danger-text" },
  running: { label: "Running", icon: null, tone: "bg-info-surface text-info-text" },
  never: { label: "Not run", icon: "radio-button", tone: "bg-neutral-surface text-neutral-text" },
} as const satisfies Record<string, { label: string; icon: IconName | null; tone: string }>;

export type RunState = keyof typeof RUN;

export function RunBadge({ state, label, className }: { state: RunState; label?: string; className?: string }) {
  const s = RUN[state];
  return (
    <span className={cn("inline-flex h-5 shrink-0 items-center gap-1 rounded px-2 text-xs font-medium", s.tone, className)}>
      {/* The word beside it says what runs, so the spinner is not announced a second time. */}
      {s.icon ? <Icon name={s.icon} /> : <Spinner role="presentation" aria-label={undefined} aria-hidden />}
      {label ?? s.label}
    </span>
  );
}

export function SeverityBadge({ severity, count, className }: { severity: Severity; count?: number; className?: string }) {
  const s = SEVERITY[severity];
  return (
    <span className={cn("inline-flex h-5 shrink-0 items-center gap-1 rounded px-2 text-xs font-medium", s.tone, className)}>
      <Icon name={s.icon} />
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
        <Icon name={s.icon} />
      </TooltipTrigger>
      <TooltipContent>{s.label}</TooltipContent>
    </Tooltip>
  );
}

const HEALTH: Record<Health, { label: string; icon: IconName; tone: string }> = {
  ok: { label: "Healthy", icon: "checkmark--outline", tone: "text-positive-text" },
  warning: { label: "Needs a look", icon: "warning--alt", tone: "text-warning-text" },
  critical: { label: "Critical", icon: "warning--hex", tone: "text-danger-text" },
};

export function HealthLabel({ health, compact = false }: { health: Health; compact?: boolean }) {
  const h = HEALTH[health];
  return (
    <span className={cn("inline-flex items-center gap-1 text-xs font-medium", h.tone)}>
      <Icon name={h.icon} />
      {compact ? <span className="sr-only">{h.label}</span> : h.label}
    </span>
  );
}
