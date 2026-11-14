import { useEffect } from "react";
import { useRouter, useRouterState } from "@tanstack/react-router";
import { Badge, cn, IconButton } from "@unicron/ui";
import { placeLabel, placeOf, type Place } from "@/components/Rail";

/**
 * The bar across the top of a pane, or a toolbar row under the page header: one height everywhere
 * (Sean's UI review, 2026-10-18), so bars side by side, like the Library's three, read as one band.
 * 48px: a 32px control with 8px above and below. A bar of line tabs passes `items-stretch` and its
 * `TabsList` takes `size="fill"` (Unicron), so the labels center with the controls in the bars
 * beside it and the marker sits on the bar's border. A bar that may
 * wrap passes `h-auto min-h-12 flex-wrap py-1.5` and keeps the height while it fits on one line.
 */
export function PaneBar({ className, ...props }: React.ComponentProps<"div">) {
  return <div data-slot="pane-bar" className={cn("flex h-12 shrink-0 items-center gap-2 border-b px-3", className)} {...props} />;
}

/** Marks data the engine doesn't provide yet, so nothing sample passes for real. */
export function SampleTag() {
  return (
    <Badge variant="outline" title="Sample data: the engine doesn't provide this yet">
      Sample
    </Badge>
  );
}

/**
 * Each history entry's address, by its place in the history, so Back can say where it goes. A
 * selection replaces its entry, so Back skips it and lands on the page or section before. After a
 * reload the earlier entries are unknown, and Back says only "Back".
 */
const visited = new Map<number, string>();

/** Back to the previous page or section, if there is one (f-page-header). */
function useBack(): { label: string; go: () => void } | null {
  const router = useRouter();
  const at = useRouterState({ select: (s) => ({ index: s.location.state.__TSR_index ?? 0, path: s.location.pathname }) });
  useEffect(() => {
    visited.set(at.index, at.path);
  }, [at.index, at.path]);
  if (at.index <= 0) return null;
  const prev = visited.get(at.index - 1);
  const label = !prev ? "Back" : prev === at.path ? "Back to the previous section" : `Back to ${placeLabel(placeOf(prev))}`;
  return { label, go: () => router.history.back() };
}

/**
 * A page's heading (f-page-header): it stays in the content area, apart from the top bar, with a way
 * back to the previous page or section. `actions` sit at its end.
 */
export function PageHeader({ title, actions }: { title: React.ReactNode; actions?: React.ReactNode }) {
  const back = useBack();
  return (
    <header className={cn("flex h-12 shrink-0 items-center gap-2 border-b px-6", back && "pl-3")}>
      {back && <IconButton label={back.label} icon="arrow--left" onClick={back.go} />}
      <h1 className="type-section-title min-w-0 truncate">{title}</h1>
      <div className="flex-1" />
      {actions}
    </header>
  );
}

/**
 * One place: its main view, the grid's second column, under the top bar (TopBar). Its heading is
 * the page header. What you select opens in a DetailSheet (Sean's review, F1), not a standing column.
 */
export function Page({ place, title, actions, children }: { place: Place; title?: React.ReactNode; actions?: React.ReactNode; children: React.ReactNode }) {
  return (
    <main className="flex min-h-0 min-w-0 flex-col">
      <PageHeader title={title ?? placeLabel(place)} actions={actions} />
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">{children}</div>
    </main>
  );
}
