// The phone web app (Stage L item L5.14; plan 18 §6.5 "The phone surface"): a viewer and an
// approver, never a copy of the workspace. Figma "Synapse — Stage L designs", page 09 Phone: SY-P3
// Home (8:4720), SY-P4 Sessions (8:4986), SY-P5 Approval detail (8:6988), SY-P6 Alerts (8:7068),
// SY-P7 Devices (8:7164); page 10 States: SY-S08 scrolled, S09 status sheet, S10 offline, S11
// locked. Built from Unicron's phone frame: the floating top and bottom rows, the status strip,
// the scrolled form and the scroll edges are the frame's own (S08).
//
// Two parts of the frames aren't here, on purpose: the search and chat buttons beside the tab bar
// (the phone has no search or chat to open), and the Sessions rows' swipe actions, Resume and Hand
// off, which act only from a desktop (the phone's key may see and approve, nothing else: LS14).
import brand from "../../../brand/brand.json";
import {
  AppFrame, AppFrameAccessory, AppFrameBottomRow, AppFrameColumn, AppFrameMain, AppFramePageHead, AppFrameTopRow,
  AppLockup, Banner, Button, FieldRow, FilterChip, FilterChipGroup, FloatButton, Icon, ListRow, NeedsYou, SectionHeader, Sheet,
  SheetBody, SheetContent, SheetHeader, SheetOverline, SheetTitle, TabBar, TabBarItem, ToggleRow,
} from "@unicron/ui";
import { useEffect, useMemo, useState } from "react";
import { alerts, devices, sessions, waiting, type AskOf, type SessionOf, type View } from "../phone/view.ts";
import { demoView } from "./demo.ts";
import { ApprovalSheet, StatusSheet } from "./sheets.tsx";
import { SignIn } from "../pages/SignIn.tsx";
import { DETAILS_SLOT, usePhone } from "./usePhone.ts";
import { ago, appName, count3, day, hhmm, sessionTitle, status, when } from "./words.ts";

export type Tab = "home" | "sessions" | "alerts" | "devices";
const TABS: { id: Tab; label: string; icon: "dashboard" | "flow" | "notification" | "laptop"; path: string }[] = [
  { id: "home", label: "Home", icon: "dashboard", path: "/" },
  { id: "sessions", label: "Sessions", icon: "flow", path: "/sessions" },
  { id: "alerts", label: "Alerts", icon: "notification", path: "/alerts" },
  { id: "devices", label: "Devices", icon: "laptop", path: "/devices" },
];
const tabOf = (path: string): Tab => TABS.find((t) => t.path !== "/" && path.startsWith(t.path))?.id ?? "home";

/** Alerts read on this phone, by id (a convenience: kept in this browser only). */
function useRead(): [Set<string>, (ids: string[]) => void] {
  const [read, setRead] = useState<Set<string>>(() => {
    try {
      return new Set(JSON.parse(localStorage.getItem("sy-read") ?? "[]") as string[]);
    } catch {
      return new Set();
    }
  });
  const mark = (ids: string[]) =>
    setRead((r) => {
      const n = new Set([...r, ...ids]);
      try {
        localStorage.setItem("sy-read", JSON.stringify([...n].slice(-500)));
      } catch {
        // Private mode: read marks last this visit only.
      }
      return n;
    });
  return [read, mark];
}

/** `npm run dev` at `/?demo`: the screens with a view like the designs'. Never in a build. */
const DEMO = import.meta.env.DEV && new URLSearchParams(location.search).has("demo") ? demoView() : undefined;
const DEMO_MODE = DEMO ? new URLSearchParams(location.search).get("demo") : null;

export function PhoneApp() {
  const phone = usePhone({ demo: DEMO, demoMode: DEMO_MODE });
  const [tab, setTab] = useState<Tab>(() => tabOf(location.pathname));
  useEffect(() => {
    const pop = () => setTab(tabOf(location.pathname));
    addEventListener("popstate", pop);
    return () => removeEventListener("popstate", pop);
  }, []);
  const go = (t: Tab) => {
    const path = TABS.find((x) => x.id === t)!.path;
    if (location.pathname !== path) history.pushState(null, "", path);
    setTab(t);
  };

  if (phone.phase === "loading") return <div className="min-h-dvh bg-surface-ground" />;
  // Not paired: the fallback sign-in page (SY-P9, L5.16) is the first screen. In the installed app
  // too, where a pairing done in the browser may not have carried over.
  if (phone.phase === "unpaired") return <SignIn />;
  if (phone.phase !== "open" || !phone.view) {
    return <Locked busy={phone.unlocking} error={phone.error} onUnlock={() => void phone.unlock()} />;
  }
  return <Open phone={phone} view={phone.view} tab={tab} go={go} />;
}

/** SY-S11: locked. Nothing live shows: no tab bar, no strip. */
function Locked({ busy, error, onUnlock }: { busy: boolean; error: string | null; onUnlock: () => void }) {
  return (
    <div className="flex min-h-dvh flex-col bg-surface-ground px-4 pt-[max(env(safe-area-inset-top),16px)] pb-[max(env(safe-area-inset-bottom),16px)]">
      <div className="flex h-12 items-center">
        <AppLockup name={brand.name} />
      </div>
      <main className="flex flex-1 flex-col justify-center gap-4">
        <Icon name="locked" size={32} />
        <h1 className="type-title text-text-body">Locked</h1>
        <p className="type-body text-text-secondary">Unlock to see sessions and approvals.</p>
        {error && <Banner tone="critical" title={error} />}
        <Button block loading={busy} onClick={onUnlock}>Unlock with Face ID</Button>
        {/* The passkey path failed: the fallback sign-in page (L5.16). */}
        {error && <Button block variant="outline" onClick={() => location.assign("/signin")}>Other ways to sign in</Button>}
        <p className="type-caption text-text-secondary">Locks after 5 minutes away. Change this on your Mac in Settings › Security.</p>
      </main>
    </div>
  );
}

type Phone = ReturnType<typeof usePhone>;

function Open({ phone, view, tab, go }: { phone: Phone; view: View; tab: Tab; go: (t: Tab) => void }) {
  const [ask, setAsk] = useState<AskOf | null>(null);
  const [peek, setPeek] = useState<SessionOf | null>(null);
  const [settings, setSettings] = useState(false);
  const [read, markRead] = useRead();
  const all = useMemo(() => sessions(view), [view]);
  const asks = useMemo(() => waiting(view), [view]);
  const alertList = useMemo(() => alerts(view), [view]);
  const offline = phone.offline !== null;
  const live = all.find((s) => !s.ended && s.state === "active");
  const asOf = phone.syncedAt ?? phone.offline ?? Date.now();

  const openSession = (s: SessionOf) => {
    setPeek(null);
    const a = asks.find((x) => x.hub === s.hub && x.session === s.id);
    if (a) setAsk(a);
    else go("sessions");
  };

  return (
    <AppFrame layout="phone">
      <AppFrameTopRow
        lockup={<AppLockup name={brand.name} />}
        actions={<FloatButton label="Settings" icon="settings" size="l" onClick={() => setSettings(true)} />}
      />
      {offline ? (
        <AppFrameAccessory meta={`Offline // as of ${hhmm(asOf / 1000)}`} title="Your Macs keep working." />
      ) : live ? (
        <AppFrameAccessory
          tone="live"
          meta={`${appName(live.surface)} // ${live.machine} // ${hhmm(live.started)}`}
          title={`${sessionTitle(live)} in ${live.project}`}
          onOpen={() => setPeek(live)}
          openLabel="Open the running session"
        />
      ) : null}
      <AppFrameBottomRow
        tabs={
          <TabBar label="Sections" value={tab} onValueChange={(v) => go(v as Tab)}>
            {TABS.map((t) => (
              <TabBarItem key={t.id} value={t.id} icon={t.icon} label={t.label} />
            ))}
          </TabBar>
        }
      />
      <AppFrameMain>
        <AppFrameColumn>
          <div className="flex flex-col gap-4 pb-16">
            {phone.error && !offline && <Banner tone="critical" title={phone.error} />}
            {tab === "home" && <Home phone={phone} view={view} all={all} asks={asks} offline={offline} asOf={asOf} onAsk={setAsk} onSession={openSession} />}
            {tab === "sessions" && <Sessions all={all} onSession={openSession} />}
            {tab === "alerts" && <Alerts list={alertList} read={read} markRead={markRead} onAsk={setAsk} phone={phone} />}
            {tab === "devices" && <Devices view={view} asks={asks} onAsk={setAsk} />}
          </div>
        </AppFrameColumn>
      </AppFrameMain>
      <ApprovalSheet
        ask={ask}
        session={ask?.session ? all.find((s) => s.hub === ask.hub && s.id === ask.session)?.title ?? undefined : undefined}
        offline={offline}
        onClose={() => setAsk(null)}
        onAnswer={(a, v) => phone.answer(a.hub, a, v)}
      />
      <StatusSheet session={peek} onClose={() => setPeek(null)} onOpen={openSession} />
      <SettingsSheet open={settings} onOpenChange={setSettings} phone={phone} />
    </AppFrame>
  );
}

/** SY-P3: does anything need me, and is everything still running? SY-S10 when the relay is gone. */
function Home({
  phone, view, all, asks, offline, asOf, onAsk, onSession,
}: {
  phone: Phone; view: View; all: SessionOf[]; asks: AskOf[]; offline: boolean; asOf: number;
  onAsk: (a: AskOf) => void; onSession: (s: SessionOf) => void;
}) {
  const [later, setLater] = useState<string | null>(null);
  const first = asks.find((a) => a.id !== later);
  const liveOnes = all.filter((s) => !s.ended);
  const ds = devices(view);
  const workspace = (phone.paired?.workspace ?? brand.name).toUpperCase();
  const syncedSecs = Math.max(0, ...Object.values(view.hubs).map((h) => h.heard / 1000));
  return (
    <>
      <AppFramePageHead title="Home" overline={`${workspace} // ${offline ? `AS OF ${hhmm(asOf / 1000)}` : day(Date.now())}`} />
      {offline && (
        <Banner
          tone="critical"
          title="Can't reach the relay"
          body={`Offline. Showing what ${brand.name} knew at ${hhmm(asOf / 1000)}.`}
          action={<Button size="sm" variant="outline" onClick={() => void phone.sync()}>Try again</Button>}
        />
      )}
      {first && (
        <NeedsYou
          title={`${first.kind === "undo-join" ? "1 device joined" : "1 approval waiting"} // ${first.kind === "undo-join" ? brand.name : (first.app ?? first.hubName)}`}
          more={asks.length - 1 || undefined}
          body={
            first.kind === "undo-join"
              ? `${first.title}. Undo it until ${hhmm(first.deadline)}.`
              : `${first.app ?? first.hubName} wants to ${first.title.charAt(0).toLowerCase()}${first.title.slice(1)}. It runs out at ${hhmm(first.deadline)}.`
          }
          action={<Button variant="needs-you" disabled={offline} onClick={() => onAsk(first)}>Review</Button>}
          secondaryAction={<Button variant="needs-you-text" onClick={() => setLater(first.id)}>Later</Button>}
        />
      )}
      <div className="flex flex-col">
        <SectionHeader title="Live sessions" count={count3(liveOnes.length)} inset />
        {liveOnes.slice(0, 4).map((s) => (
          <SessionRow key={`${s.hub}:${s.id}`} s={s} onOpen={onSession} />
        ))}
      </div>
      <FieldRow label="Sync" inset>
        {ds.length ? `${ds.filter((d) => d.scope === "full").length} devices · ${syncedSecs ? ago(syncedSecs) : "not yet"}` : "Waiting for your Mac"}
      </FieldRow>
    </>
  );
}

function SessionRow({ s, onOpen }: { s: SessionOf; onOpen: (s: SessionOf) => void }) {
  const st = status(s);
  return (
    <ListRow
      title={sessionTitle(s)}
      meta={`${appName(s.surface)} // ${s.machine}`}
      status={st.word}
      tone={st.live ? "live" : "neutral"}
      onClick={() => onOpen(s)}
    />
  );
}

/** SY-P4: who is doing what, on which machine. A swipe never approves. */
function Sessions({ all, onSession }: { all: SessionOf[]; onSession: (s: SessionOf) => void }) {
  const [which, setWhich] = useState<"live" | "ended">("live");
  const [machine, setMachine] = useState<string | null>(null);
  const machines = [...new Set(all.map((s) => s.machine))];
  const liveN = all.filter((s) => !s.ended).length;
  const endedN = all.length - liveN;
  const shown = all.filter((s) => (which === "live" ? !s.ended : !!s.ended) && (!machine || s.machine === machine));
  const nextMachine = () => setMachine((m) => (m === null ? (machines[0] ?? null) : (machines[machines.indexOf(m) + 1] ?? null)));
  return (
    <>
      <AppFramePageHead title="Sessions" overline={`${liveN} live // ${endedN} ended today`} />
      <FilterChipGroup label="Show" value={which} onValueChange={(v) => setWhich(v as "live" | "ended")} action={<FilterChip kind="button" onClick={nextMachine}>{machine ?? "All machines"}</FilterChip>}>
        <FilterChip value="live">{`Live ${liveN}`}</FilterChip>
        <FilterChip value="ended">{`Ended today ${endedN}`}</FilterChip>
      </FilterChipGroup>
      <div className="flex flex-col">
        {/* No swipe actions: Resume and Hand off act from a desktop, and nothing is approved by a swipe. */}
        {shown.map((s) => (
          <SessionRow key={`${s.hub}:${s.id}`} s={s} onOpen={onSession} />
        ))}
        {!shown.length && <p className="type-body px-4 py-5 text-text-secondary">{which === "live" ? "No live sessions." : "None ended today."}</p>}
      </div>
    </>
  );
}

/** SY-P6: what happened while you were away, and what still asks something of you. */
function Alerts({
  list, read, markRead, onAsk, phone,
}: {
  list: ReturnType<typeof alerts>; read: Set<string>; markRead: (ids: string[]) => void; onAsk: (a: AskOf) => void; phone: Phone;
}) {
  const unread = list.filter((a) => !read.has(a.id)).length;
  const [details, setDetails] = useState(false);
  const [push, setPush] = useState<NotificationPermission | "none">(() => ("Notification" in globalThis ? Notification.permission : "none"));
  const [pushError, setPushError] = useState<string | null>(null);
  useEffect(() => {
    void phone.vault.get(DETAILS_SLOT).then((v) => setDetails(!!v));
  }, [phone.vault]);
  return (
    <>
      <AppFramePageHead title="Alerts" overline={`${unread} unread // today`} />
      {push !== "granted" && (
        <Banner
          tone="info"
          title="Alerts are off on this phone"
          body={pushError ?? undefined}
          action={
            <Button size="sm" variant="outline" onClick={() => void phone.enablePush().then(() => setPush("granted"), (e: Error) => setPushError(e.message))}>
              Turn on
            </Button>
          }
        />
      )}
      <div className="flex flex-col">
        {list.map((a) => (
          <ListRow
            key={a.id}
            layout="message"
            sender={a.sender}
            time={when(a.at)}
            subject={a.subject}
            preview={a.preview}
            unread={!read.has(a.id)}
            onClick={() => {
              markRead([a.id]);
              if (a.ask) onAsk(a.ask);
            }}
          />
        ))}
        {!list.length && <p className="type-body px-3 py-4 text-text-secondary">Nothing new.</p>}
      </div>
      <ToggleRow
        inset
        label="Details on the lock screen"
        description="Off: alerts say only “1 approval waiting”. Details open after Face ID."
        checked={details}
        onCheckedChange={(on) => {
          setDetails(on);
          void phone.setDetails(on);
        }}
      />
    </>
  );
}

/** SY-P7: is every device yours and in sync? A join you don't know can be undone for 24 hours. */
function Devices({ view, asks, onAsk }: { view: View; asks: AskOf[]; onAsk: (a: AskOf) => void }) {
  const joins = asks.filter((a) => a.kind === "undo-join");
  const ds = devices(view);
  return (
    <>
      <AppFramePageHead title="Devices" below={<p className="type-caption text-text-label">Pair or remove devices from a Mac or PC.</p>} />
      {joins.map((j) => (
        <Banner
          key={j.id}
          tone="info"
          icon="undo"
          title={`${j.title} ${when(j.asked) === "Yest." ? "yesterday" : "today"}`}
          body={`Not you? Undo it until ${hhmm(j.deadline)} ${when(j.deadline) === hhmm(j.deadline) ? "today" : "tomorrow"}.`}
          action={<Button size="sm" variant="outline" onClick={() => onAsk(j)}>Undo</Button>}
        />
      ))}
      <div className="flex flex-col">
        {ds.map((d) => (
          <ListRow
            key={d.device}
            title={d.me ? "This phone" : d.name}
            meta={d.me ? "Can see sessions, approve" : d.scope === "phone" ? "Phone // can see sessions, approve" : "Desktop"}
            status={d.me ? "This one" : d.seen ? `Synced ${ago(d.seen).replace(" ago", "")}` : "Not seen yet"}
            tone={!d.me && d.seen ? "live" : "neutral"}
          />
        ))}
      </div>
    </>
  );
}

function SettingsSheet({ open, onOpenChange, phone }: { open: boolean; onOpenChange: (o: boolean) => void; phone: Phone }) {
  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent side="bottom">
        <SheetHeader>
          <SheetOverline>{`${brand.name} // this phone`}</SheetOverline>
          <SheetTitle>Settings</SheetTitle>
        </SheetHeader>
        <SheetBody>
          <div className="flex flex-col gap-3 pb-4">
            <FieldRow label="Relay">{phone.paired?.relay?.urls[0] ?? phone.paired?.pairedVia ?? "—"}</FieldRow>
            <FieldRow label="This phone">{phone.paired?.you.device ?? "—"}</FieldRow>
            <Button block variant="outline" onClick={() => {
              onOpenChange(false);
              phone.lock();
            }}>Lock now</Button>
          </div>
        </SheetBody>
      </SheetContent>
    </Sheet>
  );
}

