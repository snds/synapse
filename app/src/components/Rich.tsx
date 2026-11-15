import { useState } from "react";
import { cn } from "@unicron/ui";
import { toast } from "@unicron/ui";
import { IN_APP, openUrl } from "@/lib/engine";
import { lead, spans } from "@/lib/rich";

/**
 * Baton text rendered as the inline Markdown it is (F17): bold, emphasis, code and links, built as
 * elements, never as HTML. A web link opens in the browser; any other target stays text, since a
 * baton's relative paths don't open on their own.
 */
export function Rich({ text, className }: { text: string; className?: string }) {
  return (
    <span className={className}>
      {spans(text).map((s, i) => {
        switch (s.kind) {
          case "strong":
            return <strong key={i} className="font-semibold text-foreground">{s.text}</strong>;
          case "em":
            return <em key={i}>{s.text}</em>;
          case "code":
            return <code key={i} className="rounded bg-accent px-1 py-px font-mono text-[0.92em] text-foreground">{s.text}</code>;
          case "link":
            return /^https?:\/\//.test(s.href) ? (
              <a
                key={i}
                href={s.href}
                className="text-primary-text underline underline-offset-2 hover:no-underline focus-visible:outline-2 focus-visible:outline-ring"
                onClick={(e) => {
                  if (!IN_APP) return;
                  e.preventDefault();
                  void openUrl(s.href).catch((err) => toast.error(String(err)));
                }}
              >
                {s.text}
              </a>
            ) : (
              <span key={i} title={s.href}>{s.text}</span>
            );
          default:
            return s.text;
        }
      })}
    </span>
  );
}

/**
 * Long text, led by its first sentence with the rest a click away (F18, F24): what a field is
 * about reads at a glance, and nothing is lost. Short text shows whole, with no control.
 */
export function Lead({ text, className, max }: { text: string; className?: string; max?: number }) {
  const [open, setOpen] = useState(false);
  const { lead: first, rest } = lead(text, max);
  return (
    <div className={cn("flex min-w-0 flex-col gap-1", className)}>
      <p className="type-body type-measure break-words">
        <Rich text={open || !rest ? text : first} />
      </p>
      {rest && (
        <button
          type="button"
          className="type-meta self-start text-primary-text underline-offset-2 outline-none hover:underline focus-visible:underline"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {open ? "Show less" : "Show the rest"}
        </button>
      )}
    </div>
  );
}
