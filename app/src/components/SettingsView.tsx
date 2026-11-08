import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, Input, cn } from "@unicron/ui";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { useState } from "react";
import { AgentAppsSection } from "@/components/AgentAppsView";
import { Page, SampleTag } from "@/components/Page";
import { AboutSection } from "@/components/settings/AboutSection";
import { AccessSection } from "@/components/settings/AccessSection";
import { AccountsSection, DeviceSection } from "@/components/settings/ConnectionSections";
import { CostsSection } from "@/components/settings/CostsSection";
import { RegionSection } from "@/components/settings/RegionSection";
import { RulesSection, UpkeepSection, WorkspacesSection } from "@/components/settings/WorkspaceSections";
import { AppearanceSection, NotificationsSection, PersonasSection, ProfileSection } from "@/components/settings/YouSections";
import { SettingsPage } from "@/components/settings/Controls";
import { SOURCE } from "@/lib/engine";
import { SETTINGS_SECTIONS, type SettingsSection } from "@/lib/settings";

/** The sections whose screens come with later stages, and what each will hold (app plan, Screens). */
const LATER: Partial<Record<SettingsSection, { stage: string; what: string }>> = {
  integrations: { stage: "Stage 4", what: "Each MCP server, CLI and API you connect, the persona and account it uses, and whether it's working. Add one from a catalog or a link." },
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
        <EmptyDescription>{later.what}</EmptyDescription>
      </EmptyHeader>
    </Empty>
  );
}

/**
 * Settings (D150): everything about you, the workspace, its connections and this device that a
 * person can change by hand, without asking an agent. One list of sections, findable by search;
 * where each value applies is on the value (D149).
 */
export function SettingsView() {
  const { section: chosen, app } = useSearch({ from: "/settings" });
  const navigate = useNavigate({ from: "/settings" });
  const section: SettingsSection = chosen ?? "profile";
  const [find, setFind] = useState("");
  const q = find.trim().toLowerCase();
  const groups = SETTINGS_SECTIONS.map((g) => ({
    ...g,
    items: g.items.filter((i) => !q || i.label.toLowerCase().includes(q) || i.keywords.includes(q) || g.group.toLowerCase().includes(q)),
  })).filter((g) => g.items.length > 0);
  return (
    <Page place="settings">
      <div className="grid min-h-0 flex-1 grid-cols-[15rem_minmax(0,1fr)]">
        <nav aria-label="Settings sections" className="flex flex-col gap-4 overflow-y-auto border-r p-3">
          <Input type="search" aria-label="Find a setting" placeholder="Find a setting" value={find} onChange={(e) => setFind(e.target.value)} />
          {groups.map((g) => (
            <div key={g.group}>
              <p className="px-2 pb-1 type-overline text-muted-foreground">{g.group}</p>
              <ul className="flex flex-col gap-px">
                {g.items.map((it) => (
                  <li key={it.id}>
                    <Link
                      to="/settings"
                      search={{ section: it.id === "profile" ? undefined : it.id }}
                      aria-current={section === it.id ? "page" : undefined}
                      className={cn(
                        "flex h-8 items-center gap-2.5 rounded-md px-2 type-support outline-none focus-visible:ring-2 focus-visible:ring-ring",
                        section === it.id ? "bg-accent font-medium text-accent-foreground" : "text-foreground hover:bg-muted/60",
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
          {groups.length === 0 && <p className="px-2 text-sm text-muted-foreground">Nothing matches “{find}”.</p>}
        </nav>
        <div className="min-h-0 overflow-y-auto">
          <div className="mx-auto flex w-full max-w-4xl flex-col gap-4 p-6 pb-16">
            {SOURCE === "sample" && <div><SampleTag /></div>}
            {section === "profile" && <ProfileSection />}
            {section === "personas" && <PersonasSection />}
            {section === "region" && <RegionSection />}
            {section === "appearance" && <AppearanceSection />}
            {section === "notifications" && <NotificationsSection />}
            {section === "workspaces" && <WorkspacesSection />}
            {section === "rules" && <RulesSection />}
            {section === "upkeep" && <UpkeepSection />}
            {section === "accounts" && <AccountsSection />}
            {section === "access" && <AccessSection />}
            {section === "apps" && (
              <SettingsPage title="Agent apps" description="The agent apps found on this device, what each reads from the workspace, and how to connect the ones that aren't yet.">
                <AgentAppsSection app={app} onApp={(id) => navigate({ search: (prev) => ({ ...prev, app: id }), replace: true })} />
              </SettingsPage>
            )}
            {section === "costs" && <CostsSection />}
            {section === "device" && <DeviceSection />}
            {section === "about" && <AboutSection />}
            {LATER[section] && <Later section={section} />}
          </div>
        </div>
      </div>
    </Page>
  );
}
