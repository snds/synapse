// What Checks' buttons do (the briefs' Y-07). Three kinds of action start here: the app drafts
// mechanical fixes at once (free, one change to review), an agent's fix opens today's cost check
// first (Y-08 rebuilds that), and an issue is copied as a prompt for any agent.
import { useEffect, useRef, useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { toast } from "@unicron/ui";
import { AgentFix, useReview } from "@/components/Remedies";
import { api, type FixScope, type SavedProposal } from "@/lib/engine";
import { counted } from "@/lib/remedy";

/**
 * Drafts the mechanical fixes of `checks` as one change to review (`draft_fixes`). Free and at
 * once: nothing is written until the change is approved, so there is no cost check.
 */
export function useDraftFixes() {
  const queries = useQueryClient();
  const review = useReview();
  return useMutation({
    mutationFn: (checks: string[]) => api<{ proposal: SavedProposal | null; fixed: number; left: { why: string }[] }>("draft_fixes", { checks }),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      if (r.proposal) {
        const id = r.proposal.id;
        toast(`Drafted ${counted(r.fixed, "fix", "fixes")}`, { action: { label: "Review", onClick: () => review(id) } });
      } else {
        toast(r.left[0]?.why ? `Nothing to draft: ${r.left[0].why}` : "Nothing new to draft: the fixes are already waiting for review");
      }
    },
    onError: (e) => toast.error(`Nothing was written: ${e instanceof Error ? e.message : String(e)}`),
  });
}

/**
 * The cost check before a fix with an agent, opened from a button of this place. The check
 * itself is still today's (`AgentFix` in Remedies: what it covers, what changes, the likely cost,
 * then Start); it brings its own button, which stays out of sight here and is pressed for it.
 * `slot` goes anywhere in the tree; `open` opens the check. While a run is going there is nothing
 * to open, as before.
 */
export function useCostCheck(scope: FixScope) {
  const box = useRef<HTMLSpanElement>(null);
  const from = useRef<HTMLElement | null>(null);
  const [watching, setWatching] = useState(false);
  // The check's own button is out of sight, so when its dialog closes, focus comes back to the button that was pressed.
  useEffect(() => {
    if (!watching) return;
    const t = window.setInterval(() => {
      if (document.querySelector("[role=dialog]")) return;
      window.clearInterval(t);
      setWatching(false);
      if (document.activeElement === document.body && from.current?.isConnected) from.current.focus();
    }, 250);
    return () => window.clearInterval(t);
  }, [watching]);
  return {
    slot: (
      <span hidden ref={box}>
        <AgentFix scope={scope} />
      </span>
    ),
    open: () => {
      from.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      box.current?.querySelector("button")?.click();
      setWatching(true);
    },
  };
}

/**
 * An issue as a prompt for any agent (D194), on the clipboard. The button that pressed it shows
 * "Copied" for two seconds and no toast is raised (cross-app decisions 1); a failure is said
 * beside it.
 */
export function useCopyPrompt() {
  const [copied, setCopied] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const put = (words: () => Promise<string>) =>
    void (async () => {
      try {
        await navigator.clipboard.writeText(await words());
        setFailed(null);
        setCopied(true);
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => setCopied(false), 2000);
      } catch (e) {
        setFailed(`Couldn't copy the request: ${e instanceof Error ? e.message : String(e)}`);
      }
    })();
  return {
    copied,
    failed,
    /** One issue, with how to hand its fix back (`issue_prompt`). */
    copy: (id: string) => put(async () => (await api<{ prompt: string }>("issue_prompt", { id })).prompt),
    /** Words already written. */
    copyText: (text: string) => put(async () => text),
  };
}
