import { AppFrameColumn, Button, Icon, cn, useAppFrame } from "@unicron/ui";
import { PlaceHead } from "@/shared/PlaceHead";
import { ADDRESS, PLACES, hrefTo, placeLabel, type Place } from "@/shell/nav";

/**
 * The bar across the top of a pane, or a toolbar row under the page head: one height everywhere
 * (Sean's UI review, 2026-10-18), so bars side by side, like the Library's three, read as one band.
 * 48px: a control with space above and below. A bar of line tabs passes `items-stretch` and its
 * `TabsList` takes `size="fill"` (Unicron), so the labels center with the controls in the bars
 * beside it and the marker sits on the bar's border. A bar that may
 * wrap passes `h-auto min-h-12 flex-wrap py-1.5` and keeps the height while it fits on one line.
 */
export function PaneBar({ className, ...props }: React.ComponentProps<"div">) {
  return <div data-slot="pane-bar" className={cn("flex h-12 shrink-0 items-center gap-2 border-b px-3", className)} {...props} />;
}

/**
 * Marked sample data on each page until 2026-11. The mark is now one badge after the status
 * line's breadcrumb (src/shell/StatusLine.tsx; the briefs' Y-04), on every screen, so this draws
 * nothing. It stays so the screens that still place it keep building until each is rebuilt.
 */
export function SampleTag() {
  return null;
}

/** The places that are views of one place, each a link to the others' addresses (Knowledge: List and Graph). */
const VIEW_NAME: Partial<Record<Place, string>> = { library: "List", graph: "Graph" };
function views(place: Place): React.ReactNode {
  const items = PLACES.flatMap((g) => g.items);
  const root = items.find((i) => i.id === place)?.under ?? place;
  const family = items.filter((i) => i.id === root || i.under === root);
  if (family.length < 2) return undefined;
  return family.filter((i) => i.id !== place).map((i) => (
    <Button key={i.id} variant="secondary" nativeButton={false} render={<a href={hrefTo(ADDRESS[i.id])} />}>
      <Icon name={i.icon} /> {VIEW_NAME[i.id] ?? i.label}
    </Button>
  ));
}

/**
 * A page's heading: the place's head (shared/PlaceHead), with the needs-you block under it when
 * something waits. `actions` sit at its end. The way back is the status line's breadcrumb.
 */
export function PageHeader({ title, actions }: { title: React.ReactNode; actions?: React.ReactNode }) {
  return <PlaceHead title={typeof title === "string" ? title : ""} actions={actions} />;
}

/**
 * One place, as the screens built before the 2026-11 redesign draw it: the place's head, then
 * the page's own content, which scrolls under it. A screen rebuilt for the redesign uses the
 * frame's columns and `PlaceHead` directly instead. What you select opens in a DetailSheet.
 */
export function Page({ place, title, actions, children }: { place: Place; title?: React.ReactNode; actions?: React.ReactNode; children: React.ReactNode }) {
  const root = PLACES.flatMap((g) => g.items).find((i) => i.id === place)?.under ?? place;
  const others = views(place);
  const frame = useAppFrame();
  return (
    <AppFrameColumn>
      {/* On a phone the frame's column is the scroller, so the chrome follows the scroll (the head
          collapses, the tab bar shrinks); on a desktop the head stays and the content scrolls under it. */}
      <div className={frame.phone ? "flex min-h-full flex-col" : "flex h-full min-h-0 flex-col"}>
        <PageHeader
          // A view of a place is headed by the place: Graph reads Knowledge, and the breadcrumb says Graph.
          title={title ?? placeLabel(root)}
          actions={others || actions ? <>{others}{actions}</> : undefined}
        />
        <div className={frame.phone ? "flex flex-1 flex-col" : "flex min-h-0 flex-1 flex-col overflow-y-auto"}>{children}</div>
      </div>
    </AppFrameColumn>
  );
}
