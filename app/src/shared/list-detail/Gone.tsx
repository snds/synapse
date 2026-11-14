import { Banner, Button } from "@unicron/ui";

/** What a link shows when its item is no longer there (the briefs' Y-03, "Arriving on a link"). */
export function Gone({ onBack, backLabel = "Back to list" }: { onBack: () => void; backLabel?: string }) {
  return <Banner tone="info" title="That item isn't here any more." action={<Button variant="ghost" size="sm" onClick={onBack}>{backLabel}</Button>} />;
}
