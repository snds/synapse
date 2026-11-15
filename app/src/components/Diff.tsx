import { cn } from "@unicron/ui";
import type { DiffLine } from "@/lib/engine";

/**
 * A change shown as a unified diff: added lines on the positive role, removed on the danger role,
 * each with a sign and a screen-reader word, so the change never rests on color alone (D84).
 */
export function Diff({ lines }: { lines: DiffLine[] }) {
  return (
    <div className="overflow-hidden rounded-md border">
      <pre className="selectable overflow-x-auto py-1 font-mono text-xs leading-5">
        {lines.map((l, n) =>
          l.kind === "file" ? (
            <div key={n} className="truncate border-b bg-accent px-3 py-1.5 type-meta text-muted-foreground">
              {l.text}
            </div>
          ) : l.kind === "hunk" ? (
            <div key={n} className="px-3 text-muted-foreground">{l.text}</div>
          ) : (
            <div
              key={n}
              className={cn(
                "px-3",
                l.kind === "add" && "bg-positive-surface text-positive-text",
                l.kind === "remove" && "bg-danger-surface text-danger-text",
              )}
            >
              <span aria-hidden className="mr-2 inline-block w-2 select-none opacity-70">
                {l.kind === "add" ? "+" : l.kind === "remove" ? "−" : " "}
              </span>
              <span className="sr-only">{l.kind === "add" ? "Added: " : l.kind === "remove" ? "Removed: " : ""}</span>
              {l.text}
            </div>
          ),
        )}
      </pre>
    </div>
  );
}
