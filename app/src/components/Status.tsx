import { Icon, type IconName, cn } from "@unicron/ui";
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

export function SeverityBadge({ severity, count, className }: { severity: Severity; count?: number; className?: string }) {
  const s = SEVERITY[severity];
  return (
    <span className={cn("inline-flex h-5 shrink-0 items-center gap-1 rounded-full px-2 text-xs font-medium", s.tone, className)}>
      <Icon className="size-3.5" name={s.icon} fill />
      {count !== undefined && <span className="tabular-nums">{count.toLocaleString()}</span>}
      {s.label}
    </span>
  );
}

const HEALTH: Record<Health, { label: string; icon: IconName; tone: string }> = {
  ok: { label: "Healthy", icon: "check_circle", tone: "text-success-text" },
  warning: { label: "Needs a look", icon: "warning", tone: "text-warning-text" },
  critical: { label: "Critical", icon: "report", tone: "text-danger-text" },
};

export function HealthLabel({ health, compact = false }: { health: Health; compact?: boolean }) {
  const h = HEALTH[health];
  return (
    <span className={cn("inline-flex items-center gap-1 text-xs font-medium", h.tone)}>
      <Icon className="size-[15px]" name={h.icon} fill />
      {compact ? <span className="sr-only">{h.label}</span> : h.label}
    </span>
  );
}
