// Findings (SY-50, Stage L item L7.2, D267): what the scheduled lint found, by area, each with its
// fix. The live findings come first, because they block or mislead an agent today; the digest's
// follow, grouped by area, with the safe ones ticked for one batch fix in the head. The side
// column answers "is it getting better?" and holds the one switch seasoned users want: everything
// live.
import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrameColumn, AppFrameInset, Button, Checkbox, ListRow, Metric, SectionHeader, ToggleRow, useAppFrame } from "@unicron/ui";
import type { Finding } from "@/generated/Finding";
import { useRemedyContext } from "@/components/Remedies";
import { usePref } from "@/components/settings/store";
import { ANY_SCOPE } from "@/lib/prefs";
import { ListRead } from "@/shared/list-states";
import { useDraftFixes } from "../actions";
import { ChecksHead } from "../ChecksView";
import { count3 } from "../model";
import { actionOf, areaWord, byArea, checksOf, isSafe, metaOf, quietWords, scheduleWords, trendWords } from "./model";
import { ALL_LIVE, findingsQuery } from "./queries";

/** One finding as a row: its words, where it is, live or digest, and its own fix. */
function FindingRow({ f, automatic, ticked, onTick }: { f: Finding; automatic: string[]; ticked?: boolean; onTick?: (on: boolean) => void }) {
  const navigate = useNavigate();
  const draft = useDraftFixes();
  const action = actionOf(f, automatic);
  const run = () => (action.kind === "draft" ? draft.mutate([f.check]) : void navigate({ to: "/health", search: { check: f.check } }));
  return (
    <ListRow
      render={<li />}
      leading={onTick ? <Checkbox aria-label={`Include in the batch fix: ${f.summary}`} checked={!!ticked} onCheckedChange={(v: boolean) => onTick(v)} /> : undefined}
      title={f.summary}
      meta={metaOf(f)}
      status={f.live ? "Live" : "Digest"}
      tone={f.live ? "live" : "neutral"}
      detail={f.ask ? "Only the project's owner can settle this: it goes to the project's asks." : undefined}
      action={
        <Button variant="ghost" size="sm" aria-label={`${action.label}: ${f.summary}`} loading={action.kind === "draft" && draft.isPending} onClick={run}>
          {action.label}
        </Button>
      }
    />
  );
}

export function FindingsView() {
  const frame = useAppFrame();
  const navigate = useNavigate();
  const q = useQuery(findingsQuery);
  const { hints } = useRemedyContext();
  const automatic = useMemo(() => hints.automatic ?? [], [hints.automatic]);
  const draft = useDraftFixes();
  const everything = usePref<boolean>(ALL_LIVE, false, ANY_SCOPE);
  // The safe ones start ticked; a person may untick any of them.
  const [unticked, setUnticked] = useState<ReadonlySet<string>>(new Set());
  const v = q.data;
  const safe = (v?.digest ?? []).filter((f) => isSafe(f, automatic));
  const ticked = safe.filter((f) => !unticked.has(f.key));
  const tick = (key: string, on: boolean) =>
    setUnticked((prev) => {
      const next = new Set(prev);
      if (on) next.delete(key);
      else next.add(key);
      return next;
    });
  const trend = v ? trendWords(v.open, v.open_last_digest) : undefined;
  const quiet = v ? quietWords(v.quiet) : undefined;

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <ChecksHead
          waiting
          overline="Checks"
          title="Findings"
          sub="Today's findings, by area, each with its fix."
          actions={
            ticked.length > 0 ? (
              <Button loading={draft.isPending} onClick={() => draft.mutate(checksOf(ticked))}>
                Fix {count3(ticked.length)} selected
              </Button>
            ) : (
              // The weekly digest opens from here: it has no tab of its own (the approved redesign's four views).
              <Button variant="secondary" onClick={() => void navigate({ to: "/health", search: { tab: "digest" } })}>
                Weekly digest
              </Button>
            )
          }
        />
        <AppFrameInset>
          <div className={frame.layout === "expanded" ? "grid grid-cols-[minmax(0,1fr)_--spacing(80)] gap-10" : "flex flex-col gap-8"}>
            <div className="flex min-w-0 flex-col gap-8">
              <ListRead
                name="Findings"
                loadingLabel="Reading the findings"
                read={q}
                empty={!!v && v.live.length === 0 && v.digest.length === 0}
                emptyWords={{ title: "Nothing found.", body: v ? scheduleWords(v) : undefined }}
                failedTitle="Couldn't read the findings"
              >
                {v && v.live.length > 0 && (
                  <section className="flex flex-col gap-3">
                    <SectionHeader title="Live · blocks or misleads agents" count={v.live.length} />
                    <ul aria-label="Live findings" className="flex flex-col">
                      {v.live.map((f) => <FindingRow key={f.key} f={f} automatic={automatic} />)}
                    </ul>
                  </section>
                )}
                {v && v.digest.length > 0 && (
                  <section className="flex flex-col gap-3">
                    <SectionHeader title="Digest · by area" count={v.digest.length} />
                    {byArea(v.digest).map((g) => (
                      <ul key={g.area} aria-label={`${areaWord(g.area)}: digest findings`} className="flex flex-col">
                        {g.findings.map((f) => (
                          <FindingRow
                            key={f.key}
                            f={f}
                            automatic={automatic}
                            ticked={!unticked.has(f.key)}
                            onTick={isSafe(f, automatic) ? (on) => tick(f.key, on) : undefined}
                          />
                        ))}
                      </ul>
                    ))}
                  </section>
                )}
              </ListRead>
            </div>
            {v && (
              <aside aria-label="Trend this week" className="flex flex-col gap-6">
                <SectionHeader title="Trend · this week" />
                <Metric label="Open findings" value={v.open.toLocaleString()} delta={trend} />
                <Metric label="Reached you live" value={v.reached_live.toLocaleString()} delta="Each blocks or misleads agents" />
                <ToggleRow
                  label="Send everything live"
                  description={
                    everything.value
                      ? "On: every finding arrives at once."
                      : "Off: only what blocks or misleads agents arrives at once. The rest waits for the weekly digest."
                  }
                  checked={!!everything.value}
                  onCheckedChange={(on: boolean) => everything.set(on ? true : undefined)}
                />
                <p className="type-body text-text-secondary">{scheduleWords(v)}</p>
                {quiet && <p className="type-caption text-text-label">{quiet}</p>}
              </aside>
            )}
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
