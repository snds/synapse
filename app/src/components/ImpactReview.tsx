import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "@unicron/ui";
import {
  AdaptiveSheetContent, Button, Icon, Input, Sheet, SheetDescription, SheetFooter, SheetHeader, SheetTitle, Spinner,
} from "@unicron/ui";
import { Diff } from "@/components/Diff";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { type Impact, type SavedProposal, api, parseDiff } from "@/lib/engine";

type Plan = { impact: Impact; proposal: SavedProposal; diff: string };

function Section({ title, note, items }: { title: string; note: string; items: string[] }) {
  return (
    <section className="flex flex-col gap-1">
      <p className="text-sm font-medium">
        {title} <span className="tabular-nums text-muted-foreground">({items.length})</span>
      </p>
      <p className="text-xs text-muted-foreground">{note}</p>
      {items.length > 0 && (
        <ul className="selectable flex flex-col font-mono type-meta text-muted-foreground">
          {items.slice(0, 20).map((i) => <li key={i} className="truncate">{i}</li>)}
          {items.length > 20 && <li>and {items.length - 20} more</li>}
        </ul>
      )}
    </section>
  );
}

/** What a change to a fact reaches: what updates with it, what to check by hand, and what history keeps. */
function Reach({ impact }: { impact: Impact }) {
  return (
    <div className="flex flex-col gap-4">
      <Section
        title="Updates with it"
        note="Its home, every slot that copies it, and every view that shows it."
        items={[
          `${impact.home.path} (home, ${impact.home.home})`,
          ...impact.slots.map(([p, line, text, current]) => `${p}:${line} slot "${text}"${current ? "" : " (already out of date)"}`),
          ...impact.views.map(([p, line, id]) => `${p}:${line} view ${id}`),
        ]}
      />
      <Section
        title="Mentions to check by hand"
        note="Plain text that matches the current value. These aren't changed: the same words may mean something else."
        items={impact.mentions.map(([p, n]) => `${p} (${n}×)`)}
      />
      <Section
        title="History, left alone"
        note="Session logs, archives, decisions, History sections and pinned text keep what was true then."
        items={impact.history.map(([p, n]) => `${p} (${n}×)`)}
      />
    </div>
  );
}

/**
 * The impact review (Stage 2 item 11): a fact's new value, then everything it updates, the
 * mentions to check, and the history left alone. Accept applies it all as one proposal, through
 * the writer, with undo.
 */
export function ImpactReview({ fact, open, onOpenChange }: { fact: string; open: boolean; onOpenChange: (open: boolean) => void }) {
  const queries = useQueryClient();
  const reach = useQuery({
    queryKey: ["impact", fact],
    queryFn: () => api<{ impact: Impact }>("impact", { fact }),
    enabled: open,
    staleTime: 0,
  });
  const current = reach.data?.impact.home.value ?? "";
  const [value, setValue] = useState("");
  const [plan, setPlan] = useState<Plan | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    if (open && reach.data) setValue((v) => v || reach.data.impact.home.value);
  }, [open, reach.data]);

  const dismiss = async (p: Plan | null) => {
    if (p?.proposal.state === "proposed") await api("dismiss", { id: p.proposal.id }).catch(() => undefined);
  };
  const close = (next: boolean) => {
    if (!next) {
      void dismiss(plan);
      setPlan(null);
      setValue("");
      setError("");
    }
    onOpenChange(next);
  };
  const review = async () => {
    setBusy(true);
    setError("");
    try {
      const r = await api<{ impact: Impact; proposal: SavedProposal }>("impact", { fact, value });
      const detail = await api<SavedProposal>("proposal", { id: r.proposal.id });
      setPlan({ impact: r.impact, proposal: r.proposal, diff: detail.diff ?? "" });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  const accept = async () => {
    if (!plan) return;
    setBusy(true);
    try {
      const done = await api<SavedProposal>("apply", { id: plan.proposal.id });
      toast.success(`Changed ${fact} in ${done.written.length} ${done.written.length === 1 ? "file" : "files"}`, {
        action: {
          label: "Undo",
          onClick: () => {
            void api("undo", { id: plan.proposal.id }).then(
              () => toast("Put back as it was"),
              (e) => toast.error(String(e)),
            );
          },
        },
      });
      for (const key of ["overview", "proposals", "file", "impact"]) void queries.invalidateQueries({ queryKey: [key] });
      setPlan(null);
      setValue("");
      onOpenChange(false);
    } catch (e) {
      setError(`Nothing was written: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const unchanged = value.trim() === "" || value === current;
  return (
    <Sheet open={open} onOpenChange={close} closeOnOutsideClick={false}>
      <AdaptiveSheetContent wide beforeContent={<TitleBarDragStrip />}>
        <SheetHeader>
          <SheetTitle>Change a fact everywhere</SheetTitle>
          <SheetDescription>
            <span className="font-mono">{fact}</span>
            {reach.data && <> · its home is <span className="font-mono">{reach.data.impact.home.path}</span></>}
          </SheetDescription>
        </SheetHeader>
        <div className="flex flex-col gap-5 px-4 pb-4">
          {reach.isPending ? (
            <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Finding where it's used…</p>
          ) : reach.isError ? (
            <p className="text-sm text-danger-text">{String(reach.error)}</p>
          ) : !plan ? (
            <>
              <div className="flex flex-col gap-1.5">
                <label htmlFor="impact-value" className="text-sm font-medium">New value</label>
                <p className="text-xs text-muted-foreground">Now: <span className="selectable">{current}</span></p>
                <Input
                  id="impact-value"
                  value={value}
                  onChange={(e) => setValue(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !unchanged && !busy) void review();
                  }}
                />
              </div>
              <Reach impact={reach.data.impact} />
            </>
          ) : (
            <>
              <p className="text-sm">
                <span className="selectable">"{current}"</span> becomes <span className="selectable font-medium">"{value}"</span>{" "}
                in {plan.proposal.files.length} {plan.proposal.files.length === 1 ? "file" : "files"}. Nothing is written until you accept.
              </p>
              <Diff lines={parseDiff(plan.diff)} />
              <Reach impact={plan.impact} />
            </>
          )}
          {error && <p role="alert" className="text-sm text-danger-text">{error}</p>}
        </div>
        <SheetFooter sticky>
          {!plan ? (
            <Button disabled={unchanged || busy || !reach.data} onClick={() => void review()}>
              {busy ? <Spinner /> : <Icon name="view" />} Review the change
            </Button>
          ) : (
            <>
              <Button disabled={busy} onClick={() => void accept()}>
                {busy ? <Spinner /> : <Icon name="checkmark" />} Accept: change {plan.proposal.files.length} {plan.proposal.files.length === 1 ? "file" : "files"}
              </Button>
              <Button
                variant="outline"
                disabled={busy}
                onClick={() => {
                  void dismiss(plan);
                  setPlan(null);
                }}
              >
                Back
              </Button>
            </>
          )}
        </SheetFooter>
      </AdaptiveSheetContent>
    </Sheet>
  );
}
