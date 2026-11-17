// The app's keys (the briefs' Y-01 and Y-05; cross-app decisions 6). Keys with ⌘ or Ctrl work
// everywhere; the single keys (`/` and `?`) only when focus is not in a field or a layer, where
// they are text. ⌘\ is the sidebar's own: Unicron's frame takes it.
import { useEffect, useRef } from "react";

export type ShellKeys = {
  palette: () => void;
  search: () => void;
  keys: () => void;
  settings: () => void;
  copyLink: () => void;
  /** Opens or closes the chat, scoped to what's on screen (⌘J; SY-02, L1.3). */
  chat?: () => void;
};

/** True when a key press is typing: in a field, an editor, or anything inside a dialog, menu or popover. */
function typing(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return !!target.closest("input, textarea, select, [contenteditable=''], [contenteditable='true'], [role=textbox], [role=combobox], .cm-editor, [role=dialog], [role=alertdialog], [role=menu]");
}

/** Listens for the app's keys while the shell is mounted. */
export function useShellKeys(actions: ShellKeys): void {
  const latest = useRef(actions);
  latest.current = actions;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const a = latest.current;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        a.palette();
      } else if (mod && !e.shiftKey && !e.altKey && e.key === ",") {
        // ⌘, opens Settings, as in every Mac app.
        e.preventDefault();
        a.settings();
      } else if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "j" && a.chat) {
        e.preventDefault();
        a.chat();
      } else if (mod && e.shiftKey && !e.altKey && e.key.toLowerCase() === "c") {
        e.preventDefault();
        a.copyLink();
      } else if (!mod && !e.altKey && !typing(e.target)) {
        if (e.key === "/") {
          e.preventDefault();
          a.search();
        } else if (e.key === "?") {
          e.preventDefault();
          a.keys();
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
