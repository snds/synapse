// New skill (drawn: Mobile / 07 `42:1159`, Desktop / 05 `43:2186`). A form-size dialog on a
// desktop and a full-height sheet on a phone: Name, Tier as four single-choice chips, Hub,
// Triggers with the drawn helper line. The title follows the name. The writer refuses a taken name
// or a trigger another skill has; its words go under the field they are about (Y-11, "States"),
// since the app can't check triggers first (the skills list carries only how many each has).
//
// Only what answers `skill_create` shows the form (places/skills/create.ts): the browser's sample
// today, not the app, whose service can't write a new SKILL.md yet (the app spec's gap 6).
import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AdaptiveDialog, Button, ConfirmDialog, FilterChip, FilterChipGroup, Icon, TextField, toast } from "@unicron/ui";
import { filesQuery, sampleOnly, skillsQuery, type Skill } from "@/lib/engine";
import { useWorkspaceList } from "@/shell/workspaces";
import { setNewSkillOpen, useNewSkillOpen } from "./create";

const TIERS = [
  { id: "foundation", label: "Foundation" },
  { id: "hub", label: "Hub" },
  { id: "spoke", label: "Spoke" },
  { id: "cross-cutting", label: "Cross-cutting" },
] as const;
type Tier = (typeof TIERS)[number]["id"];

type Draft = { name: string; tier: Tier; hub: string; triggers: string };
const EMPTY: Draft = { name: "", tier: "spoke", hub: "", triggers: "" };
/** Which field a refusal is about: the writer starts its words with the field's key. */
type Refusal = { field: "name" | "hub" | "triggers" | null; words: string };

function refusal(e: unknown): Refusal {
  const text = e instanceof Error ? e.message : String(e);
  const m = text.match(/^(name|hub|triggers): (.*)$/s);
  return m ? { field: m[1] as Refusal["field"], words: m[2] } : { field: null, words: text };
}

/** The New skill layer. The shell draws it once; `useNewSkill` opens it. */
export function NewSkill() {
  const open = useNewSkillOpen();
  const queries = useQueryClient();
  const navigate = useNavigate();
  const { name: workspace } = useWorkspaceList();
  const [draft, setDraft] = useState<Draft>(EMPTY);
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Refusal | null>(null);
  const [discard, setDiscard] = useState(false);
  const typed = draft.name !== "" || draft.hub !== "" || draft.triggers !== "";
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
      const made = await sampleOnly<Skill>("skill_create", {
        name,
        tier: draft.tier,
        hub: draft.hub.trim() || null,
        triggers: draft.triggers.split(",").map((t) => t.trim()).filter(Boolean),
      });
      await Promise.all([queries.invalidateQueries({ queryKey: skillsQuery.queryKey }), queries.invalidateQueries({ queryKey: filesQuery.queryKey })]);
      close();
      toast(`Created ${made.name}`);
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
        overline={workspace ? `New skill // ${workspace}` : "New skill"}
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
