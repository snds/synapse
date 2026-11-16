import {
  Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
  Field, FieldDescription, FieldLabel, Icon, Input, NativeSelect, NativeSelectOption, ToggleGroup, ToggleGroupItem, toast,
} from "@unicron/ui";
import { useEffect, useState } from "react";
import { PersonaDot } from "@/components/settings/Controls";
import { PERSONA_COLOR_WORDS } from "@/lib/prefs-words";
import { Later } from "@/components/settings/Later";
import { useWrite } from "@/components/settings/store";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { PERSONA_KINDS, type Persona } from "@/lib/connections";

const COLORS: Persona["color"][] = ["blue", "green", "amber", "violet", "rose"];

/** One persona, to add or to edit: its name and kind, who it commits as, how agents publish for it, and its colour. */
export function PersonaDialog({ persona, open, onOpenChange }: { persona: Persona | null; open: boolean; onOpenChange: (o: boolean) => void }) {
  const save = useWrite<Persona[]>("personas", "persona_save", "Saving a persona");
  const remove = useWrite<Persona[]>("personas", "persona_remove", "Removing a persona");
  const blank: Persona = { id: "", label: "", kind: "employer", name: "", email: "", conduct: "reviewed", color: "green" };
  const [p, setP] = useState<Persona>(persona ?? blank);
  useEffect(() => setP(persona ?? blank), [persona, open]); // eslint-disable-line react-hooks/exhaustive-deps
  const set = <K extends keyof Persona>(k: K, v: Persona[K]) => setP((x) => ({ ...x, [k]: v }));
  const valid = p.label.trim().length > 0;
  return (
    <Dialog open={open} onOpenChange={onOpenChange} closeOnOutsideClick={false}>
      <DialogContent beforeContent={<TitleBarDragStrip />}>
        <DialogHeader>
          <DialogTitle>{persona ? `Edit ${persona.label}` : "Add a persona"}</DialogTitle>
          <DialogDescription>A persona is one side of your work: its own name and email for commits, its own accounts, and its own rules.</DialogDescription>
        </DialogHeader>
        <form className="flex flex-col gap-4" onSubmit={(e) => {
          e.preventDefault();
          if (!valid) return;
          save.mutate({ persona: { ...p, label: p.label.trim() } }, { onSuccess: (r) => { if (r) { toast.success(`${p.label} saved`); onOpenChange(false); } } });
        }}>
          <div className="grid grid-cols-2 gap-3">
            <Field>
              <FieldLabel htmlFor="persona-label">Name of the persona</FieldLabel>
              <Input id="persona-label" value={p.label} placeholder="Acme, Freelance…" onChange={(e) => set("label", e.target.value)} autoFocus />
            </Field>
            <Field>
              <FieldLabel htmlFor="persona-kind">Kind</FieldLabel>
              <NativeSelect id="persona-kind" value={p.kind} onChange={(e) => {
                const kind = e.target.value as Persona["kind"];
                setP((x) => ({ ...x, kind, conduct: kind === "personal" ? "direct" : "reviewed" }));
              }}>
                {Object.entries(PERSONA_KINDS).map(([k, v]) => <NativeSelectOption key={k} value={k}>{v.label}</NativeSelectOption>)}
              </NativeSelect>
            </Field>
            <Field>
              <FieldLabel htmlFor="persona-name">Commits as</FieldLabel>
              <Input id="persona-name" value={p.name ?? ""} placeholder="Your name" onChange={(e) => set("name", e.target.value)} />
            </Field>
            <Field>
              <FieldLabel htmlFor="persona-email">Commit email</FieldLabel>
              <Input id="persona-email" type="email" value={p.email ?? ""} placeholder="you@company.com" onChange={(e) => set("email", e.target.value)} />
            </Field>
          </div>
          <Field>
            <FieldLabel>How agents publish</FieldLabel>
            <ToggleGroup spacing={0} variant="outline" aria-label="How agents publish" value={[p.conduct]} onValueChange={(v: string[]) => v[0] && set("conduct", v[0] as Persona["conduct"])}>
              <ToggleGroupItem value="reviewed"><Icon name="review" /> On a branch, for review</ToggleGroupItem>
              <ToggleGroupItem value="direct"><Icon name="flash" /> Straight to the main branch</ToggleGroupItem>
            </ToggleGroup>
            <FieldDescription>
              {p.conduct === "reviewed"
                ? "Agents work on a branch and open a pull request for a person to review. Nothing reaches the main branch on its own."
                : "Agents may commit to the main branch. Best for your own repos only."}
            </FieldDescription>
          </Field>
          <Field>
            <FieldLabel>Colour</FieldLabel>
            <div className="flex gap-2 pointer-coarse:gap-3" role="radiogroup" aria-label="Colour">
              {COLORS.map((c) => (
                <button key={c} type="button" role="radio" aria-checked={p.color === c} aria-label={PERSONA_COLOR_WORDS[c]} title={PERSONA_COLOR_WORDS[c]} onClick={() => set("color", c)}
                  className="hit-area flex size-8 items-center justify-center rounded-full border outline-none focus-visible:ring-2 focus-visible:ring-ring aria-checked:ring-2 aria-checked:ring-foreground">
                  <PersonaDot color={c} className="size-4" />
                </button>
              ))}
              {/* The chosen swatch by its own name, for the eye (each radio already says it), so a colour is never only a colour. */}
              <span aria-hidden className="type-ui self-center text-text-secondary">{PERSONA_COLOR_WORDS[p.color]}</span>
            </div>
            <FieldDescription>Marks this persona's workspaces, accounts and windows, so you always know which side you're on.</FieldDescription>
          </Field>
          <DialogFooter>
            {persona && (
              <Later why={remove.why}>
                <Button type="button" variant="destructive" disabled={!!remove.why} onClick={() =>
                  remove.mutate({ id: persona.id }, { onSuccess: (r) => { if (r) { toast.success(`${persona.label} removed; its accounts are unassigned`); onOpenChange(false); } } })}>
                  Remove persona
                </Button>
              </Later>
            )}
            <span className="flex-1" />
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>Cancel</Button>
            <Later why={save.why}>
              <Button type="submit" disabled={!valid || save.isPending || !!save.why}>{persona ? "Save" : "Add persona"}</Button>
            </Later>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
