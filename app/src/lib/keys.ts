/**
 * Keyboard labels for the system the app runs on (mercury-flows rec 21): ⌘ on Apple, Ctrl
 * elsewhere. Shortcuts are written once, the Mac way ("⌘⇧C"), and read here for display. The
 * handlers already accept either key (`Shell.tsx`).
 */

/** Whether this is an Apple system: the Mac, iPad or iPhone. */
export function isApple(platform: string = currentPlatform()): boolean {
  return /mac|iphone|ipad|ipod/i.test(platform);
}

function currentPlatform(): string {
  if (typeof navigator === "undefined") return "";
  const data = (navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData;
  return data?.platform || navigator.platform || navigator.userAgent || "";
}

const NAMES: Record<string, string> = { "⌘": "Ctrl", "⇧": "Shift", "⌥": "Alt", "⌃": "Ctrl", "↵": "Enter" };

/** A shortcut as this system writes it: "⌘⇧C" stays on Apple, and reads "Ctrl+Shift+C" elsewhere. */
export function keys(shortcut: string, apple: boolean = isApple()): string {
  if (apple) return shortcut;
  const parts: string[] = [];
  let rest = "";
  for (const ch of shortcut) {
    if (ch in NAMES) parts.push(NAMES[ch]);
    else rest += ch;
  }
  if (rest) parts.push(rest);
  return parts.join("+");
}

/** The modifier alone, for prose such as "⌘-click": ⌘ on Apple, Ctrl elsewhere. */
export const mod = (apple: boolean = isApple()) => (apple ? "⌘" : "Ctrl");
