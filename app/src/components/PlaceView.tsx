import { useParams } from "@tanstack/react-router";
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon } from "@unicron/ui";
import { Page } from "@/components/Page";
import { isPlace, placeLabel } from "@/components/Rail";

/** A place without a screen of its own, and any address that isn't a place. */
export function PlaceView() {
  const { place } = useParams({ from: "/$place" });
  const known = isPlace(place);
  return (
    <Page place={known ? place : "home"}>
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <Icon name={known ? "construction" : "explore_off"} />
          </EmptyMedia>
          <EmptyTitle>{known ? `${placeLabel(place)} isn't built yet` : "There's no place at this address"}</EmptyTitle>
          <EmptyDescription>{known ? "It arrives with a later item." : "Pick a place in the sidebar."}</EmptyDescription>
        </EmptyHeader>
      </Empty>
    </Page>
  );
}
