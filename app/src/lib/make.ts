// One scaffold for new projects, skills and daily notes: the service plans it from the workspace's
// own templates, and it is made at once, with Undo.
import { useQueryClient } from "@tanstack/react-query";
import { toast } from "@unicron/ui";
import { api, type SavedProposal } from "@/lib/engine";

export type NewThing =
  | { kind: "project"; title: string; summary: string; triggers: string[] }
  | { kind: "skill"; name: string; tier: string; hub: string | null; description: string; triggers: string[] }
  | { kind: "daily" };

type Planned = { path: string | null; proposal: SavedProposal | null; asks: string[] };

/** The words a field's own refusal starts with, and the rest: `name: Give the project a name.` */
export type Refusal = { field: string | null; words: string };
export function refusal(e: unknown): Refusal {
  const text = e instanceof Error ? e.message : String(e);
  const m = text.match(/^(?:Error: )?(name|hub|triggers): (.*)$/s);
  return m ? { field: m[1], words: m[2] } : { field: null, words: text };
}

/** Comma-separated words, as a list. */
export const words = (text: string) => text.split(",").map((t) => t.trim()).filter(Boolean);

/**
 * Makes one, and says so with Undo. Answers its path, or what the template still asks the person.
 * A note that's already there is only answered, never written over.
 */
export function useMake() {
  const queries = useQueryClient();
  return async (thing: NewThing, said: string, answers: Record<string, string> = {}): Promise<{ path: string } | { asks: string[] }> => {
    const planned = await api<Planned>("scaffold", { ...thing, answers });
    if (planned.path === null) return { asks: planned.asks };
    const { proposal } = planned;
    if (proposal) {
      await api("apply", { id: proposal.id });
      await queries.invalidateQueries();
      toast.success(said, {
        action: {
          label: "Undo",
          onClick: () => void api("undo", { id: proposal.id }).then(() => queries.invalidateQueries(), (e) => toast.error(refusal(e).words)),
        },
      });
    }
    return { path: planned.path };
  };
}
