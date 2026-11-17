// The keys list (the briefs' Y-05): every key that does something, in one dialog. `?` opens it,
// and so does the command menu's "Keys". The shell mounts it; nothing else here depends on the shell.
import { useRef } from "react";
import { Dialog, DialogBody, DialogContent, DialogDescription, DialogHeader, DialogTitle, FieldRow, Kbd, KbdGroup, SectionHeader } from "@unicron/ui";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { keys, mod } from "@/lib/keys";

type Row = { keys: string[]; does: string };

/** Only keys that work today, by where they work. */
const GROUPS: { title: string; rows: Row[] }[] = [
  { title: "Everywhere", rows: [
    { keys: [keys("⌘K")], does: "Open the command menu" },
    { keys: ["/"], does: "Search" },
    { keys: ["?"], does: "Show this list" },
    { keys: [keys("⌘,")], does: "Open Settings" },
    { keys: [keys("⌘\\")], does: "Collapse or open the sidebar" },
    { keys: [keys("⌘⇧C")], does: "Copy a link to what's on screen" },
    { keys: [keys("⌘J")], does: "Open or close the chat, about what's on screen" },
  ] },
  { title: "In a note", rows: [
    { keys: [keys("⌘S")], does: "Save" },
    { keys: [`${mod()}-click`], does: "Follow a link" },
  ] },
  { title: "In the command menu", rows: [
    { keys: [keys("⌘↵")], does: "Run a row's second action, such as Resume" },
  ] },
  { title: "In the graph", rows: [
    { keys: ["←", "→", "↑", "↓"], does: "Turn it" },
    { keys: ["+", "−"], does: "Zoom in and out" },
    { keys: ["F"], does: "Flat or 3D" },
    { keys: ["Home"], does: "Back to the first view" },
    { keys: ["Esc"], does: "Clear the selection" },
  ] },
];

export function KeysList({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  // Focus starts at the top, on the dialog's own sentence: the list below can take focus too, and would scroll itself into view.
  const top = useRef<HTMLSpanElement>(null);
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent size="form" beforeContent={<TitleBarDragStrip />} initialFocus={top}>
        <DialogHeader>
          <DialogTitle>Keys</DialogTitle>
          <DialogDescription>
            <span ref={top} tabIndex={-1} className="outline-none">The single keys work when you aren't typing in a field.</span>
          </DialogDescription>
        </DialogHeader>
        <DialogBody>
          {/* The list is longer than a short window: it can take focus, so the arrow keys scroll it. */}
          <div role="group" aria-label="All keys" tabIndex={0} className="flex flex-col gap-8 rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">
            {GROUPS.map((g) => (
              <section key={g.title} aria-label={g.title} className="flex flex-col gap-3">
                <SectionHeader title={g.title} />
                <div>
                  {g.rows.map((r) => (
                    <FieldRow key={r.does} label={<KbdGroup>{r.keys.map((k) => <Kbd key={k}>{k}</Kbd>)}</KbdGroup>}>
                      {r.does}
                    </FieldRow>
                  ))}
                </div>
              </section>
            ))}
          </div>
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
