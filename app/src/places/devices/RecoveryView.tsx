// Recovery kit (SY-74; Figma "Synapse — Stage L designs", page 07 Devices and sync, frame 8:15859).
// It opens on the gap: the needs-you block asks for a copy apart from the devices (paper or a
// file) until there is one. Then the kit, with its words behind the unlock, and a separate red
// action to make a new kit; beside it, where each copy is. The engine is sy-hub's `kit`, through
// the service's `recovery_*` methods. The printable page is made here and opened by the service in
// the system browser; it is never uploaded (D259).
//
// Unicron parts: PlaceHead, NeedsYou, SectionHeader, ArtifactCard, Button, Table, Badge,
// FieldRow, ConfirmDialog, and QR Code's encoder for the printed page. "Save to 1Password" and
// "Save to Bitwarden" are L5.17's hand-offs (`@/lib/pwmanagers`): the shell hands the kit from the
// service straight to `op` or `bw`, so the page never holds it there. A button works when its
// manager is installed; a locked one says so when clicked.
import brand from "@brand/brand.json";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AppFrameColumn, AppFrameInset, ArtifactCard, Badge, Banner, Button, ConfirmDialog, FieldRow, NeedsYou, SectionHeader,
  Table, TableBody, TableCell, TableHead, TableHeader, TableRow, encodeQrModules, qrPath, toast,
} from "@unicron/ui";
import { useState } from "react";
import type { KitPlace } from "@/generated/KitPlace";
import type { KitStatus } from "@/generated/KitStatus";
import { api } from "@/lib/engine";
import { canSave, manager, managerName, pw, type PwManager } from "@/lib/pwmanagers";
import { PlaceHead } from "@/shared/PlaceHead";
import { useWorkspaceList } from "@/shell/workspaces";
import { kitPage, madeDay } from "./kit-page";

const STATE = ["recovery_state"] as const;

type Words = { words: string[]; link: string; relay: string | null; relay_workspace: string | null; fleet: string };

/** The rows of the copies table, in the drawn order. */
const ROWS: { place: KitPlace; label: string }[] = [
  { place: "lockdown", label: "Lockdown, your password manager" },
  { place: "paper", label: "Printed on paper" },
  { place: "file", label: "File on a USB drive or in a safe place" },
  { place: "one-password", label: "1Password" },
  { place: "bitwarden", label: "Bitwarden" },
];

/** The QR code as SVG markup for the printed page, from Unicron's encoder. */
function qrSvg(value: string): string {
  const rows = encodeQrModules(value, "M");
  const quiet = 4;
  const n = rows.length + quiet * 2;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${n} ${n}" shape-rendering="crispEdges"><rect width="${n}" height="${n}" fill="#fff"/><path d="${qrPath(rows, quiet)}" fill="#000"/></svg>`;
}

export function RecoveryView() {
  const qc = useQueryClient();
  const { name: workspace } = useWorkspaceList();
  const state = useQuery({ queryKey: STATE, queryFn: () => api<KitStatus>("recovery_state"), refetchInterval: 5000 });
  const refresh = () => void qc.invalidateQueries({ queryKey: STATE });
  const [words, setWords] = useState<string[] | null>(null);
  const [renew, setRenew] = useState(false);

  const page = async () => {
    const w = await api<Words>("recovery_words");
    return kitPage({
      app: brand.name,
      workspace: workspace || "Your workspace",
      words: w.words,
      link: w.link,
      qrSvg: qrSvg(w.link),
      relay: w.relay,
      relayWorkspace: w.relay_workspace,
      made: madeDay(state.data?.at ?? null),
    });
  };
  const make = useMutation({
    mutationFn: () => api<{ retired: string | null }>("recovery_make"),
    onSuccess: (r) => {
      setWords(null);
      setRenew(false);
      toast.success(r.retired ? "New kit made. The old kit no longer works." : "Recovery kit made.");
      refresh();
    },
  });
  const print = useMutation({ mutationFn: async () => api("recovery_print", { html: await page() }), onSuccess: refresh });
  const save = useMutation({
    mutationFn: async () => api<{ path: string }>("recovery_save", { html: await page() }),
    onSuccess: (r) => {
      toast.success(`Saved to ${r.path}`);
      refresh();
    },
  });
  // The managers on this computer: looked up once when the screen opens, read-only.
  const managers = useQuery({ queryKey: ["pw_managers"], queryFn: () => pw.managers(), staleTime: 60_000 });
  const keep = useMutation({
    mutationFn: (m: PwManager) => pw.save(m, workspace || ""),
    onSuccess: (_s, m) => {
      toast.success(`Saved to ${managerName(m)}.`);
      refresh();
    },
  });
  const show = useMutation({
    mutationFn: () => api<Words>("recovery_words"),
    onSuccess: (w) => setWords(w.words),
  });

  const s = state.data;
  const copies = new Map((s?.copies ?? []).map((c) => [c.place, c.at]));
  const inLockdown = copies.has("lockdown");
  const rows = ROWS.filter((r) => r.place === "lockdown" || r.place === "paper" || r.place === "file" || copies.has(r.place));
  const err = (state.error ?? make.error ?? print.error ?? save.error ?? show.error ?? keep.error) as Error | null;
  const here = Boolean(s?.here);

  const block = !s ? null : !s.made ? (
    <NeedsYou look="card"
      title="Needs you // No recovery kit yet"
      body="Make a kit, then print it or save the file somewhere safe."
      action={<Button variant="default" loading={make.isPending} onClick={() => make.mutate()}>Make the kit</Button>}
    />
  ) : s.needs_copy && here ? (
    <NeedsYou look="card"
      title="Needs you // No copy off your devices yet"
      body={
        inLockdown
          ? "Your kit is saved in Lockdown, but nothing is printed or stored apart from your devices. Print it or save the file somewhere safe."
          : "Nothing is printed or stored apart from your devices. Print it or save the file somewhere safe."
      }
      action={<Button variant="default" loading={print.isPending} onClick={() => print.mutate()}>Print the kit</Button>}
      secondaryAction={<Button variant="secondary" loading={save.isPending} onClick={() => save.mutate()}>Save as file</Button>}
    />
  ) : null;

  return (
    <AppFrameColumn>
      <div className="flex flex-col pb-16">
        <PlaceHead
          overline="07 // Devices // Recovery kit"
          title="Recovery kit"
          waiting={false}
          below={<p className="type-body text-text-secondary">Your recovery kit and where its copies are kept.</p>}
        />
        <AppFrameInset>
          <div className="flex flex-col gap-8">
            {err && <Banner tone="critical" title={err.message} />}
            {block}
            {s?.made && (
              <div className="grid grid-cols-1 gap-8 lg:grid-cols-[420px_1fr]">
                <section aria-label="Your kit" className="flex flex-col gap-3">
                  <SectionHeader title="Your kit" />
                  <ArtifactCard
                    title={`${brand.name} recovery kit · ${workspace || "workspace"}`}
                    meta={`QR code + 24 words // Made ${madeDay(s.at)}`}
                    disabled={!here}
                    onClick={() => print.mutate()}
                  />
                  <p className="type-body text-text-body">{here ? "Anyone who has it can get into your workspace." : "This desktop doesn't hold the kit."}</p>
                  {here && (
                    <div className="flex">
                      {words ? (
                        <Button variant="outline" onClick={() => setWords(null)}>Hide the words</Button>
                      ) : (
                        <Button variant="outline" loading={show.isPending} onClick={() => show.mutate()}>Show the 24 words · Touch ID</Button>
                      )}
                    </div>
                  )}
                  {words && (
                    <div className="grid grid-cols-4 gap-x-2" aria-label="The 24 words">
                      {words.map((w, i) => (
                        <FieldRow key={i} size="stacked" label={String(i + 1).padStart(2, "0")}>
                          <span className="type-ui text-text-body">{w}</span>
                        </FieldRow>
                      ))}
                    </div>
                  )}
                  <div className="flex flex-col gap-3 pt-3">
                    <SectionHeader title="Make a new kit" />
                    <p className="type-body text-text-body">Makes a new QR code and 24 words. Every copy of the old kit stops working.</p>
                    <div className="flex">
                      <ConfirmDialog
                        open={renew}
                        onOpenChange={setRenew}
                        trigger={<Button variant="destructive">Make a new kit</Button>}
                        title="Make a new kit?"
                        description="Every copy of the old kit stops working, on paper, in files and in password managers."
                        confirmLabel="Make a new kit"
                        tone="destructive"
                        onConfirm={() => make.mutateAsync()}
                        error={make.error ? (make.error as Error).message : undefined}
                      />
                    </div>
                  </div>
                </section>

                <div className="flex min-w-0 flex-col gap-8">
                  <section aria-label="Where your copies are" className="flex flex-col">
                    <SectionHeader title="Where your copies are" count={rows.length} />
                    <Table label="Where your copies are">
                      <TableHeader>
                        <TableRow>
                          <TableHead>Copy</TableHead>
                          <TableHead>Made</TableHead>
                          <TableHead>State</TableHead>
                        </TableRow>
                      </TableHeader>
                      <TableBody>
                        {rows.map((r) => {
                          const at = copies.get(r.place);
                          return (
                            <TableRow key={r.place}>
                              <TableCell>{r.label}</TableCell>
                              <TableCell>{at ? madeDay(at) : "Not yet"}</TableCell>
                              <TableCell>{at ? <Badge tone="live">Saved</Badge> : <Badge>Missing</Badge>}</TableCell>
                            </TableRow>
                          );
                        })}
                      </TableBody>
                    </Table>
                  </section>
                  <section aria-label="Keep a copy in another password manager" className="flex flex-col gap-3">
                    <SectionHeader title="Keep a copy in another password manager" />
                    <p className="type-body text-text-body">1Password, Bitwarden and Vaultwarden can keep a copy too.</p>
                    <div className="flex gap-2">
                      {(["one-password", "bitwarden"] as const).map((m) => (
                        <Button
                          key={m}
                          variant="outline"
                          disabled={!here || !canSave(manager(managers.data, m)) || (keep.isPending && keep.variables !== m)}
                          loading={keep.isPending && keep.variables === m}
                          onClick={() => keep.mutate(m)}
                        >
                          Save to {managerName(m)}
                        </Button>
                      ))}
                    </div>
                  </section>
                </div>
              </div>
            )}
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
