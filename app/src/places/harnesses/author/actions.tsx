// The catalog's ways into SY-44 (Stage L L4.6): the start behind "New harness" in its head, and
// "Edit" and "Retire" on an open harness. Each starts or saves through the service; nothing is written until
// a proposal is applied.
import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, ConfirmDialog, Field, FieldLabel, Input } from "@unicron/ui";
import { api, proposalsQuery } from "@/lib/engine";
import { canEdit, canRetire, type HarnessAuthoring } from "@/lib/harness-author";
import type { CatalogEntry } from "@/lib/harness-catalog";
import { useOpenPeek } from "@/shared/peek/open";

const words = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Starts a draft (a new harness, or an edit of one) and opens it: SY-40's "New harness" uses it with no harness. */
export function useStartDraft() {
  const navigate = useNavigate({ from: "/harnesses" });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const start = async (method: "harness_author_new" | "harness_author_edit", params: Record<string, unknown> = {}) => {
    setBusy(true);
    setError(null);
    try {
      const a = await api<HarnessAuthoring>(method, params);
      void navigate({ search: { draft: a.id } });
    } catch (e) {
      setError(words(e));
    } finally {
      setBusy(false);
    }
  };
  return { start, busy, error };
}

/** An open harness's Edit and Retire. Synapse's own is never offered either. */
export function HarnessActions({ e }: { e: CatalogEntry }) {
  const { start, busy, error } = useStartDraft();
  const queries = useQueryClient();
  const openPeek = useOpenPeek();
  const [asking, setAsking] = useState(false);
  const [reason, setReason] = useState("");
  const [failed, setFailed] = useState<string | null>(null);
  const edit = canEdit(e);
  const retire = canRetire(e);
  if (!edit && !retire) return null;
  return (
    <>
      {edit && (
        <Button variant="secondary" loading={busy} onClick={() => void start("harness_author_edit", { harness: e.id })}>
          Edit
        </Button>
      )}
      {retire && (
        <Button variant="ghost-destructive" onClick={() => setAsking(true)}>
          Retire
        </Button>
      )}
      {error && <p className="type-caption text-text-secondary">{error}</p>}
      <ConfirmDialog
        open={asking}
        onOpenChange={(o) => {
          setAsking(o);
          if (!o) setFailed(null);
        }}
        overline={e.id}
        title={`Retire ${e.title}?`}
        description="It moves to the archive with a line saying why. Nothing moves until you apply the proposal."
        confirmLabel="Retire"
        tone="destructive"
        confirmDisabled={reason.trim().length < 5}
        disabledReason="Say why it goes."
        error={failed ?? undefined}
        onConfirm={async () => {
          try {
            const r = await api<{ proposal: string }>("harness_retire", { harness: e.id, reason: reason.trim() });
            setReason("");
            void queries.invalidateQueries({ queryKey: proposalsQuery.queryKey });
            openPeek("proposal", r.proposal);
          } catch (err) {
            setFailed(`Nothing was proposed: ${words(err)}`);
            throw err;
          }
        }}
      >
        <Field>
          <FieldLabel htmlFor="retire-why">Why it goes</FieldLabel>
          <Input id="retire-why" value={reason} placeholder="Specs are reviewed by the design harness now" onChange={(ev) => setReason(ev.target.value)} />
        </Field>
      </ConfirmDialog>
    </>
  );
}
