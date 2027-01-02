// The weekly digest (SY-55, Stage L item L7.2, D267): whether the workspace got better this week,
// in two minutes. One plain sentence, four numbers that back it up, then what changed. The one
// decision left sits in the needs-you block, with earlier digests under it so the trend can be checked.
// It reads like a short report, because the digest is the main channel for what isn't urgent.
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrameColumn, AppFrameInset, Button, ListRow, Metric, NeedsYou, SectionHeader, useAppFrame } from "@unicron/ui";
import type { Digest } from "@/generated/Digest";
import { ListRead } from "@/shared/list-states";
import { useNeedsYou } from "@/shared/hooks";
import { blockShows } from "@/shared/needs-you";
import { hrefTo } from "@/shell/nav";
import { ChecksHead } from "../ChecksView";
import { changedOf, digestId, headline, trendWords, unlisted, weekWords } from "./model";
import { digestQuery } from "./queries";

const counted = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString()} ${n === 1 ? one : many}`;

export function DigestView({ digest }: { digest?: string }) {
  const frame = useAppFrame();
  const q = useQuery(digestQuery);
  const navigate = useNavigate();
  // The shell shows its own block here only for an agent's call; then that is the one needs-you shape.
  const shell = useNeedsYou();
  const v = q.data;
  const issued = v?.digests ?? [];
  // The digest an address names, else the latest issued one, else the week so far.
  const named = digest ? issued.find((d) => digestId(d) === digest) : undefined;
  const shown: Digest | undefined = named ?? issued[0] ?? v?.week;
  const sofar = !!shown && !shown.issued;
  const title = shown ? `Weekly digest, ${weekWords(shown.from, shown.to)}` : "Weekly digest";
  const earlier = issued.filter((d) => d !== shown);
  const rows = shown ? changedOf(shown) : [];
  const more = shown ? unlisted(shown) : 0;
  const waiting = shown?.waiting ?? 0;
  const block = !blockShows(shell.first, false) && waiting > 0;

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <ChecksHead waiting view="findings" overline="Checks" title={title} sub={sofar ? "The week so far. The first digest goes out at the end of it." : "What the week found and changed."} />
        <AppFrameInset>
          <ListRead name="Digest" loadingLabel="Reading the digest" read={q} empty={false} emptyWords={{ title: "No digest yet." }} failedTitle="Couldn't read the digest">
            {shown && (
              <div className={frame.layout === "expanded" ? "grid grid-cols-[minmax(0,1fr)_--spacing(80)] gap-10" : "flex flex-col gap-8"}>
                <div className="flex min-w-0 flex-col gap-8">
                  <p className="type-body-strong max-w-[60ch]">{headline(shown)}</p>
                  <div className="grid grid-cols-2 gap-6 md:grid-cols-4">
                    <Metric label="Findings" value={shown.open.toLocaleString()} delta={trendWords(shown.open, shown.open_before) ?? "First digest"} />
                    <Metric label="New" value={shown.new_count.toLocaleString()} delta={`${shown.live.toLocaleString()} reached you live`} />
                    <Metric label="Cleared" value={shown.cleared_count.toLocaleString()} delta="Fixed or gone" />
                    <Metric label="Fixes waiting" value={waiting.toLocaleString()} delta="For your review" />
                  </div>
                  <section className="flex flex-col gap-3">
                    <SectionHeader title="What changed" count={rows.length + more} />
                    {rows.length === 0 ? (
                      <p className="type-body text-text-secondary">Nothing changed this week.</p>
                    ) : (
                      <ol aria-label="What changed" className="flex flex-col">
                        {rows.map((r, i) => (
                          <ListRow key={r.key} render={<li />} index={String(i + 1).padStart(2, "0")} title={r.title} meta={r.meta} status={r.status} tone={r.live && r.status === "New" ? "live" : "neutral"} />
                        ))}
                      </ol>
                    )}
                    {more > 0 && <p className="type-caption text-text-label">And {counted(more, "more change")} the digest doesn't list.</p>}
                  </section>
                </div>
                <aside aria-label="Your decision and earlier digests" className="flex flex-col gap-6">
                  {block && (
                    <NeedsYou look="card"
                      title={`Needs you · ${counted(waiting, "fix", "fixes")}`}
                      body={`${counted(waiting, "fix waits", "fixes wait")} for your review.`}
                      action={
                        <Button variant="default" nativeButton={false} render={<a href={hrefTo("/health", { tab: "fixes" })} />}>
                          Review all {waiting}
                        </Button>
                      }
                    />
                  )}
                  {earlier.length > 0 && (
                    <section className="flex flex-col gap-3">
                      <SectionHeader title="Earlier digests" />
                      <ul aria-label="Earlier digests" className="flex flex-col">
                        {earlier.map((d) => (
                          <ListRow
                            key={d.from}
                            render={<li />}
                            size="compact"
                            title={weekWords(d.from, d.to)}
                            meta={counted(d.open, "finding")}
                            onClick={() => void navigate({ to: "/health", search: { tab: "digest", digest: digestId(d) } })}
                          />
                        ))}
                      </ul>
                    </section>
                  )}
                  {named && (
                    <Button variant="ghost" size="sm" onClick={() => void navigate({ to: "/health", search: { tab: "digest" } })}>
                      Back to the latest digest
                    </Button>
                  )}
                </aside>
              </div>
            )}
          </ListRead>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
