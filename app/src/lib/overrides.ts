import type { Override } from "@/generated/Override";

/** What each gate is, in plain words. */
export function gateLabel(gate: string): string {
  if (gate === "H25") return "employer-substance check";
  if (gate === "GATE") return "pre-push hold";
  return "gate";
}

/** Device · surface · session: where an override was made. */
export function whoLine(o: Pick<Override, "device" | "surface" | "session">): string {
  return [o.device, o.surface, o.session ? `session ${o.session}` : null].filter(Boolean).join(" · ");
}

/** How Sean confirmed an override, from its ledger line. Lines from before that was recorded say how it began. */
export function confirmWords(o: Pick<Override, "confirm" | "mode" | "via">): string {
  switch (o.confirm) {
    case "code":
      return "You typed the confirm code in chat.";
    case "host-prompt":
      return o.mode ? `You allowed it in the app's prompt (the session was in ${o.mode} mode).` : "You allowed it in the app's prompt.";
    case "terminal":
      return "You authorised it in a terminal.";
    default:
      return o.via === "terminal" ? "You authorised it in a terminal." : "You asked for it in chat. This record predates noting how it was confirmed.";
  }
}
