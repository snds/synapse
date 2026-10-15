import { useState } from "react";
import { cn } from "@/lib/utils";
import { SEVERITIES, SeverityBadge } from "@/components/Status";
import { issues, type Severity } from "@/mock/data";

/** One issue list for the whole workspace (D84). Each row names the check that found it. */
export function HealthView({ selected, onSelect }: { selected: string; onSelect: (id: string) => void }) {
  const [filter, setFilter] = useState<Severity | "all">("all");
  const rows = issues.filter((i) => filter === "all" || i.severity === filter);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-1.5 border-b px-6 py-2.5" role="toolbar" aria-label="Filter by severity">
        {(["all", ...SEVERITIES] as const).map((s) => (
          <button
            key={s}
            type="button"
            aria-pressed={filter === s}
            onClick={() => setFilter(s)}
            className={cn(
              "h-7 rounded-full border px-3 text-xs capitalize outline-none focus-visible:ring-2 focus-visible:ring-ring",
              filter === s ? "border-transparent bg-primary text-primary-foreground" : "hover:bg-muted",
            )}
          >
            {s}
          </button>
        ))}
      </div>
      <ul className="min-h-0 flex-1 divide-y overflow-y-auto" role="listbox" aria-label="Issues">
        {rows.map((i) => (
          <li key={i.id} role="option" aria-selected={selected === i.id}>
            <button
              type="button"
              onClick={() => onSelect(i.id)}
              className={cn(
                "grid w-full grid-cols-[96px_1fr_auto] items-center gap-3 px-6 py-3 text-left outline-none focus-visible:bg-accent",
                selected === i.id ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
              )}
            >
              <SeverityBadge severity={i.severity} />
              <span className="min-w-0">
                <span className="block truncate text-sm font-medium">{i.title}</span>
                <span className="block truncate font-mono text-[11px] text-muted-foreground">{i.check}</span>
              </span>
              <span className="text-right text-xs text-muted-foreground">
                <span className="tabular-nums">{i.nodes}</span> {i.nodes === 1 ? "node" : "nodes"}
                <span className="block">{i.domain}</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
