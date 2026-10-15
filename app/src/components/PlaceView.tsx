import { useParams } from "@tanstack/react-router";
import { Icon } from "@/components/ui/icon";
import { Page } from "@/components/Page";
import { isPlace, placeLabel } from "@/components/Rail";

/** The places that aren't built yet, and any address that isn't a place. */
export function PlaceView() {
  const { place } = useParams({ from: "/$place" });
  const known = isPlace(place);
  return (
    <Page place={known ? place : "home"} inspectorLabel="Inspector">
      <div className="flex flex-1 flex-col items-center justify-center gap-2 p-6 text-center">
        <Icon name={known ? "construction" : "explore_off"} size={36} weight={300} className="text-muted-foreground" />
        <p className="text-sm font-medium">{known ? `${placeLabel(place)} isn't built yet` : "There's no place at this address"}</p>
        <p className="max-w-sm text-xs text-muted-foreground">
          {known ? "Home and Health read your workspace now. The other places arrive with their Stage 2 items." : "Pick a place in the sidebar."}
        </p>
      </div>
    </Page>
  );
}
