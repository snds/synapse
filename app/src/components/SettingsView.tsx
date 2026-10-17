import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, Icon, Input, Switch } from "@unicron/ui";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Page, SampleTag } from "@/components/Page";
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

/** Settings: region and formats, starting at login, and security. */
export function SettingsView() {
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
    <Page place="settings" inspectorLabel="Settings">
      <div className="mx-auto flex w-full max-w-2xl flex-col gap-7 p-6">
        {SOURCE === "sample" && <SampleTag />}
        {s && (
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
                <Button type="submit" size="sm" disabled={setRegion.isPending}>Use</Button>
                {s.region_setting && (
                  <Button type="button" size="sm" variant="ghost" onClick={() => setRegion.mutate(null)}>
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
    </Page>
  );
}
