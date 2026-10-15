import { useEffect, useMemo, useState } from "react";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Icon } from "@/components/ui/icon";
import { cn } from "@/lib/utils";
import { PLACES, type Place } from "@/components/Rail";

type Command = { id: string; label: string; icon: string; hint?: string; run: () => void };

/** Every action reachable from the keyboard (D84). Opens with ⌘K or Ctrl+K. */
export function CommandPalette({ open, onOpenChange, onPlace, onTheme }: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onPlace: (p: Place) => void;
  onTheme: (t: "light" | "dark" | "system") => void;
}) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const commands = useMemo<Command[]>(() => [
    ...PLACES.flatMap((g) => g.items.map((p) => ({ id: p.id, label: `Go to ${p.label}`, icon: p.icon, hint: g.group, run: () => onPlace(p.id) }))),
    { id: "settings", label: "Go to Settings", icon: "settings", run: () => onPlace("settings") },
    { id: "checks", label: "Run checks now", icon: "fact_check", hint: "Health", run: () => onPlace("health") },
    { id: "route", label: "What will this request load?", icon: "alt_route", hint: "Domains & skills", run: () => onPlace("skills") },
    { id: "light", label: "Theme: light", icon: "light_mode", run: () => onTheme("light") },
    { id: "dark", label: "Theme: dark", icon: "dark_mode", run: () => onTheme("dark") },
    { id: "system", label: "Theme: match the system", icon: "contrast", run: () => onTheme("system") },
  ], [onPlace, onTheme]);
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
      <DialogContent className="gap-0 overflow-hidden p-0 sm:max-w-lg" showCloseButton={false}>
        <DialogTitle className="sr-only">Commands</DialogTitle>
        <div className="flex items-center gap-2 border-b px-3">
          <Icon name="search" size={18} className="text-muted-foreground" />
          <input
            autoFocus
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
              <Icon name={c.icon} size={18} className="text-muted-foreground" />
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
