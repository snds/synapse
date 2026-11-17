// SY-21, Connect a source (Stage L L2.9; Figma `8:2675`): a dialog over the Sources list. Paste a
// link or a folder and see, before anything is connected, what it is and what it holds, and that
// it starts muted. The indexes Synapse reads sit below as a second way in; one already connected
// says so. "Connect, muted" saves one proposal that adds the source; nothing is written until it
// is applied.
import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AdaptiveDialog, Banner, Button, FieldRow, Icon, ListRow, SectionHeader, TextField, isIconName } from "@unicron/ui";
import { api } from "@/lib/engine";
import { errorText } from "@/lib/approvals";
import { INDEXES, connectedAt, everyWords, holdsWords, kindWords, type IndexPick, type SourceRow } from "@/lib/sources";
import type { SourceDetected } from "@/generated/SourceDetected";
import { usePropose } from "./queries";

/** Waits until typing stops before reading a location: a remote one is checked out to look. */
function useSettled(value: string, ms = 700): string {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setSettled(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return settled;
}

export function ConnectDialog({ rows, onClose }: { rows: SourceRow[]; onClose: () => void }) {
  const [location, setLocation] = useState("");
  const [kind, setKind] = useState<string | undefined>(undefined);
  const at = useSettled(location.trim());
  const detect = useQuery({
    queryKey: ["sources", "detect", at, kind],
    queryFn: () => api<SourceDetected>("sources_detect", { location: at, kind }),
    enabled: at.length > 2,
    staleTime: 60_000,
    retry: false,
  });
  const propose = usePropose();
  const d = at.length > 2 ? detect.data : undefined;
  const ready = !!d?.id && !detect.isFetching;
  const pick = (p: IndexPick) => {
    setKind(p.kind);
    if (p.location) setLocation(p.location);
  };

  return (
    <AdaptiveDialog
      open
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      size="compose"
      overline="Sources // connect"
      title="Connect a source"
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>Cancel</Button>
          <Button
            loading={propose.isPending}
            disabled={!ready}
            disabledReason={!ready ? (d?.error ?? "Paste a link or a folder first.") : undefined}
            onClick={() =>
              propose.mutate(
                { method: "sources_connect", params: { location: at, kind: d?.kind } },
                { onSuccess: () => onClose() },
              )
            }
          >
            Connect, muted
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <TextField
          label="Link or folder"
          value={location}
          onChange={(e) => {
            setLocation(e.target.value);
            setKind(undefined);
          }}
          placeholder="https://github.com/owner/repo, owner/repo or a folder"
          autoComplete="off"
          spellCheck={false}
          autoFocus
        />
        {detect.isFetching && <p className="type-caption text-text-secondary">Reading {at}…</p>}
        {detect.isError && <Banner tone="critical" size="compact" title="Couldn't read it" body={errorText(detect.error)} />}
        {d && !detect.isFetching && (
          <div className="flex flex-col">
            <FieldRow label="What it is">
              {kindWords(d.kind)}
              {d.listing ? ` · ${holdsWords(d.listing)}` : ""}
            </FieldRow>
            {d.error && <FieldRow label={d.id ? "Can't list it" : "Already here"}>{d.error}</FieldRow>}
            {d.listing && d.listing.notes.length > 0 && <FieldRow label="Left out">{d.listing.notes.join(" ")}</FieldRow>}
            {d.id && <FieldRow label="Licence">Checked for each item at the adopt gate</FieldRow>}
            {d.id && <FieldRow label="Starts as">{`Muted · ${everyWords("P1D")}`}</FieldRow>}
          </div>
        )}
        <SectionHeader title="Or pick from an index" count={INDEXES.length} level={3} />
        <ul className="grid grid-cols-1 gap-2 sm:grid-cols-2" aria-label="Indexes">
          {INDEXES.map((p) => {
            const here = connectedAt(rows, p);
            return (
              <ListRow
                key={p.id}
                render={<li />}
                leading={isIconName(p.icon) ? <Icon name={p.icon} /> : undefined}
                title={p.title}
                meta={here ? `${here.source.id} // connected${here.source.muted ? ", muted" : ""}` : p.meta}
                metaStyle="label"
                selected={kind === p.kind && (!p.location || location === p.location)}
                onClick={() => pick(p)}
              />
            );
          })}
        </ul>
      </div>
    </AdaptiveDialog>
  );
}
