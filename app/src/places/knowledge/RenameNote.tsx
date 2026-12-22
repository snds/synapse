import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { AdaptiveDialog, Button, TextField, toast } from "@unicron/ui";
import { Diff } from "@/components/Diff";
import { type SavedProposal, api, parseDiff } from "@/lib/engine";

type Plan = { proposal: SavedProposal; links: number; files: number };

/** Everything a move can change on screen. */
const TOUCHED = ["overview", "projects", "skills", "history", "files", "file", "backlinks", "graph", "proposals"];

/** What the move does to links, in one line. */
export const linkWords = ({ links, files }: { links: number; files: number }) =>
  links === 0 ? "No link needs changing." : `${links} ${links === 1 ? "link" : "links"} in ${files} ${files === 1 ? "file" : "files"} will follow it.`;

/**
 * Renames or moves a note with every link to it. The new path first, then the diff of every file it touches, then
 * Accept, with Undo. Closing before Accept leaves nothing behind.
 */
export function RenameNote({ path, onOpenChange, onMoved }: { path: string; onOpenChange: (open: boolean) => void; onMoved: (path: string) => void }) {
  const queries = useQueryClient();
  const [to, setTo] = useState(path);
  const [plan, setPlan] = useState<Plan | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const same = to.trim() === "" || to.trim() === path;

  const drop = () => {
    if (plan) void api("dismiss", { id: plan.proposal.id }).catch(() => undefined);
    setPlan(null);
  };
  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      setError(String(e).replace(/^Error: /, ""));
    } finally {
      setBusy(false);
    }
  };
  const refresh = () => {
    for (const key of TOUCHED) void queries.invalidateQueries({ queryKey: [key] });
  };
  const review = () => run(async () => setPlan(await api<Plan>("rename", { path, to: to.trim() })));
  const accept = (p: Plan) =>
    run(async () => {
      await api("apply", { id: p.proposal.id });
      refresh();
      onOpenChange(false);
      onMoved(to.trim());
      toast.success(`Moved to ${to.trim()}`, {
        action: {
          label: "Undo",
          onClick: () =>
            void api("undo", { id: p.proposal.id }).then(
              () => {
                refresh();
                onMoved(path);
              },
              (e) => toast.error(String(e)),
            ),
        },
      });
    });

  return (
    <AdaptiveDialog
      open
      onOpenChange={(open) => {
        if (open) return;
        drop();
        onOpenChange(false);
      }}
      title="Rename or move"
      description={plan ? linkWords(plan) : "Links to it follow."}
      closeOnOutsideClick={!plan}
      footer={
        plan ? (
          <>
            <Button variant="secondary" disabled={busy} onClick={drop}>Back</Button>
            <Button loading={busy} onClick={() => void accept(plan)}>Accept</Button>
          </>
        ) : (
          <Button loading={busy} disabled={same} onClick={() => void review()}>See diff</Button>
        )
      }
    >
      {plan ? (
        <Diff lines={parseDiff(plan.proposal.diff ?? "")} />
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (!same && !busy) void review();
          }}
        >
          <TextField label="Path" value={to} autoFocus spellCheck={false} error={error || undefined} onChange={(e) => setTo(e.target.value)} />
        </form>
      )}
      {plan && error && <p role="alert" className="type-body text-danger-text">{error}</p>}
    </AdaptiveDialog>
  );
}
