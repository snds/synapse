import type { IconName } from "@unicron/ui";
import type { Override } from "@/generated/Override";

/** What each gate is, in plain words. */
export function gateLabel(gate: string): string {
  if (gate === "H25") return "employer-substance check";
  if (gate === "GATE") return "pre-push hold";
  return "gate";
}

/** Device · surface · session, the way the History sheet states who made an override. */
export function whoLine(o: Pick<Override, "device" | "surface" | "session" | "via">): string {
  const how = o.via === "terminal" ? "typed in a terminal" : "typed in chat, allowed in the app";
  return [o.device, o.surface, o.session ? `session ${o.session}` : null, how].filter(Boolean).join(" · ");
}

/** A device receipt's result as words, an icon and a tone. */
export function eventWords(result: string): { label: string; icon: IconName; tone: string } {
  switch (result) {
    case "override-applied":
      return { label: "Override recorded", icon: "verified", tone: "text-success-text" };
    case "override":
      return { label: "Push released by an override", icon: "upload", tone: "text-success-text" };
    case "bypass":
      return { label: "Push released in a terminal", icon: "terminal", tone: "text-warning-text" };
    case "refused":
    case "bypass-refused":
      return { label: "Override refused", icon: "block", tone: "text-danger-text" };
    default:
      return { label: result, icon: "info", tone: "text-muted-foreground" };
  }
}
