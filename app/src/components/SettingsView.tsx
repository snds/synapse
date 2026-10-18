import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Button, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, type IconName, Input, Switch, ToggleGroup, ToggleGroupItem, cn,
} from "@unicron/ui";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { AgentAppsSection } from "@/components/AgentAppsView";
import { Page, SampleTag } from "@/components/Page";
import { useShell, type Theme } from "@/components/Shell";
import type { Region } from "@/generated/Region";
import { api, SOURCE } from "@/lib/engine";
import { formatDate, formatNumber } from "@/lib/format";

type Settings = {
  region: Region;
  region_setting: string | null;
  autostart: boolean;
  lock: { available: boolean; locked: boolean; method: string | null; idle_s: number };
};

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="text-[13px] font-semibold">{title}</h2>
      <div className="flex flex-col gap-3 rounded-lg border bg-card p-4 text-sm">{children}</div>
    </section>
  );
}

export type SettingsSection = "general" | "security" | "personas" | "integrations" | "apps" | "agents" | "plugins";

/**
 * Settings' sections (F4): this device's own settings, then what connects the workspace to
 * accounts, apps, agents and plugins, which the rail's Connect and Build groups used to hold.
 */
export const SETTINGS_SECTIONS: { group: string; items: { id: SettingsSection; label: string; icon: IconName }[] }[] = [
  { group: "This device", items: [
    { id: "general", label: "General", icon: "tune" },
    { id: "security", label: "Security", icon: "lock" },
  ] },
  { group: "Connections", items: [
    { id: "personas", label: "Personas & access", icon: "shield_person" },
    { id: "integrations", label: "Integrations", icon: "cable" },
    { id: "apps", label: "Agent apps", icon: "apps" },
    { id: "agents", label: "Agents", icon: "smart_toy" },
    { id: "plugins", label: "Plugins", icon: "extension" },
  ] },
];
const SECTION_IDS = new Set<string>(SETTINGS_SECTIONS.flatMap((g) => g.items.map((i) => i.id)));
export const isSettingsSection = (s: unknown): s is SettingsSection => typeof s === "string" && SECTION_IDS.has(s);

/** The sections whose screens come with later stages, and what each will hold (app plan, Screens). */
const LATER: Partial<Record<SettingsSection, { stage: string; what: string }>> = {
  personas: { stage: "Stage 4", what: "Your personas, their accounts and app installs, and the walls and limits between them." },
  integrations: { stage: "Stage 4", what: "Per persona: each MCP server, CLI and API connection, the account it uses, and its status." },
  agents: { stage: "Stage 5", what: "Connected agents, the job queue, each job's inputs, outputs and cost, and what each agent may do." },
  plugins: { stage: "Stage 5", what: "Installed plugins, what each may do, on and off, and updates waiting for your review." },
};

function Later({ section }: { section: SettingsSection }) {
  const later = LATER[section]!;
  const item = SETTINGS_SECTIONS.flatMap((g) => g.items).find((i) => i.id === section)!;
  return (
    <Empty>
      <EmptyHeader>
        <EmptyMedia variant="icon"><Icon name={item.icon} /></EmptyMedia>
        <EmptyTitle>{item.label} comes with {later.stage}</EmptyTitle>
        <EmptyDescription>{later.what} Nothing to set here yet.</EmptyDescription>
      </EmptyHeader>
    </Empty>
  );
}

function Appearance() {
  const { theme, setTheme } = useShell();
  return (
    <Section title="Appearance">
      <ToggleGroup variant="outline" aria-label="Appearance" value={[theme]} onValueChange={(v: string[]) => v[0] && setTheme(v[0] as Theme)}>
        <ToggleGroupItem value="system"><Icon name="contrast" /> Match the system</ToggleGroupItem>
        <ToggleGroupItem value="light"><Icon name="light_mode" /> Light</ToggleGroupItem>
        <ToggleGroupItem value="dark"><Icon name="dark_mode" /> Dark</ToggleGroupItem>
      </ToggleGroup>
    </Section>
  );
}

/** Settings: this device's settings, then the connections, one section at a time. */
export function SettingsView() {
  const { section: chosen, app } = useSearch({ from: "/settings" });
  const navigate = useNavigate({ from: "/settings" });
  const section: SettingsSection = chosen ?? "general";
  const queries = useQueryClient();
  const settings = useQuery({ queryKey: ["settings"], queryFn: () => api<Settings>("settings") });
  const [tag, setTag] = useState("");
  useEffect(() => setTag(settings.data?.region_setting ?? ""), [settings.data?.region_setting]);
  const refresh = () => void queries.invalidateQueries({ queryKey: ["settings"] });
  const setRegion = useMutation({
    mutationFn: (region: string | null) => api<Region>("set_region", { region }),
    onSuccess: (r) => {
      toast.success(`Values now show in ${r.locale}`);
      refresh();
    },
    onError: (e) => toast.error(String(e)),
  });
  const autostart = useMutation({
    mutationFn: (on: boolean) => api<boolean>("autostart", { on }),
    onSuccess: refresh,
    onError: (e) => toast.error(String(e)),
  });
  const s = settings.data;
  // Today on this device, not in UTC (which can already be tomorrow).
  const now = new Date();
  const today = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
  return (
    <Page place="settings">
      <div className="grid min-h-0 flex-1 grid-cols-[13rem_minmax(0,1fr)]">
        <nav aria-label="Settings sections" className="flex flex-col gap-4 overflow-y-auto border-r p-3">
          {SETTINGS_SECTIONS.map((g) => (
            <div key={g.group}>
              <p className="px-2 pb-1 text-[11px] font-medium uppercase tracking-wide text-muted-foreground">{g.group}</p>
              <ul className="flex flex-col gap-px">
                {g.items.map((it) => (
                  <li key={it.id}>
                    <Link
                      to="/settings"
                      search={{ section: it.id === "general" ? undefined : it.id }}
                      aria-current={section === it.id ? "page" : undefined}
                      className={cn(
                        "flex h-8 items-center gap-2.5 rounded-md px-2 text-[13px] outline-none focus-visible:ring-2 focus-visible:ring-ring",
                        section === it.id ? "bg-accent font-medium text-accent-foreground" : "hover:bg-muted/60",
                      )}
                    >
                      <Icon name={it.icon} fill={section === it.id} />
                      <span className="truncate">{it.label}</span>
                    </Link>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </nav>
      <div className="min-h-0 overflow-y-auto">
      <div className="mx-auto flex w-full max-w-3xl flex-col gap-7 p-6">
        {SOURCE === "sample" && <SampleTag />}
        {section === "apps" && <AgentAppsSection app={app} onApp={(id) => navigate({ search: (prev) => ({ ...prev, app: id }), replace: true })} />}
        {LATER[section] && <Later section={section} />}
        {s && section === "general" && (
          <>
            <Section title="Region and formats">
              <p>
                Values show in <span className="font-mono">{s.region.locale}</span>
                {s.region.time_zone && <>, in {s.region.time_zone}</>}, from{" "}
                {s.region.source === "setting" ? "this setting" : s.region.source === "system" ? "the system's settings" : "the default"}.
              </p>
              <p className="text-xs text-muted-foreground">
                Today is {formatDate(today, s.region.locale)}, and a number reads {formatNumber("1234567.89", s.region.locale)}. Files always keep the standard forms; only what you see changes.
              </p>
              <form
                className="flex items-center gap-2"
                onSubmit={(e) => {
                  e.preventDefault();
                  setRegion.mutate(tag.trim() || null);
                }}
              >
                <Input value={tag} onChange={(e) => setTag(e.target.value)} placeholder="A language tag, such as en-GB" aria-label="Region for this device" />
                <Button type="submit" disabled={setRegion.isPending}>Use</Button>
                {s.region_setting && (
                  <Button type="button" variant="ghost" onClick={() => setRegion.mutate(null)}>
                    Use the system's
                  </Button>
                )}
              </form>
            </Section>

            <Section title="Starting at login">
              <label className="flex items-center gap-3">
                <Switch checked={s.autostart} disabled={autostart.isPending} onCheckedChange={(on: boolean) => autostart.mutate(on)} />
                <span>Start the service when you sign in</span>
              </label>
              <p className="text-xs text-muted-foreground">
                The service keeps the workspace checked with no window open. It runs as you, never as an administrator.
              </p>
            </Section>

            <Appearance />
          </>
        )}
        {s && section === "security" && (
          <>
            <Section title="Security">
              {s.lock.available ? (
                <p>
                  {s.lock.locked ? "Locked." : "Unlocked."} Unlocks with {s.lock.method}. Locks after{" "}
                  {Math.round(s.lock.idle_s / 60)} minutes idle.
                </p>
              ) : (
                <p className="flex items-start gap-2">
                  <span className="text-muted-foreground"><Icon name="lock_open" /></span>
                  <span>
                    The lock is built and waits for signing: Touch ID and Windows Hello can only guard the key once the app is signed. Until then nothing
                    is locked, and saved fixes aren't encrypted.
                  </span>
                </p>
              )}
            </Section>
          </>
        )}
      </div>
      </div>
      </div>
    </Page>
  );
}
