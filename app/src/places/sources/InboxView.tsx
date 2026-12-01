// SY-25, the listener's inbox (Stage L L2.9; Figma `8:12115`): what changed in the sources you
// watch, read like mail: the list beside the open entry. A muted source reaches no agent, so this
// is how its changes reach you. The open entry shows the facts (the source, the commits, each
// changed item), then one yellow block with what you can do, then the file. "Adopt…" goes through
// the adopt gate (SY-26), never straight in; an adopted item's waiting update opens its proposal.
// Opening an entry marks it read (kept in the listener's state, never the workspace).
import { useEffect } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Button, CodeBlock, FieldRow, FilterChip, FilterChipGroup, ListRow, NeedsYou, SectionHeader,
} from "@unicron/ui";
import { api } from "@/lib/engine";
import { openAdoptGate } from "@/lib/adopt";
import {
  changeWords, commitsWords, entryTags, entryTitle, gateWords, inboxCounts, inboxShows, type InboxChange, type InboxEntry, type InboxShow,
} from "@/lib/sources";
import { ClockTime } from "@/shared/ClockTime";
import { ListRead } from "@/shared/list-states";
import { useOpenPeek } from "@/shared/peek/open";
import { SourcesHead } from "./SourcesHead";
import { inboxQuery, itemFileQuery } from "./queries";

const SHOW_WORDS: Record<InboxShow, string> = { muted: "From muted sources", adopted: "Adopted items" };

/** The change the open entry leads with: an adopted item's first, else the first. */
const leadOf = (e: InboxEntry): InboxChange | undefined => e.changes.find((c) => c.adopted) ?? e.changes[0];

function FilePreview({ source, c }: { source: string; c: InboxChange }) {
  const f = useQuery({ ...itemFileQuery(source, c.path), enabled: c.how !== "removed" });
  if (c.how === "removed") return null;
  if (f.isPending) return <p className="type-caption text-text-secondary">Reading {c.path}…</p>;
  if (f.isError || !f.data) return <p className="type-caption text-text-secondary">{`${c.path}: list the source again to see its text.`}</p>;
  return (
    <div className="max-h-96 overflow-auto">
      <CodeBlock code={f.data.text} label={`${c.how === "added" ? "New" : "Now"} // ${f.data.path}`} wrap />
    </div>
  );
}

function OpenEntry({ e }: { e: InboxEntry }) {
  const openPeek = useOpenPeek();
  const queries = useQueryClient();
  const lead = leadOf(e);
  const read = useMutation({
    mutationFn: () => api("sources_inbox_read", { ids: [e.id] }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: ["sources"] }),
  });
  // Opening an entry reads it.
  const { mutate } = read;
  useEffect(() => {
    if (!e.read) mutate();
  }, [e.id, e.read, mutate]);
  const action = !lead ? undefined
    : lead.proposal ? <Button variant="default" onClick={() => openPeek("proposal", lead.proposal!)}>Review the update</Button>
    : lead.how !== "removed" ? <Button variant="default" onClick={() => openAdoptGate({ source: e.source, item: lead.path })}>Adopt…</Button>
    : undefined;
  const body = !lead ? "Nothing changed." : (gateWords(lead) ?? (lead.adopted ? "You adopted this item. Your copy stays as it is until you apply an update." : `${changeWords(lead)} in ${e.source}.`));

  return (
    <section aria-labelledby="inbox-open" className="flex flex-col gap-6">
      <div className="flex flex-col">
        <SectionHeader id="inbox-open" title="What changed" level={2} />
        <FieldRow label="Source">{`${e.source}${e.muted ? " · muted" : ""}`}</FieldRow>
        <FieldRow label="Commits">{commitsWords(e)}</FieldRow>
        <FieldRow label="When"><ClockTime at={e.at} /></FieldRow>
        {e.changes.map((c) => (
          <FieldRow key={c.path} label={c.how === "added" ? "New item" : c.how === "removed" ? "Removed" : "Changed"}>
            {`${c.path} · ${c.kind}${c.adopted ? " · adopted" : ""}`}
          </FieldRow>
        ))}
      </div>
      {lead && <NeedsYou look="card" title={`Needs you // ${lead.proposal ? "an update to review" : lead.how === "removed" ? "removed upstream" : "adopt or leave it"}`} body={body} action={action} announce={false} />}
      {lead && <FilePreview source={e.source} c={lead} />}
    </section>
  );
}

export function InboxView() {
  const search = useSearch({ from: "/sources" });
  const navigate = useNavigate({ from: "/sources" });
  const q = useQuery(inboxQuery);
  const entries = q.data?.entries ?? [];
  const shown = entries.filter((e) => inboxShows(e, search.inbox));
  const counts = inboxCounts(entries);
  const open = shown.find((e) => e.id === search.entry) ?? shown[0];

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-6 pb-16">
        <SourcesHead overline="Sources // listener" title="Listener inbox" meta="What changed in the sources you watch." waiting={false} />
        <ListRead name="Inbox" loadingLabel="Reading the inbox" read={q} empty={entries.length === 0} emptyWords={{ title: "Nothing new." }} failedTitle="Couldn't read the inbox">
          <AppFrameInset>
            <div className="flex flex-col gap-6">
              <FilterChipGroup
                label="Show"
                scroll
                value={search.inbox ?? "all"}
                onValueChange={(v) => void navigate({ search: (prev) => ({ ...prev, inbox: v === "all" ? undefined : (v as InboxShow), entry: undefined }), replace: true })}
              >
                <FilterChip value="all" count={counts.all}>All</FilterChip>
                {(Object.keys(SHOW_WORDS) as InboxShow[]).map((s) => <FilterChip key={s} value={s} count={counts[s]}>{SHOW_WORDS[s]}</FilterChip>)}
              </FilterChipGroup>
              <div className="grid grid-cols-1 gap-8 xl:grid-cols-[minmax(0,26rem)_minmax(0,1fr)]">
                <ul className="flex flex-col" aria-label="Inbox, newest first">
                  {shown.map((e) => (
                    <ListRow
                      key={e.id}
                      render={<li />}
                      layout="message"
                      selected={e === open}
                      unread={!e.read}
                      sender={e.source}
                      time={<ClockTime at={e.at} />}
                      subject={entryTitle(e)}
                      preview={entryTags(e).join(" · ") || undefined}
                      tag={e.muted ? <Badge tone="neutral">Muted</Badge> : undefined}
                      onClick={() => void navigate({ search: (prev) => ({ ...prev, entry: e.id }), replace: true })}
                    />
                  ))}
                </ul>
                {open && <OpenEntry key={open.id} e={open} />}
              </div>
            </div>
          </AppFrameInset>
        </ListRead>
      </div>
    </AppFrameColumn>
  );
}
