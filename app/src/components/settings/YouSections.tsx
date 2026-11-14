import brand from "@brand/brand.json";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  Avatar, AvatarFallback, Badge, Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
  Field, FieldDescription, FieldLabel, FieldRow, FilterChip, FilterChipGroup, Icon, Input, NativeSelect, NativeSelectOption, Switch, ToggleGroup,
  ToggleGroupItem, Tooltip, TooltipContent, TooltipTrigger,
} from "@unicron/ui";
import { useEffect, useState } from "react";
import { toast } from "@unicron/ui";
import { Group, More, PersonaDot, Row, ScopeMenu, SettingsPage } from "@/components/settings/Controls";
import { SyncAndBackup } from "@/components/settings/PrefsBackup";
import { Later } from "@/components/settings/Later";
import { laterWhy, useAccounts, usePersonas, usePref, useWrite } from "@/components/settings/store";
import type { Theme } from "@/components/Shell";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { PERSONA_KINDS, PROVIDERS, type Persona } from "@/lib/connections";
import { profileQuery } from "@/lib/engine";
import { ANY_SCOPE, type ScopeKinds } from "@/lib/prefs";

export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  return ((parts[0]?.[0] ?? "") + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase() || "?";
}

/** A text setting that saves when you leave the field or press Return, not on every key. */
function TextPref({ id, prefKey, fallback, kinds, placeholder, type = "text" }: {
  id: string; prefKey: string; fallback: string; kinds: ScopeKinds; placeholder?: string; type?: string;
}) {
  const pref = usePref<string>(prefKey, fallback, kinds);
  const [draft, setDraft] = useState(pref.value);
  useEffect(() => setDraft(pref.value), [pref.value]);
  const commit = () => {
    const v = draft.trim();
    if (v === pref.value) return;
    pref.set(v && v !== fallback ? v : undefined);
    toast.success("Saved");
  };
  return (
    <div className="flex flex-col items-end gap-1.5">
      <div className="w-72">
        <Input id={id} type={type} value={draft} placeholder={placeholder}
          onChange={(e) => setDraft(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && commit()} />
      </div>
      <ScopeMenu label={prefKey.split(".").pop()} pref={pref as never} />
    </div>
  );
}

/** You: the person, across every device and persona. */
export function ProfileSection() {
  const profile = useQuery(profileQuery);
  const me = profile.data;
  const name = usePref<string>("profile.name", me?.name ?? "", ["everywhere"]);
  const personas = usePersonas();
  const focus = usePref<string | null>("persona.focus", null, ["device", "surface"]);
  return (
    <SettingsPage title="Profile" description={`You, as every ${brand.name} you use knows you. Your profile syncs; each device still knows which one it is.`}>
      <div className="flex items-center gap-4 rounded-lg border bg-card p-4">
        <Avatar size="lg" aria-hidden><AvatarFallback>{initials(name.value || me?.name || "?")}</AvatarFallback></Avatar>
        <div className="min-w-0 flex-1">
          <p className="text-base font-semibold">{name.value || me?.name}</p>
          <p className="text-sm text-muted-foreground">
            On {me?.device ?? "this device"}, signed in to the computer as <span className="font-mono">{me?.user}</span>
          </p>
        </div>
      </div>
      <Group title="About you">
        <Row label="Name" htmlFor="profile-name" description={`How ${brand.name} greets you. Each persona keeps its own name for commits.`}
          control={<TextPref id="profile-name" prefKey="profile.name" fallback={me?.name ?? ""} kinds={["everywhere"]} />} />
        <Row label="Email" htmlFor="profile-email" description={`Where ${brand.name} may reach you, if you turn on email notices. Not shared with agents.`}
          control={<TextPref id="profile-email" prefKey="profile.email" fallback="" kinds={["everywhere"]} type="email" placeholder="you@example.com" />} />
      </Group>
      <Group title="Persona in focus" description="What this device works as unless a repo says otherwise. A repo's owner always decides its persona; focus only picks the default.">
        <Row label="On this device" htmlFor="persona-focus"
          control={
            <NativeSelect id="persona-focus" value={focus.value ?? ""} onChange={(e) => focus.set(e.target.value || undefined)}>
              <NativeSelectOption value="">No persona (ask each time)</NativeSelectOption>
              {personas.data?.map((p) => <NativeSelectOption key={p.id} value={p.id}>{p.label}</NativeSelectOption>)}
            </NativeSelect>
          }
          scope={<ScopeMenu label="persona focus" pref={focus as never} format={(v) => personas.data?.find((p) => p.id === v)?.label ?? String(v)} />}
        />
        <Row label="Your personas" description={`${personas.data?.length ?? 0} set up. Each has its own name, email, accounts and walls.`}
          control={<Button variant="outline" nativeButton={false} render={<Link to="/settings" search={{ section: "personas" }} />}>Manage personas</Button>} />
      </Group>
      <SyncAndBackup />
    </SettingsPage>
  );
}

const COLORS: Persona["color"][] = ["blue", "green", "amber", "violet", "rose"];

function PersonaDialog({ persona, open, onOpenChange }: { persona: Persona | null; open: boolean; onOpenChange: (o: boolean) => void }) {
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
              <ToggleGroupItem value="reviewed"><Icon name="review" /> Branch and review</ToggleGroupItem>
              <ToggleGroupItem value="direct"><Icon name="flash" /> Commit directly</ToggleGroupItem>
            </ToggleGroup>
            <FieldDescription>
              {p.conduct === "reviewed"
                ? "Agents work on a branch and open a pull request for a person to review. Nothing reaches the main branch on its own."
                : "Agents may commit to the main branch. Best for your own repos only."}
            </FieldDescription>
          </Field>
          <Field>
            <FieldLabel>Colour</FieldLabel>
            <div className="flex gap-2" role="radiogroup" aria-label="Colour">
              {COLORS.map((c) => (
                <button key={c} type="button" role="radio" aria-checked={p.color === c} aria-label={c} onClick={() => set("color", c)}
                  className="flex size-8 items-center justify-center rounded-full border outline-none focus-visible:ring-2 focus-visible:ring-ring aria-checked:ring-2 aria-checked:ring-foreground">
                  <PersonaDot color={c} className="size-4" />
                </button>
              ))}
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

/** Personas: each side of your work, editable here (D150), with the accounts it uses. */
export function PersonasSection() {
  const personas = usePersonas();
  const accounts = useAccounts();
  const [editing, setEditing] = useState<Persona | null>(null);
  const [open, setOpen] = useState(false);
  const edit = (p: Persona | null) => {
    setEditing(p);
    setOpen(true);
  };
  const addWhy = laterWhy("Adding a persona");
  return (
    <SettingsPage
      title="Personas"
      description="The sides of your work: personal, an employer, a client. Each commits under its own name and uses its own accounts, and work never crosses from one to another."
      actions={<Later why={addWhy}><Button disabled={!!addWhy} onClick={() => edit(null)}><Icon name="add" /> Add persona</Button></Later>}
    >
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {personas.data?.map((p) => {
          const mine = accounts.data?.filter((a) => a.persona === p.id) ?? [];
          return (
            <button key={p.id} type="button" onClick={() => edit(p)}
              className="flex flex-col gap-3 rounded-lg border bg-card p-4 text-left text-sm outline-none hover:bg-state-hover focus-visible:ring-2 focus-visible:ring-ring">
              <div className="flex items-center gap-2">
                <PersonaDot color={p.color} />
                <span className="flex-1 font-semibold">{p.label}</span>
                <Badge variant="outline"><Icon name={PERSONA_KINDS[p.kind].icon} data-icon="inline-start" /> {PERSONA_KINDS[p.kind].label}</Badge>
              </div>
              <span className="text-muted-foreground">{p.name || "No name set"} · {p.email || "no email set"}</span>
              <span className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
                <Icon name={p.conduct === "reviewed" ? "review" : "flash"} />
                {p.conduct === "reviewed" ? "Branch and review" : "Commits directly"}
                <span aria-hidden>·</span>
                {mine.length === 0 ? "No accounts yet" : mine.map((a) => `${PROVIDERS[a.provider].label} ${a.login}`).join(", ")}
              </span>
            </button>
          );
        })}
      </div>
      <Group title="Accounts" description="Each account belongs to one persona. Add and assign them in Accounts & repos.">
        <Row label={`${accounts.data?.length ?? 0} accounts`} description={accounts.data?.some((a) => !a.persona) ? "Some accounts belong to no persona yet." : "Every account belongs to a persona."}
          control={<Button variant="outline" nativeButton={false} render={<Link to="/settings" search={{ section: "accounts" }} />}>Open Accounts & repos</Button>} />
      </Group>
      <PersonaDialog persona={editing} open={open} onOpenChange={setOpen} />
    </SettingsPage>
  );
}

/** The three themes, in the order every app shows them, each with what its tooltip says. */
const THEMES: { value: Theme; tip: string }[] = [
  { value: "system", tip: "Follows this computer" },
  { value: "light", tip: "Light" },
  { value: "dark", tip: "Dark" },
];

/** Appearance, scoped like every setting: one choice everywhere, or a different one on this device. */
export function AppearanceSection() {
  // The shell applies it wherever it's set (Shell.useAppTheme).
  const theme = usePref<Theme>("appearance.theme", "system", ANY_SCOPE);
  const motion = usePref<"system" | "reduce">("appearance.motion", "system", ANY_SCOPE);
  // The stored values stay light, dark and system; the themes' names are what shows (cross-app
  // decisions §5). Light and dark appear only in each chip's tooltip.
  const words: Record<string, string> = { system: "System", light: "Stone", dark: "Graphite" };
  return (
    <SettingsPage title="Appearance" description={`How ${brand.name} looks. Set it once for everywhere, or differently on one device or in one app.`}>
      <Group>
        <FieldRow label="Theme" rule="none" inset meta={<ScopeMenu label="theme" pref={theme as never} format={(v) => words[String(v)] ?? String(v)} />}>
          <FilterChipGroup label="Theme" value={theme.value} onValueChange={(v) => theme.set(v as Theme)}>
            {THEMES.map((t) => (
              <Tooltip key={t.value}>
                {/* The chip keeps its own slot name: a tooltip trigger would rename it, and the group finds
                    its chips by that name to move between them with the arrow keys. */}
                <TooltipTrigger render={<FilterChip value={t.value} data-slot="filter-chip">{words[t.value]}</FilterChip>} />
                <TooltipContent>{t.tip}</TooltipContent>
              </Tooltip>
            ))}
          </FilterChipGroup>
        </FieldRow>
        <Row label="Motion" description="Fewer animations, for comfort or focus."
          control={<Switch aria-label="Reduce motion" checked={motion.value === "reduce"} onCheckedChange={(on: boolean) => motion.set(on ? "reduce" : undefined)} />}
          scope={<ScopeMenu label="motion" pref={motion as never} format={(v) => (v === "reduce" ? "Reduced" : "System")} />}
        />
      </Group>
    </SettingsPage>
  );
}

const NOTICES: { key: string; label: string; description: string; on: boolean }[] = [
  { key: "notify.approvals", label: "An agent asks for your approval", description: "Setup changes, fixes it drafted, anything that waits on you.", on: true },
  { key: "notify.upkeep", label: "Upkeep finds something it can't fix", description: "Only what needs you. Fixes it made on its own go to the activity list.", on: true },
  { key: "notify.harness", label: "A harness run fails", description: "When a checked agent run doesn't pass its gate.", on: true },
  { key: "notify.sync", label: "This workspace falls behind", description: "Changes on another device that this one hasn't pulled.", on: false },
];

export function NotificationsSection() {
  return (
    <SettingsPage title="Notifications" description={`When ${brand.name} taps you on the shoulder. Each can be on everywhere, or only for one persona or on one device.`}>
      <Group>
        {NOTICES.map((n) => <Notice key={n.key} prefKey={n.key} label={n.label} description={n.description} on={n.on} />)}
      </Group>
      <More label="Quiet hours">
        <QuietHours />
      </More>
    </SettingsPage>
  );
}

function Notice({ prefKey, label, description, on }: { prefKey: string; label: string; description: string; on: boolean }) {
  const pref = usePref<boolean>(prefKey, on, ANY_SCOPE);
  return (
    <Row label={label} description={description}
      control={<Switch aria-label={label} checked={pref.value} onCheckedChange={(v: boolean) => pref.set(v === on ? undefined : v)} />}
      scope={<ScopeMenu label={label} pref={pref as never} format={(v) => (v ? "On" : "Off")} />} />
  );
}

function QuietHours() {
  const pref = usePref<{ from: string; to: string } | null>("notify.quiet", null, ["everywhere", "persona", "device"]);
  return (
    <div className="flex items-center gap-3 text-sm">
      <Switch aria-label="Quiet hours" checked={!!pref.value} onCheckedChange={(on: boolean) => pref.set(on ? { from: "19:00", to: "08:00" } : undefined)} />
      {pref.value ? (
        <>
          <span>From</span>
          <Input type="time" aria-label="Quiet from" value={pref.value.from} onChange={(e) => pref.set({ ...pref.value!, from: e.target.value })} />
          <span>to</span>
          <Input type="time" aria-label="Quiet until" value={pref.value.to} onChange={(e) => pref.set({ ...pref.value!, to: e.target.value })} />
        </>
      ) : (
        <span className="text-muted-foreground">Off: notices can arrive at any hour.</span>
      )}
      <span className="flex-1" />
      <ScopeMenu label="quiet hours" pref={pref as never} format={(v) => (v ? "On" : "Off")} />
    </div>
  );
}

