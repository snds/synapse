import { useEffect, useMemo, useRef, useState } from "react";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { Dialog, DialogContent, DialogTitle, Icon, type IconName, cn } from "@unicron/ui";
import { useQueryClient } from "@tanstack/react-query";
import { PLACES, useGoTo } from "@/components/Rail";
import { overviewQuery } from "@/lib/engine";

type Command = { id: string; label: string; icon: IconName; hint?: string; run: () => void };

/** Every action reachable from the keyboard (D84). Opens with ⌘K or Ctrl+K. */
export function CommandPalette({ open, onOpenChange, onTheme }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onTheme: (t: "light" | "dark" | "system") => void;
}) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const goTo = useGoTo();
  const queries = useQueryClient();
  const commands = useMemo<Command[]>(() => {
    const refresh = () => void queries.refetchQueries({ queryKey: overviewQuery.queryKey });
    return [
      ...PLACES.flatMap((g) => g.items.map((p) => ({ id: p.id, label: `Go to ${p.label}`, icon: p.icon, hint: g.group, run: () => goTo(p.id) }))),
      { id: "settings", label: "Go to Settings", icon: "settings", run: () => goTo("settings") },
      { id: "refresh", label: "Refresh the index", icon: "refresh", hint: "Engine", run: refresh },
      { id: "checks", label: "Run checks now", icon: "fact_check", hint: "Health", run: () => { refresh(); goTo("health"); } },
      { id: "route", label: "What will this request load?", icon: "alt_route", hint: "Domains & skills", run: () => goTo("skills") },
      { id: "light", label: "Theme: light", icon: "light_mode", run: () => onTheme("light") },
      { id: "dark", label: "Theme: dark", icon: "dark_mode", run: () => onTheme("dark") },
      { id: "system", label: "Theme: match the system", icon: "contrast", run: () => onTheme("system") },
    ];
  }, [goTo, onTheme, queries]);
  const shown = commands.filter((c) => c.label.toLowerCase().includes(query.toLowerCase()));

  useEffect(() => { setActive(0); }, [query, open]);
  useEffect(() => { if (!open) setQuery(""); }, [open]);

  const run = (c?: Command) => {
    if (!c) return;
    c.run();
    onOpenChange(false);
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      {/* Base UI moves focus itself, so autoFocus lands a moment late and early keystrokes are
          lost. Naming the input as the dialog's first focus puts it there at once. */}
      <DialogContent className="gap-0 overflow-hidden p-0 sm:max-w-lg" showCloseButton={false} initialFocus={input} beforeContent={<TitleBarDragStrip />}>
        <DialogTitle className="sr-only">Commands</DialogTitle>
        <div className="flex items-center gap-2 border-b px-3">
          <span className="flex text-sm"><Icon name="search" tone="muted" /></span>
          <input
            ref={input}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(a + 1, shown.length - 1)); }
              if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(a - 1, 0)); }
              if (e.key === "Enter") { e.preventDefault(); run(shown[active]); }
            }}
            placeholder="Type a command or a place"
            aria-label="Command"
            role="combobox"
            aria-expanded
            aria-controls="palette-list"
            aria-activedescendant={shown[active] ? `cmd-${shown[active].id}` : undefined}
            className="h-11 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
          />
        </div>
        <ul id="palette-list" role="listbox" className="max-h-80 overflow-y-auto p-1">
          {shown.map((c, n) => (
            <li
              key={c.id + c.label}
              id={`cmd-${c.id}`}
              role="option"
              aria-selected={n === active}
              onMouseEnter={() => setActive(n)}
              onClick={() => run(c)}
              className={cn("flex h-9 cursor-default items-center gap-2.5 rounded-md px-2.5 text-sm", n === active && "bg-accent text-accent-foreground")}
            >
              <Icon name={c.icon} tone="muted" />
              <span className="flex-1">{c.label}</span>
              {c.hint && <span className="text-xs text-muted-foreground">{c.hint}</span>}
            </li>
          ))}
          {shown.length === 0 && <li className="px-3 py-6 text-center text-sm text-muted-foreground">No command matches</li>}
        </ul>
      </DialogContent>
    </Dialog>
  );
}
