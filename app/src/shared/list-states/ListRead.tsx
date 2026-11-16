// A list's states, drawn (the briefs' 4.0, "Lists"; cross-app decisions 9; States / 04 Loading):
// Skeleton rows while it is first read, EmptyState `{NAME} // 000` when it holds nothing, and a
// failed read either as a critical Banner over the last good list or as EmptyState tone critical.
// Each place gives its read, its name and what its empty list says; the rules are in state.ts.
import type { ReactNode } from "react";
import { AppFrameInset, Banner, Button, EmptyState, Skeleton } from "@unicron/ui";
import { SKELETON_ROWS, emptyOverline, errorWords, failedOverline, listState } from "./state";

/** The part of a react-query result a list's states read. */
export type ListReadQuery = {
  isPending: boolean;
  isError: boolean;
  error: unknown;
  data?: unknown;
  refetch: () => unknown;
};

/** What an empty list says (the briefs' 5.4): a title, one line, at most one action. */
export type EmptyWords = {
  title: string;
  body?: ReactNode;
  actionLabel?: string;
  onAction?: () => void;
  /** Default `{NAME} // 000`. A filtered list that matches nothing says the same. */
  overline?: string;
};

/**
 * Skeleton rows standing in for a list while it is read, under the real head. A generic beat
 * (Unicron's Skeleton), never the agent's working motion; still under reduced motion.
 */
export function LoadingRows({ label, rows = SKELETON_ROWS }: { label: string; rows?: number }) {
  return (
    <AppFrameInset>
      <div role="status" aria-busy aria-label={label} className="flex flex-col">
        {Array.from({ length: rows }, (_, i) => (
          <Skeleton key={i} variant="row" />
        ))}
      </div>
    </AppFrameInset>
  );
}

/** The one way to fix a failed read: read it again. A working button keeps its label. */
function TryAgain({ read }: { read: ListReadQuery }) {
  return (
    <Button variant="ghost" size="sm" onClick={() => void read.refetch()}>
      Try again
    </Button>
  );
}

export type ListReadProps = {
  /** The place's name as its overline writes it: `Checks`. */
  name: string;
  /** What the skeleton is called for a screen reader: "Reading the workspace". */
  loadingLabel: string;
  read: ListReadQuery;
  /** The held answer lists nothing for this view, chip and filter. */
  empty: boolean;
  emptyWords: EmptyWords;
  /** What failed, in a few words: "Couldn't read the workspace". The service's own words follow it. */
  failedTitle: string;
  /** The list, drawn only when there is one to show (held, or kept under a failed read). */
  children: ReactNode;
};

/** A list in whichever state its read is in. Put it under the place's real head. */
export function ListRead({ name, loadingLabel, read, empty, emptyWords, failedTitle, children }: ListReadProps) {
  const state = listState({ pending: read.isPending, failed: read.isError, held: read.data !== undefined, empty });
  const words = errorWords(read.error);
  if (state === "loading") return <LoadingRows label={loadingLabel} />;
  if (state === "failed")
    return (
      <AppFrameInset>
        <EmptyState tone="critical" overline={failedOverline(name)} title={`${failedTitle}.`} body={words || undefined} actionLabel="Try again" onAction={() => void read.refetch()} />
      </AppFrameInset>
    );
  const nothing = (
    <AppFrameInset>
      <EmptyState overline={emptyWords.overline ?? emptyOverline(name)} title={emptyWords.title} body={emptyWords.body} actionLabel={emptyWords.actionLabel} onAction={emptyWords.onAction} />
    </AppFrameInset>
  );
  if (state === "failed-kept")
    return (
      <>
        <AppFrameInset>
          <Banner tone="critical" title={failedTitle} body={words || undefined} action={<TryAgain read={read} />} />
        </AppFrameInset>
        {empty ? nothing : children}
      </>
    );
  return state === "empty" ? nothing : <>{children}</>;
}
