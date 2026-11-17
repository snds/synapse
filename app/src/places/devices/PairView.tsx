// Pair a phone (SY-73; Figma "Synapse — Stage L designs", page 07 Devices and sync, frame 8:15179).
// Three steps side by side, so the whole path shows before it starts: scan the code (or type it),
// check the words, then what the phone can and can't do. The engine is sy-hub's `pair`, through
// the service's `pair_*` methods; the code and its secrets never leave the service.
//
// Unicron parts: PlaceHead, Steps, QrCode, FieldRow, Button, Banner. The drawn QR Block (G10) and
// Safety Phrase (G11) aren't in Unicron's code library yet: here the QR is Unicron's QrCode with
// its line under it, and the words are four stacked Field Rows in the lead type.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AppFrameColumn, AppFrameInset, Banner, Button, FieldRow, FieldRowAction, QrCode, Step, Steps, TextField, toast } from "@unicron/ui";
import { useEffect, useState } from "react";
import brand from "@brand/brand.json";
import type { PairState } from "@/generated/PairState";
import { api } from "@/lib/engine";
import { pairingGoesAhead, secondApproval } from "@/lib/pwmanagers";
import { PlaceHead } from "@/shared/PlaceHead";
import { canWords, cantWords, mmss, stepOf } from "./pair-words";

const STATE = ["pair_state"] as const;

export function PairView() {
  const qc = useQueryClient();
  const state = useQuery({ queryKey: STATE, queryFn: () => api<PairState | null>("pair_state"), refetchInterval: 1000 });
  const set = (s: PairState | null) => qc.setQueryData(STATE, s);
  const start = useMutation({ mutationFn: () => api<PairState>("pair_start", {}), onSuccess: set });
  // A device on the fallback sign-in page shows a code; its link, scanned or pasted here, is answered
  // like a pairing (L5.16, `pair_answer`), and the words follow.
  const [pasted, setPasted] = useState("");
  const answer = useMutation({ mutationFn: (link: string) => api<PairState>("pair_answer", { link }), onSuccess: set });
  // "Matches" asks Lockdown's second approval first, when Lockdown gives one (L5.17): its no, or no
  // answer, is a no here too. Without Lockdown, the person's own approval is enough.
  const confirm = useMutation({
    mutationFn: async (matches: boolean) => {
      if (matches && s) {
        const a = await secondApproval({ workspace: brand.name, device: s.joining ?? "a new device", kind: s.scope ?? "phone", phrase: (s.words ?? []).join(" ") });
        if (!pairingGoesAhead(a)) {
          toast.warning("Lockdown said no. Nothing was shared.");
          return api<PairState>("pair_confirm", { matches: false });
        }
      }
      return api<PairState>("pair_confirm", { matches });
    },
    onSuccess: set,
  });
  const undo = useMutation({
    mutationFn: (device: string) => api<{ epoch: number }>("pair_undo", { device }),
    onSuccess: () => {
      toast.success("Pairing undone. The phone's key no longer works.");
      void api("pair_cancel").then(() => set(null));
    },
  });
  // A code is made on arrival, and again when the last one ran out.
  const s = state.data;
  useEffect(() => {
    if (state.isSuccess && !s && !start.isPending && !start.isError) start.mutate();
  }, [state.isSuccess, s, start]);

  const step = stepOf(s ?? null);
  const err = (start.error ?? confirm.error ?? undo.error ?? answer.error) as Error | null;
  const paired = s?.stage === "paired";

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
      <PlaceHead overline="07 // Devices // Pair" title="Pair a phone" below={<p className="type-body text-text-secondary">Pair your iPhone to see live sessions and approve requests.</p>} />
      <AppFrameInset>
        {err && <div className="pb-6"><Banner tone="critical" title={err.message} /></div>}
        <div className="grid grid-cols-1 gap-8 lg:grid-cols-[1fr_416px_1fr]">
          <section aria-label="Scan the code" className="flex flex-col gap-4">
            <Steps><Step index="01" title="Scan the code" status={step > 0 ? "done" : "current"} statusLabel={null} /></Steps>
            {s?.link ? (
              <div className="flex w-fit flex-col items-center gap-3 border bg-surface-raised p-4">
                <QrCode value={s.link} label="QR code to pair a phone with this Mac" size={225} />
                <p className="type-overline text-text-label">{`Single use // expires in ${mmss(s.seconds_left)}`}</p>
              </div>
            ) : (
              <div className="flex flex-col gap-3">
                <p className="type-body text-text-secondary">{step > 0 ? "Scanned. The code works no more." : s?.stage === "expired" ? "The code expired." : "Making a code…"}</p>
                {(s?.stage === "expired" || s?.stage === "declined" || s?.stage === "cancelled") && (
                  <div><Button variant="secondary" loading={start.isPending} onClick={() => start.mutate()}>New code</Button></div>
                )}
              </div>
            )}
            <p className="type-body text-text-body">Open the camera on your iPhone and point it at the code. It works once and expires in 2 minutes.</p>
            {s?.code && <p className="type-caption text-text-secondary">{`No camera? Type ${s.code} on the phone.`}</p>}
            <form
              className="flex flex-col gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                if (pasted.trim()) answer.mutate(pasted.trim());
              }}
            >
              <TextField label="Or paste a sign-in link" value={pasted} onChange={(e) => setPasted(e.target.value)} placeholder="From the other device's sign-in page" />
              <div><Button type="submit" variant="secondary" disabled={!pasted.trim()} loading={answer.isPending}>Answer it</Button></div>
            </form>
          </section>

          <section aria-label="Check the words" className="flex flex-col gap-4">
            <Steps><Step index="02" title="Check the words" status={step > 1 ? "done" : step === 1 ? "current" : "upcoming"} statusLabel={null} /></Steps>
            <div className="flex flex-col gap-2">
              <p className="type-overline text-text-label">Check both screens show the same words</p>
              <div className="grid grid-cols-4 gap-2">
                {(s?.words ?? ["", "", "", ""]).map((w, i) => (
                  <FieldRow key={i} size="stacked" label={String(i + 1).padStart(2, "0")}><span className="type-lead text-text-body">{w || "—"}</span></FieldRow>
                ))}
              </div>
            </div>
            <p className="type-body text-text-body">Your iPhone shows four words. If they are the same as these, choose Matches. If they differ, someone else may be trying to pair: choose Don't match and nothing is shared.</p>
            <div className="flex gap-2">
              <Button disabled={s?.stage !== "words"} loading={confirm.isPending && confirm.variables} onClick={() => confirm.mutate(true)}>Matches</Button>
              <Button variant="outline" disabled={s?.stage !== "words"} loading={confirm.isPending && !confirm.variables} onClick={() => confirm.mutate(false)}>Don't match</Button>
            </div>
          </section>

          <section aria-label="Your phone is paired" className="flex flex-col gap-3">
            <Steps><Step index="03" title="Your phone is paired" status={paired ? "done" : "upcoming"} statusLabel={null} /></Steps>
            <div className="flex flex-col">
              <FieldRow
                size="stacked"
                label="Device"
                action={paired && s?.device ? <FieldRowAction loading={undo.isPending} onClick={() => undo.mutate(s.device!)}>Undo</FieldRowAction> : undefined}
              >
                {paired ? `${s?.joining ?? "iPhone"} · added to your devices` : s?.stage === "declined" ? "Not paired. Nothing was shared." : "—"}
              </FieldRow>
              <FieldRow size="stacked" label="It can">{canWords(s?.scope ?? "phone")}</FieldRow>
              <FieldRow size="stacked" label="It can't">{cantWords(s?.scope ?? "phone")}</FieldRow>
              <FieldRow size="stacked" label="Next on the phone">Add to Home Screen, then save a passkey</FieldRow>
            </div>
            <p className="type-caption text-text-secondary">You can undo this for 24 hours.</p>
          </section>
        </div>
      </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
