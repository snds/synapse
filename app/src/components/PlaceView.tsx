import { Link, useParams } from "@tanstack/react-router";
import { AppFrameColumn, Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyState, EmptyTitle, Icon } from "@unicron/ui";
import { Page } from "@/components/Page";
import { isPlace, placeLabel } from "@/components/Rail";
import { PlaceHead } from "@/shared/PlaceHead";

/** A place without a screen of its own, and any address that isn't a place. */
export function PlaceView() {
  const { place } = useParams({ from: "/$place" });
  if (!isPlace(place)) return <NotFound />;
  return (
    <Page place={place}>
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <Icon name="construction" />
          </EmptyMedia>
          <EmptyTitle>{`${placeLabel(place)} isn't built yet`}</EmptyTitle>
          <EmptyDescription>It arrives with a later item.</EmptyDescription>
        </EmptyHeader>
      </Empty>
    </Page>
  );
}

/**
 * The address with no place (Y-35): its own head, no nav item or tab current (the shell finds
 * none for it), and a way out that reads the same at every width.
 */
function NotFound() {
  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8">
        <PlaceHead title="Not found" overline="Not found" plain waiting={false} />
        <EmptyState
          title="There's no place at this address."
          body="The link may be old, or the place moved."
          action={<Button variant="secondary" render={<Link to="/" />} nativeButton={false}>Open Overview</Button>}
        />
      </div>
    </AppFrameColumn>
  );
}
