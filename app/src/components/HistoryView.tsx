// History (the brief's Y-22): each time you let an agent past a workspace gate, with your reason,
// newest first under a day heading, beside the one chosen (pushed on a phone and at medium width).
// The brief also merges runs and check runs into this list; that merge is not built yet, so the
// list says what it holds: your gate overrides.
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameInset, Badge, FieldRow, FieldRowAction, FieldRowValue, ListRow, SectionHeader, toast, useAppFrame } from "@unicron/ui";
import { useWhen } from "@/components/settings/region-prefs";
import type { Override } from "@/generated/Override";
import { IN_APP, openUrl, overridesQuery } from "@/lib/engine";
import { confirmWords, gateLabel, whoLine } from "@/lib/overrides";
import { two } from "@/places/checks/model";
import { DetailColumn, ListDetail, NothingChosen, useBlockInHead } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";

/** The day an override was made, as its heading reads ("Thu, Oct 29"). */
const dayOf = (iso: string) => (iso ? new Date(iso).toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" }) : "Undated");
/** The time in a row's leading column. */
const timeOf = (iso: string) => (iso ? new Date(iso).toLocaleTimeString("en-US", { hour: "2-digit", minute: "2-digit", hour12: false }) : "—");

export function HistoryView() {
  const { override } = useSearch({ from: "/history" });
  const navigate = useNavigate({ from: "/history" });
  const frame = useAppFrame();
  const q = useQuery(overridesQuery);
  const list = [...(q.data?.overrides ?? [])].sort((a, b) => (b.at ?? "").localeCompare(a.at ?? ""));
  const open = list.find((o) => o.id === override);
  const blockHere = useBlockInHead();
  const days = new Map<string, Override[]>();
  for (const o of list) days.set(dayOf(o.at), [...(days.get(dayOf(o.at)) ?? []), o]);
  const pick = (o: Override) => void navigate({ search: (prev) => ({ ...prev, override: o.id }), replace: frame.split });

  const listPart = (
    <>
      <PlaceHead overline={q.data ? `History // ${two(list.length)} overrides` : "History"} title="History" waiting={blockHere} />
      <AppFrameInset>
        <p className="pb-6 type-caption text-text-secondary">Each time you let an agent past a workspace gate, with your reason.</p>
      </AppFrameInset>
      <ListRead
        name="History"
        loadingLabel="Reading the history"
        read={q}
        empty={list.length === 0}
        emptyWords={{ title: "No overrides yet.", body: "When you let an agent past a gate, it is recorded here with your reason." }}
        failedTitle="Couldn't read the history"
      >
        <div className="flex flex-col gap-6 pb-8">
          {[...days].map(([day, rows]) => (
            <section key={day} aria-label={day} className="flex flex-col">
              <SectionHeader title={day} count={rows.length} inset />
              <ul className="flex flex-col">
                {rows.map((o) => (
                  <ListRow
                    key={o.id}
                    render={<li />}
                    index={timeOf(o.at)}
                    title={o.reason}
                    meta={[gateLabel(o.gate), `${two(o.items.length)} files`, o.device, o.surface].join(" // ")}
                    metaStyle="label"
                    status={o.verified ? "Signed" : undefined}
                    badge={o.verified ? undefined : <Badge tone="critical">Not verified</Badge>}
                    selected={frame.split && open?.id === o.id}
                    onClick={() => pick(o)}
                  />
                ))}
              </ul>
            </section>
          ))}
        </div>
      </ListRead>
    </>
  );

  return (
    <ListDetail
      label="History"
      thing="an override"
      list={listPart}
      detail={open ? <OverrideDetail key={open.id} o={open} /> : <AppFrameInset><NothingChosen section="History" thing="an override" /></AppFrameInset>}
      open={!!open}
      onBack={() => void navigate({ search: (prev) => ({ ...prev, override: undefined }) })}
    />
  );
}

/** One override: why, how you confirmed it, where, its commit, its signature, and what went in. */
function OverrideDetail({ o }: { o: Override }) {
  const when = useWhen();
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const url = o.commit?.url;
  return (
    <DetailColumn
      overline={["Override", o.gate, o.at ? when(o.at) : undefined].filter(Boolean).join(" // ")}
      title={`Let past the ${gateLabel(o.gate)}`}
      status={o.verified ? undefined : <Badge tone="critical">Not verified</Badge>}
      link={{ to: "/history", search: { override: o.id } }}
    >
      <div className="flex flex-col gap-8">
        <div className="flex flex-col">
          <FieldRow size="stacked" label="Why, in your words" description={o.reason_masked ? "An employer reference is masked, so the record itself passes the scan." : undefined}>
            <FieldRowValue truncate="wrap">{o.reason}</FieldRowValue>
          </FieldRow>
          <FieldRow size={size} label="How you confirmed it"><FieldRowValue truncate="wrap">{confirmWords(o)}</FieldRowValue></FieldRow>
          <FieldRow size={size} label="Where"><FieldRowValue truncate="wrap">{whoLine(o).replace(/ · /g, " // ")}</FieldRowValue></FieldRow>
          <FieldRow
            size={size}
            label="Commit"
            description={o.commit?.subject ?? undefined}
            action={url ? (
              <FieldRowAction href={url} onClick={(e: React.MouseEvent) => {
                if (!IN_APP) return;
                e.preventDefault();
                void openUrl(url).catch((err) => toast.error(String(err)));
              }}>Open</FieldRowAction>
            ) : undefined}
          >
            {o.commit ? o.commit.sha.slice(0, 12) : "Not committed yet"}
          </FieldRow>
          <FieldRow size={size} label="Signature" description={o.verified ? undefined : `${o.verify_note}. The checks don't count this line.`}>
            {o.verified ? "Signed" : "Not verified"}
          </FieldRow>
        </div>
        {o.items.length > 0 && (
          <section aria-labelledby="override-items" className="flex flex-col">
            <SectionHeader id="override-items" title="What went in" count={o.items.length} />
            <ul className="flex flex-col">
              {o.items.map((i, n) => (
                <ListRow key={`${i.path}-${n}`} render={<li />} title={<span className="font-mono break-all">{i.path}</span>} meta={i.rule} metaStyle="label" status={`+${i.count}`} />
              ))}
            </ul>
          </section>
        )}
      </div>
    </DetailColumn>
  );
}
