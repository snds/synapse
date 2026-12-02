import { THEME_WORDS } from "@/lib/prefs-words";
import brand from "@brand/brand.json";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { Avatar, AvatarFallback, Button, FilterChip, FilterChipGroup, Input, NativeSelect, NativeSelectOption, Switch, Tooltip, TooltipContent, TooltipTrigger } from "@unicron/ui";
import { useEffect, useState } from "react";
import { toast } from "@unicron/ui";
import { Group, More, Row, ScopeMenu, SettingsPage } from "@/components/settings/Controls";
import { SyncAndBackup } from "@/components/settings/PrefsBackup";
import { usePersonas, usePref } from "@/components/settings/store";
import type { Theme } from "@/components/Shell";
import { initials } from "@/shared/initials";
import { profileQuery } from "@/lib/engine";
import { ANY_SCOPE, type ScopeKinds } from "@/lib/prefs";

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
          control={<Button variant="outline" nativeButton={false} render={<Link to="/personas" />}>Manage personas</Button>} />
      </Group>
      <SyncAndBackup />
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
  const words = THEME_WORDS;
  return (
    <SettingsPage title="Appearance" description={`How ${brand.name} looks. Set it once for everywhere, or differently on one device or in one app.`}>
      <Group>
        <Row label="Theme" description="System follows this computer's light or dark mode."
          scope={<ScopeMenu label="theme" pref={theme as never} format={(v) => words[String(v)] ?? String(v)} />}
          control={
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
          }
        />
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
  { key: "notify.findings", label: "A finding blocks or misleads agents", description: "As soon as the checks find it. Everything else waits for the weekly digest.", on: true },
  { key: "notify.digest", label: "The weekly digest is ready", description: "Once a week: what the checks found and what changed.", on: true },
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

