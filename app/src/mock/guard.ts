import type { GuardAsk, GuardClient, GuardView } from "../lib/guard.ts";
import { noteCall } from "./cases.ts";

/**
 * The destructive-tool guard in a plain browser (L1.6, SY-05): ten seconds after the page opens
 * (after "Ask first" has come and gone),
 * an agent asks to archive three items, so the dialog can be tried. Answering clears it; after two
 * minutes it runs out, as the real one does. Each answer is noted for `syDev.calls()` as
 * `guard_answer`.
 */
export function sampleGuard(after = 10000, wait = 120): GuardClient {
  let view: GuardView = { reach: "ready", reason: null, version: 0, waiting: [] };
  const handlers = new Set<(v: GuardView) => void>();
  const set = (waiting: GuardAsk[]) => {
    view = { ...view, version: view.version + 1, waiting };
    for (const h of handlers) h(view);
  };
  if (typeof window !== "undefined") {
    setTimeout(() => {
      const removes = ["03-skills/gdrive-bootstrap/SKILL.md", "06-context/side-chat-inbox.bak", "09-tools/drive-mount-probe.py"];
      set([{
        n: 1, tool: "propose_retire", agent: "claude-code", title: "Retire 3 items",
        why: "Replaced by the git bootstrap; nothing calls them.", removes, creates: removes.map((r) => `_archive/${r}`),
        plan: "a".repeat(64), refused_in: wait,
      }]);
      setTimeout(() => set(view.waiting.filter((w) => w.n !== 1)), wait * 1000);
    }, after);
  }
  return {
    view: async () => view,
    answer: async (n) => {
      noteCall("guard_answer");
      const was = view.waiting.some((w) => w.n === n);
      if (was) set(view.waiting.filter((w) => w.n !== n));
      return was;
    },
    onView: async (h) => {
      handlers.add(h);
      return () => handlers.delete(h);
    },
  };
}
