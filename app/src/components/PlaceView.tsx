import { useParams } from "@tanstack/react-router";
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, type IconName } from "@unicron/ui";
import { Page } from "@/components/Page";
import { isPlace, placeLabel, type Place } from "@/components/Rail";

/** What each place still to come will do (Stage 3), so its page says more than "not built". */
const COMING: Partial<Record<Place, { icon: IconName; what: string }>> = {
  merge: {
    icon: "input",
    what: "Bring another workspace, or parts of one (skills, knowledge, a project), into this one. Each file is placed by the routing map; identical files are skipped, a clash asks you (keeping yours by default), links are rewritten and batons split, and it all arrives as one proposal to review, applied whole, with undo. An agent, when connected, only adds judgment, such as spotting two skills that mean the same thing (D99).",
  },
  import: {
    icon: "download",
    what: "Turn an existing workspace into a new one beside it: a read-only snapshot, an inventory, a scan, then a plan to review. The original is never written (journey 3).",
  },
  create: {
    icon: "add_circle",
    what: "A guided setup for a new workspace: your devices and apps, personas, domains and how deep you are in each, then a plan to review and a score (journey 4).",
  },
};

/** The places that aren't built yet, and any address that isn't a place. */
export function PlaceView() {
  const { place } = useParams({ from: "/$place" });
  const known = isPlace(place);
  const coming = known ? COMING[place] : undefined;
  return (
    <Page place={known ? place : "home"}>
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <Icon name={coming?.icon ?? (known ? "construction" : "explore_off")} />
          </EmptyMedia>
          <EmptyTitle>{coming ? `${placeLabel(place as Place)} comes with Stage 3` : known ? `${placeLabel(place)} isn't built yet` : "There's no place at this address"}</EmptyTitle>
          <EmptyDescription>
            {coming ? coming.what : known ? "It arrives with a later Stage 2 item." : "Pick a place in the sidebar."}
          </EmptyDescription>
        </EmptyHeader>
      </Empty>
    </Page>
  );
}
