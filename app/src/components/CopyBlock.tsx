import { useEffect, useRef, useState } from "react";
import { IconButton, cn } from "@unicron/ui";

/**
 * Output you might want elsewhere, with a copy button in its corner, as in Claude and other agent
 * tools (Sean's notes, 2026-11-07, f-copy-output). Copying swaps the icon for a check for two
 * seconds and says "Copied" to screen readers; a blocked clipboard says so the same way.
 */
export function CopyBlock({ text, className, children }: { text: string; className?: string; children?: React.ReactNode }) {
  const [state, setState] = useState<"idle" | "copied" | "failed">("idle");
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const copy = () => {
    window.clearTimeout(timer.current);
    navigator.clipboard.writeText(text).then(
      () => setState("copied"),
      () => setState("failed"),
    );
    timer.current = window.setTimeout(() => setState("idle"), 2000);
  };
  return (
    <div className="group/copy relative">
      {children ?? (
        <pre className={cn("selectable overflow-auto rounded-md bg-muted p-3 pr-10 font-mono text-xs whitespace-pre-wrap", className)}>{text}</pre>
      )}
      <span className="absolute top-1.5 right-1.5">
        <IconButton
          label={state === "copied" ? "Copied" : state === "failed" ? "Couldn't copy: select the text instead" : "Copy"}
          icon={state === "copied" ? "check" : state === "failed" ? "error" : "content_copy"}
          size="icon-sm"
          onClick={copy}
        />
      </span>
      <span className="sr-only" aria-live="polite">{state === "copied" ? "Copied" : state === "failed" ? "Couldn't copy" : ""}</span>
    </div>
  );
}
