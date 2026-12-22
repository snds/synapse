// New project: its name, what it's for and the words that point to it. It gets the next number, a
// README from the workspace's template, a baton, and its line in the project list.
import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { AdaptiveDialog, Button, TextField } from "@unicron/ui";
import { type Refusal, refusal, useMake, words } from "@/lib/make";

export function NewProject({ onOpenChange }: { onOpenChange: (open: boolean) => void }) {
  const make = useMake();
  const navigate = useNavigate();
  const [title, setTitle] = useState("");
  const [summary, setSummary] = useState("");
  const [triggers, setTriggers] = useState("");
  const [asks, setAsks] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Refusal | null>(null);

  const create = async () => {
    if (busy) return;
    if (!title.trim()) return setRefused({ field: "name", words: "Give the project a name." });
    setBusy(true);
    setRefused(null);
    try {
      const made = await make({ kind: "project", title: title.trim(), summary: summary.trim(), triggers: words(triggers) }, `Created ${title.trim()}`, asks);
      if ("asks" in made) return setAsks(Object.fromEntries(made.asks.map((q) => [q, asks[q] ?? ""])));
      onOpenChange(false);
      void navigate({ to: "/projects", search: { project: made.path.replace(/README\.md$/, "SESSION-STATE.md") } });
    } catch (e) {
      setRefused(refusal(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <AdaptiveDialog
      open
      onOpenChange={onOpenChange}
      size="form"
      title="New project"
      closeOnOutsideClick={!title && !summary && !triggers}
      footer={
        <>
          <Button variant="secondary" disabled={busy} onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button loading={busy} onClick={() => void create()}>Create project</Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-6"
        onSubmit={(e) => {
          e.preventDefault();
          void create();
        }}
      >
        <TextField label="Name" value={title} autoFocus autoComplete="off" error={refused?.field === "name" ? refused.words : undefined} onChange={(e) => (setTitle(e.target.value), setRefused(null))} />
        <TextField label="What it's for" value={summary} autoComplete="off" onChange={(e) => setSummary(e.target.value)} />
        <TextField label="Words that point to it" value={triggers} autoComplete="off" helper="Separate them with commas." onChange={(e) => setTriggers(e.target.value)} />
        {Object.entries(asks).map(([question, answer]) => (
          <TextField key={question} label={question} value={answer} autoComplete="off" onChange={(e) => setAsks((a) => ({ ...a, [question]: e.target.value }))} />
        ))}
        {refused && refused.field === null && <p role="alert" className="type-caption text-critical-text">{refused.words}</p>}
        <button type="submit" hidden tabIndex={-1} aria-hidden />
      </form>
    </AdaptiveDialog>
  );
}
