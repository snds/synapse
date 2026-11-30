import { AppFrameInset, SectionHeader, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, SearchField, SettingsFrame, useAppFrame, type IconName, type SettingsSection as FrameSection } from "@unicron/ui";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { useState } from "react";
import { PlaceHead } from "@/shared/PlaceHead";
import { useShellParts } from "@/shell/actions";
import { useRailShown } from "@/shell/rail";
import { WaitingBlock } from "@/shell/WaitingBlock";
import { AboutSection } from "@/components/settings/AboutSection";
import { AccessSection } from "@/components/settings/AccessSection";
import { AccountsSection, DeviceSection } from "@/components/settings/ConnectionSections";
import { SigninsSection } from "@/components/settings/SigninsSection";
import { CostsSection } from "@/components/settings/CostsSection";
import { IntegrationsSection } from "@/components/settings/IntegrationsSection";
import { ConnectedAppsSection } from "@/components/settings/ConnectedAppsSection";
import { HelperSection } from "@/components/settings/HelperSection";
import { RegionSection } from "@/components/settings/RegionSection";
import { RulesSection, SourcesRows, UpkeepSection, WorkspacesSection } from "@/components/settings/WorkspaceSections";
import { AppearanceSection, NotificationsSection, ProfileSection } from "@/components/settings/YouSections";
import { SETTINGS_SECTIONS, type SettingsSection } from "@/lib/settings";

/** The sections whose screens come with later stages, and what each will hold (app plan, Screens). */
const LATER: Partial<Record<SettingsSection, { stage: string; what: string }>> = {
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

/** The device group by the device's own kind of name (decisions §5: "This Mac", never "This device"). */
function deviceGroup(): string {
  const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;
  return /Mac/.test(ua) ? "This Mac" : /Windows/.test(ua) ? "This PC" : "This computer";
}

/** The places that sit at the top of "You" (cross-app decisions §8; Y-29): they open their own place. */
const YOU_PLACES = [
  { value: "personas", label: "Personas", icon: "user--multiple", to: "/personas" },
  { value: "agents", label: "Agents", icon: "bot", to: "/agents" },
] as const;

/**
 * Settings (D150; Y-29 on Unicron's SettingsFrame): everything about you, the workspace, its
 * connections and this device that a person can change by hand. A section list of 204 beside one
 * content column up to 720 on a desktop; on a phone and at medium width the list, each section
 * pushed. "You" starts with Personas and Agents, places of their own, so a phone reaches them
 * from the top-right button's screen. Where each value applies is on the value (D149).
 */
export function SettingsView() {
  const { section: chosen } = useSearch({ from: "/settings" });
  const navigate = useNavigate({ from: "/settings" });
  const frame = useAppFrame();
  const stacked = frame.phone || frame.layout === "medium";
  // Beside an open section on a desktop, the section's own title is the big heading; the list's
  // name is a quiet overline over it (still the page's one h1), so two large titles don't compete.
  // Where the sidebar is its rail, the head stays the place's head: there it is how you switch workspace.
  const { collapsed } = useShellParts();
  const rail = useRailShown(collapsed);
  const quietHead = frame.split && !frame.phone && !rail;
  // On a phone and at medium width no section is the list itself; on a desktop Workspace shows,
  // the drawn Settings screen (Y-29: it opens first).
  const section: SettingsSection | null = chosen ?? (stacked ? null : "workspaces");
  const [find, setFind] = useState("");
  const q = find.trim().toLowerCase();
  const device = deviceGroup();
  const all: (FrameSection & { keywords: string })[] = [
    ...YOU_PLACES.map((p) => ({ value: p.value, label: p.label, icon: p.icon as IconName, group: "You", keywords: p.value })),
    ...SETTINGS_SECTIONS.flatMap((g) => g.items.map((i) => ({ value: i.id, label: i.label, icon: i.icon, group: g.group === "This device" ? device : g.group, keywords: i.keywords }))),
  ];
  const sections = all.filter((i) => !q || i.label.toLowerCase().includes(q) || i.keywords.includes(q) || (i.group ?? "").toLowerCase().includes(q));
  const open = (value: string | null) => {
    const place = YOU_PLACES.find((p) => p.value === value);
    if (place) return void navigate({ to: place.to });
    // On a desktop each section replaces the last; where it is pushed, it adds a step back.
    void navigate({ search: (prev) => ({ ...prev, section: value === null || (value === "workspaces" && !stacked) ? undefined : (value as SettingsSection), tab: undefined, details: undefined }), replace: !stacked });
  };
  return (
    <SettingsFrame
      sections={sections.map(({ keywords: _k, ...rest }) => rest)}
      value={section}
      onValueChange={open}
      // The needs-you block stands at the top of the content column, not in the narrow list's head.
      head={quietHead ? (
        <AppFrameInset>
          <h1 data-slot="settings-head" className="type-overline pb-8 text-text-label">Settings</h1>
        </AppFrameInset>
      ) : <PlaceHead title="Settings" waiting={false} />}
      search={<SearchField label="Find a setting" value={find} onValueChange={setFind} />}
      // On a phone, the drawn rows in their honest form above the full list (Y-29, "Phone").
      overview={<PhoneSources />}
    >
      {!frame.phone && section && (
        <AppFrameInset>
          <div className="pb-8 empty:hidden">
            <WaitingBlock />
          </div>
        </AppFrameInset>
      )}
      {section === "profile" && <ProfileSection />}
      {section === "region" && <RegionSection />}
      {section === "appearance" && <AppearanceSection />}
      {section === "notifications" && <NotificationsSection />}
      {section === "workspaces" && <WorkspacesSection />}
      {section === "rules" && <RulesSection />}
      {section === "upkeep" && <UpkeepSection />}
      {section === "connected" && <ConnectedAppsSection />}
      {section === "helper" && <HelperSection />}
      {section === "accounts" && <AccountsSection />}
      {section === "signins" && <SigninsSection />}
      {section === "access" && <AccessSection />}
      {section === "integrations" && <IntegrationsSection />}
      {section === "costs" && <CostsSection />}
      {section === "device" && <DeviceSection />}
      {section === "about" && <AboutSection />}
      {section && LATER[section] && <Later section={section} />}
      {q && sections.length === 0 && <p className="type-caption text-text-secondary">Nothing matches “{find}”.</p>}
    </SettingsFrame>
  );
}

/** Sources, the drawn rows a phone shows before the section list: the folder and the repo. */
function PhoneSources() {
  return (
    <AppFrameInset>
      <section aria-labelledby="settings-sources" className="flex flex-col pb-8">
        <SectionHeader id="settings-sources" title="Sources" />
        <SourcesRows size="stacked" />
      </section>
    </AppFrameInset>
  );
}
