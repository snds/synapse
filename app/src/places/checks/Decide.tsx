// A decision, made where it's found (Sean, 2026-11-07: "An issue that needs a decision must let you
// make it in the app"): the issue's question and its choices, then the change to review. The engine
// asks and answers (`sy_check::decide`); nothing is written until the change is approved.
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AdaptiveDialog, Button, Command, CommandDialog, CommandEmpty, CommandInput, CommandItem, CommandList, RadioGroup, RadioRow, Skeleton,
} from "@unicron/ui";
import { useReview } from "@/components/Remedies";
import type { DecisionQuestion } from "@/generated/DecisionQuestion";
import { api, filesQuery, type SavedProposal } from "@/lib/engine";
import { top } from "@/lib/palette";

const NOTE = "note:";
const words = (e: unknown) => String(e).replace(/^Error: /, "");

/** Any note of the workspace, found by its path. */
function NotePicker({ onPick, onClose }: { onPick: (path: string) => void; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const files = useQuery(filesQuery);
  const q = query.trim();
  const notes = (files.data ?? []).filter((f) => f.path.endsWith(".md"));
  const shown = q ? top(notes, q, (f) => [f.path], 20).map((r) => r.item) : notes.slice(0, 20);
  return (
    <CommandDialog open onOpenChange={(open) => !open && onClose()} title="Pick a note" description="Search the workspace's notes">
      <Command shouldFilter={false} loop>
        <CommandInput value={query} onValueChange={setQuery} placeholder="Search notes" />
        <CommandList>
          <CommandEmpty>No note matches.</CommandEmpty>
          {shown.map((f) => (
            <CommandItem key={f.path} value={f.path} onSelect={() => onPick(f.path)}>
              <span className="min-w-0 break-words">{f.path}</span>
            </CommandItem>
          ))}
        </CommandList>
      </Command>
    </CommandDialog>
  );
}

function DecideDialog({ id, onClose }: { id: string; onClose: () => void }) {
  const queries = useQueryClient();
  const review = useReview();
  const asked = useQuery({ queryKey: ["issue_question", id], queryFn: () => api<DecisionQuestion | null>("issue_question", { id }), gcTime: 0 });
  const [choice, setChoice] = useState("");
  const [note, setNote] = useState("");
  const [picking, setPicking] = useState(false);
  const q = asked.data;
  const make = useMutation({
    mutationFn: () => api<{ proposal: SavedProposal }>("issue_decide", { id, choice }),
    onSuccess: ({ proposal }) => {
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      onClose();
      review(proposal.id);
    },
  });
  // One suggestion leads when there's only one note it could be.
  const suggested = q?.choices.filter((c) => c.id.startsWith(NOTE)) ?? [];
  const only = suggested.length === 1 ? suggested[0].id : "";
  useEffect(() => { if (only) setChoice((c) => c || only); }, [only]);

  const listed = q?.choices ?? [];
  const extra = note && !listed.some((c) => c.id === NOTE + note) ? [{ id: NOTE + note, label: note }] : [];
  // The notes, the one picked by hand after them, then what isn't a note.
  const choices = [...suggested, ...extra, ...listed.filter((c) => !c.id.startsWith(NOTE))];
  const error = make.error ?? asked.error;
  return (
    <>
      <AdaptiveDialog
        open
        onOpenChange={(open) => !open && onClose()}
        title={q?.question ?? "Decide"}
        footer={
          <>
            {q?.any_note && <Button variant="secondary" onClick={() => setPicking(true)}>Pick another note</Button>}
            <Button disabled={!choice} loading={make.isPending} onClick={() => make.mutate()}>Review change</Button>
          </>
        }
      >
        {asked.isPending ? (
          <Skeleton variant="row" />
        ) : q ? (
          <RadioGroup aria-label={q.question} value={choice} onValueChange={(v) => { make.reset(); setChoice(String(v)); }}>
            {choices.map((c, n) => <RadioRow key={c.id} value={c.id} label={<span className="break-words">{c.label}</span>} rule={n === 0 ? "none" : "top"} />)}
          </RadioGroup>
        ) : !error && (
          <p className="type-body">This one has to be settled in the file itself.</p>
        )}
        {error && <p role="alert" className="type-body text-danger-text">{words(error)}</p>}
      </AdaptiveDialog>
      {picking && (
        <NotePicker
          onClose={() => setPicking(false)}
          onPick={(path) => { setNote(path); setChoice(NOTE + path); make.reset(); setPicking(false); }}
        />
      )}
    </>
  );
}

/** Opens the decision for an issue; `slot` goes anywhere in the tree. */
export function useDecide() {
  const [id, setId] = useState<string | null>(null);
  return { open: setId, slot: id === null ? null : <DecideDialog key={id} id={id} onClose={() => setId(null)} /> };
}
