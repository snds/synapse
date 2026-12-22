// New skill (drawn: Mobile / 07 `42:1159`, Desktop / 05 `43:2186`). A form-size dialog on a
// desktop and a full-height sheet on a phone: Name, Tier as four single-choice chips, Hub,
// Triggers with the drawn helper line. The title follows the name. The writer refuses a taken name
// or a trigger another skill has; its words go under the field they are about (Y-11, "States"),
// since the app can't check triggers first (the skills list carries only how many each has).
import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { AdaptiveDialog, Button, ConfirmDialog, FilterChip, FilterChipGroup, Icon, TextField } from "@unicron/ui";
import { type Refusal, refusal, useMake, words } from "@/lib/make";
import { useWorkspaceList } from "@/shell/workspaces";
import { setNewSkillOpen, useNewSkillOpen } from "./create";

const TIERS = [
  { id: "foundation", label: "Foundation" },
  { id: "hub", label: "Hub" },
  { id: "spoke", label: "Spoke" },
  { id: "cross-cutting", label: "Cross-cutting" },
] as const;
type Tier = (typeof TIERS)[number]["id"];

type Draft = { name: string; tier: Tier; hub: string; description: string; triggers: string };
const EMPTY: Draft = { name: "", description: "", tier: "spoke", hub: "", triggers: "" };

/** The New skill layer. The shell draws it once; `useNewSkill` opens it. */
export function NewSkill() {
  const open = useNewSkillOpen();
  const make = useMake();
  const navigate = useNavigate();
  const { name: workspace } = useWorkspaceList();
  const [draft, setDraft] = useState<Draft>(EMPTY);
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Refusal | null>(null);
  const [discard, setDiscard] = useState(false);
  const typed = draft.name !== "" || draft.hub !== "" || draft.description !== "" || draft.triggers !== "";
  const set = (patch: Partial<Draft>) => {
    setDraft((d) => ({ ...d, ...patch }));
    setRefused(null);
  };
  const close = () => {
    setNewSkillOpen(false);
    setDraft(EMPTY);
    setRefused(null);
  };
  // Closing with typed text asks first (Y-11, 4.0 "Closing a form with typed text").
  const leave = (next: boolean) => {
    if (next) return;
    if (typed) setDiscard(true);
    else close();
  };
  const name = draft.name.trim();
  const create = async () => {
    setBusy(true);
    try {
      const made = await make({ kind: "skill", name, tier: draft.tier, hub: draft.hub.trim() || null, description: draft.description.trim(), triggers: words(draft.triggers) }, `Created ${name}`);
      if ("asks" in made) return setRefused({ field: null, words: `The skill template asks: ${made.asks.join(", ")}` });
      close();
      void navigate({ to: "/skills", search: { skill: made.path } });
    } catch (e) {
      setRefused(refusal(e));
    } finally {
      setBusy(false);
    }
  };
  const errorFor = (field: Refusal["field"]) => (refused?.field === field ? refused.words : undefined);
  // An empty name is said under the field when the person presses Create, not before.
  const submit = () => {
    if (busy) return;
    if (!name) setRefused({ field: "name", words: "Give the skill a name." });
    else void create();
  };

  return (
    <>
      <AdaptiveDialog
        open={open}
        onOpenChange={leave}
        size="form"
        height="full"
        overline={workspace ? `New skill · ${workspace}` : "New skill"}
        title={name || "New skill"}
        closeOnOutsideClick={!typed}
        closeLabel="Close New skill"
        footer={
          <>
            <Button variant="secondary" onClick={() => leave(false)}>Cancel</Button>
            <Button loading={busy} onClick={submit}>
              <Icon name="checkmark" /> Create skill
            </Button>
          </>
        }
      >
        <form
          className="flex flex-col gap-6"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <TextField label="Name" value={draft.name} onChange={(e) => set({ name: e.target.value })} error={errorFor("name")} autoComplete="off" spellCheck={false} />
          <TextField label="What it's for" value={draft.description} onChange={(e) => set({ description: e.target.value })} helper="Agents read this to decide when to load it." autoComplete="off" />
          <div className="flex flex-col gap-2">
            {/* The chips' group is named "Tier"; the word shows above them, as the drawn label does. */}
            <p aria-hidden className="type-overline text-text-label">Tier</p>
            <FilterChipGroup label="Tier" value={draft.tier} onValueChange={(v) => set({ tier: v as Tier })}>
            {TIERS.map((t) => (
              <FilterChip key={t.id} value={t.id}>{t.label}</FilterChip>
            ))}
            </FilterChipGroup>
          </div>
          <TextField label="Hub" value={draft.hub} onChange={(e) => set({ hub: e.target.value })} helper="The skill it loads after. Leave it empty for none." error={errorFor("hub")} autoComplete="off" spellCheck={false} />
          <TextField
            label="Triggers"
            value={draft.triggers}
            onChange={(e) => set({ triggers: e.target.value })}
            helper="Words that load this skill. Two skills can't share one."
            error={errorFor("triggers")}
            autoComplete="off"
          />
          {refused && refused.field === null && (
            <p role="alert" className="type-caption text-critical-text">Nothing was written: {refused.words}</p>
          )}
          {/* Enter in a field creates, as the primary does. */}
          <button type="submit" hidden tabIndex={-1} aria-hidden />
        </form>
      </AdaptiveDialog>
      <ConfirmDialog
        open={discard}
        onOpenChange={setDiscard}
        title="Discard changes?"
        description="The new skill isn't saved anywhere yet."
        confirmLabel="Discard"
        cancelLabel="Keep editing"
        tone="destructive"
        onConfirm={() => {
          setDiscard(false);
          close();
        }}
      />
    </>
  );
}
