// A view like the Figma frames' (SY-P3 to SY-P7), for `npm run dev` at `/?demo` only: it lets the
// screens be checked against their designs without a desktop, a relay or a passkey. Never in a build.
import type { View } from "../phone/view.ts";

export function demoView(now = Math.floor(Date.now() / 1000)): View {
  const m = (min: number) => now - min * 60;
  const hub = (device: string, name: string) => ({
    device, name, n: 1, cursor: 0, told: 0, at: now, heard: Date.now() - 120_000, gap: false,
    sessions: [], asks: [], devices: [], events: [],
  });
  const voyager = {
    ...hub("d-voyager", "Voyager-2"),
    sessions: [
      { id: "cc-1", surface: "claude-code", title: "Tighten figma-use triggers", project: "26-synapse", state: "active", paused: false, claimed: ["skills/figma-use/SKILL.md", "skills/figma-use/refs.md", "skills/design/SKILL.md"], started: m(13), ended: null },
    ],
    asks: [
      {
        id: "pa-1", nonce: "x", kind: "approval", title: "Change the figma-use skill",
        summary: "Makes the figma-use skill also load when you say “in figma” or “component set”, and load design-foundations first. One file: 2 lines added, 1 removed.",
        diff: "--- a/skills/design/figma-use/SKILL.md\n+++ b/skills/design/figma-use/SKILL.md\n@@ -1,4 +1,5 @@\n name: figma-use\n-triggers: [figma]\n+triggers: [figma, in figma, component set]\n+prerequisites: [design-foundations]\n tier: spoke\n",
        session: "cc-1", app: "Claude Code", project: "26-synapse", asked: m(3), deadline: m(-14), state: "waiting",
      },
      { id: "join-d-pc", nonce: "y", kind: "undo-join", title: "Windows PC joined", summary: "Not you? Undo it until 18:20.", device: "d-pc", asked: m(60 * 15), deadline: m(-60 * 9), state: "waiting" },
    ],
    devices: [
      { device: "d-voyager", name: "Voyager-2", scope: "full" as const, this: true, seen_at: m(2) },
      { device: "d-work", name: "Work MBP", scope: "full" as const, this: false, seen_at: m(40) },
      { device: "d-pc", name: "Windows PC", scope: "full" as const, this: false, seen_at: m(58) },
      { device: "p-me", name: "iPhone", scope: "phone" as const, this: false, seen_at: m(0) },
    ],
    events: [
      { device: "d-voyager", seq: 7, at: m(15), time: "", repo: "", kind: "paused", family: "claim", session: "Codex", what: "Both claimed figma-use. Claude Code scored higher." },
    ],
  };
  const work = {
    ...hub("d-work", "Work MBP"),
    sessions: [
      { id: "cx-2", surface: "codex", title: "Fix sync retry in sy-hub", project: "26-synapse", state: "active", paused: true, claimed: [], started: m(50), ended: null },
      { id: "cc-3", surface: "claude-code", title: "Draft release notes", project: "26-synapse", state: "active", paused: false, claimed: [], started: m(6), ended: null },
      { id: "cc-4", surface: "claude-code", title: "Tidy the baton", project: "workspace", state: "ended", paused: false, claimed: [], started: m(200), ended: m(120) },
    ],
  };
  const pc = {
    ...hub("d-pc", "Windows PC"),
    sessions: [{ id: "cu-5", surface: "cursor", title: "Token audit, Theme Studies", project: "unicron", state: "active", paused: false, claimed: [], started: m(41), ended: null }],
  };
  return {
    me: { device: "p-me", key: "p-me-0000" },
    trusted: {},
    hubs: { [voyager.device]: voyager, [work.device]: work, [pc.device]: pc },
    sent: 0,
    pending: {},
  };
}
