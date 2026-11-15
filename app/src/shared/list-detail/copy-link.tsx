// Copy link (D107; the briefs' Y-03): the app link to an item, and its web form when the item is
// a file on GitHub. Both go on the clipboard, labelled. Every detail and every peek has it in its
// overflow menu, and ⌘⇧C presses the one of what is on screen.
import { useCallback } from "react";
import { useQuery } from "@tanstack/react-query";
import { useRouterState } from "@tanstack/react-router";
import { toast } from "@unicron/ui";
import { webBaseQuery } from "@/lib/engine";
import { appLink, linkText, webLink } from "@/lib/links";

/** What copying a link says when it fails, here and in the shell (i-vqa-clipboard). */
export const COPY_FAILED = "Couldn't copy the link. Your system blocked the clipboard.";

export type LinkTo = {
  /** The item's own address. Left out, the address on screen is the item's. */
  to?: string;
  search?: Record<string, unknown>;
  /** The file the item is about, for the web form. None for an item that stays on the device. */
  webPath?: string;
  anchor?: string;
};

/** Copies the link to an item: the app form, and the web form when it has one. */
export function useCopyItemLink({ to, search, webPath, anchor }: LinkTo): () => void {
  const location = useRouterState({ select: (s) => s.location });
  const base = useQuery({ ...webBaseQuery, enabled: !!webPath });
  return useCallback(() => {
    void (async () => {
      try {
        const app = appLink(to ?? location.pathname, search ?? (location.search as Record<string, unknown>));
        const web = webPath ? webLink(base.data, webPath, anchor ? { anchor } : undefined) : undefined;
        await navigator.clipboard.writeText(linkText(app, web));
        toast("Link copied");
      } catch {
        // Plain words, not the raw error (i-vqa-clipboard).
        toast.error(COPY_FAILED);
      }
    })();
  }, [to, search, webPath, anchor, location, base.data]);
}

/**
 * What ⌘⇧C presses (the shell looks for `data-copy-link="primary"`): the copy of the item on
 * screen. It draws nothing; the visible way is "Copy link" in the item's overflow menu. `primary`
 * is false for an item that something lies over (a detail under a peek), so one item answers.
 */
export function CopyLinkKey({ copy, primary = true }: { copy: () => void; primary?: boolean }) {
  return <button type="button" hidden tabIndex={-1} aria-hidden data-copy-link={primary ? "primary" : undefined} onClick={copy} />;
}
