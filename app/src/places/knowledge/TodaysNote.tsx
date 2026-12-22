// Today's note: opens it, or makes it first from the workspace's template with the last one's open
// tasks. A template that asks something the app can't answer gets a small form.
import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { AdaptiveDialog, Button, TextField, toast } from "@unicron/ui";
import { refusal, useMake } from "@/lib/make";

export function TodaysNote() {
  const make = useMake();
  const navigate = useNavigate();
  const [busy, setBusy] = useState(false);
  const [asks, setAsks] = useState<Record<string, string> | null>(null);

  const open = async () => {
    setBusy(true);
    try {
      const made = await make({ kind: "daily" }, "Created today's note", asks ?? {});
      if ("asks" in made) return setAsks(Object.fromEntries(made.asks.map((q) => [q, ""])));
      setAsks(null);
      void navigate({ to: "/library", search: { file: made.path } });
    } catch (e) {
      toast.error(refusal(e).words);
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <Button variant="secondary" loading={busy && !asks} onClick={() => void open()}>Today's note</Button>
      {asks && (
        <AdaptiveDialog
          open
          onOpenChange={(next) => !next && setAsks(null)}
          title="Today's note"
          footer={<Button loading={busy} onClick={() => void open()}>Create note</Button>}
        >
          <form
            className="flex flex-col gap-6"
            onSubmit={(e) => {
              e.preventDefault();
              void open();
            }}
          >
            {Object.entries(asks).map(([question, answer]) => (
              <TextField key={question} label={question} value={answer} autoComplete="off" onChange={(e) => setAsks((a) => ({ ...a, [question]: e.target.value }))} />
            ))}
          </form>
        </AdaptiveDialog>
      )}
    </>
  );
}
