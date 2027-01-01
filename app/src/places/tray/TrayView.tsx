// The tray popover (tray design, approved 2026-11-28; G1, G2, D1): drawn by the app in a small
// window of its own under the menu-bar icon. The main window opens only from here, a notification,
// or a link. One question (is everything fine?), one action per row, most urgent first.
import { leftUntil } from "@/lib/remedy";
import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import { invoke } from "@tauri-apps/api/core";
import { Button, Icon } from "@unicron/ui";
import { api, IN_APP, overviewQuery } from "@/lib/engine";
import { recover, serviceStateQuery } from "@/lib/service";
import { useNeedsYou } from "@/shared/hooks";
import { serviceDown } from "@/places/welcome/blocked";
import { useAppTheme } from "@/shell/Shell";
import type { HelperView } from "@/lib/helper";
import type { DigestView } from "@/generated/DigestView";
import { openWorkspace } from "@/lib/new-workspace";
import { workspaceName, type WorkspaceInfo } from "@/lib/connections";
import { linearEnding, rememberState, SEEN_STATES, stateWords, trayModel, type IconState, type SeenState, type TrayGo, type TrayModel, type TrayRow } from "./model";

const SEVERITY = ["critical", "high", "medium", "low", "info"] as const;

/** When the workspace was last read, on the person's clock (`7:00 AM`). */
/** Where this device remembers the last week it opened from the tray. */
const SEEN_WEEK = "sy.tray.week-seen";
const sameDay = (a: number, b: number) => new Date(a).toDateString() === new Date(b).toDateString();
const clock = (at: number) => new Date(at).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });

/** The day a sign-in ends, on the person's clock (`Dec 25`). */
const day = (at: number) => new Date(at).toLocaleDateString(undefined, { month: "short", day: "numeric" });

/** Opens the main window at a place (or the Ask first layer) and closes the popover. */
function open(go?: TrayGo) {
  if (!IN_APP || (go && "service" in go)) return;
  void invoke("tray_open", go === undefined ? {} : "ask" in go ? { ask: true } : { to: go.to, search: go.search ?? {} });
}

/** The icon follows what the popover says, so they never disagree (D4: one icon). */
function useIconState(icon: IconState, dot: "urgent" | "review" | null, words: string) {
  useEffect(() => {
    if (IN_APP) void invoke("tray_icon", { level: icon, dot, words }).catch(() => {});
  }, [icon, dot, words]);
}

function Mark({ tone }: { tone: TrayRow["tone"] }) {
  return (
    <span
      aria-hidden
      className={`size-2 shrink-0 rounded-full ${tone === "urgent" ? "bg-[var(--color-danger-text)]" : tone === "review" ? "bg-[var(--color-caution-text)]" : "bg-muted-foreground"}`}
    />
  );
}

function Row({ r, act }: { r: TrayRow; act: (go: TrayGo) => void }) {
  return (
    <li className="flex items-center gap-2.5 px-2.5 py-2">
      <Mark tone={r.tone} />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="type-body-strong">{r.title}</span>
        {r.detail && <span className="type-support truncate text-muted-foreground">{r.detail}</span>}
      </span>
      <Button variant={r.tone === "urgent" ? "default" : r.tone === "review" ? "secondary" : "ghost"} onClick={() => act(r.action.go)}>
        {r.action.label}
      </Button>
    </li>
  );
}

function MoreMenu({ close, check, paused, pause }: { close: () => void; check: () => void; paused: boolean; pause: (on: boolean) => void }) {
  const [quitting, setQuitting] = useState(false);
  const item = (label: string, run: () => void) => (
    <button type="button" role="menuitem" onClick={() => { close(); run(); }} className="flex h-8 w-full items-center rounded-lg px-2.5 text-left type-body hover:bg-accent">
      {label}
    </button>
  );
  return (
    <div role="menu" className="absolute right-3 top-11 z-10 flex w-48 flex-col rounded-xl border border-border bg-popover/85 p-1 shadow-lg backdrop-blur-xl">
      {item(`Open ${brand.name}`, () => open())}
      {item("Run checks now", check)}
      {item(paused ? "Resume now" : "Pause for 1 hour", () => pause(!paused))}
      {item("Lock", () => void api("lock").catch(() => {}))}
      <div role="separator" className="mx-2 my-1 h-px bg-border" />
      {item("Settings…", () => open({ to: "/settings" }))}
      <div role="separator" className="mx-2 my-1 h-px bg-border" />
      {/* G15: an honest Quit. It says what quitting stops, while the pointer is on it. */}
      <span onPointerEnter={() => setQuitting(true)} onPointerLeave={() => setQuitting(false)} onFocus={() => setQuitting(true)} onBlur={() => setQuitting(false)}>
        {item(`Quit ${brand.name}`, () => IN_APP && void invoke("tray_quit"))}
      </span>
      {quitting && <p className="type-support m-0 px-2.5 pb-1.5 text-muted-foreground">Quit stops checks and sync until you open {brand.name} again.</p>}
    </div>
  );
}

/** The seen states on this computer (G11); empty when storage can't be read. */
function readSeen(): Record<string, SeenState> {
  try {
    return JSON.parse(localStorage.getItem(SEEN_STATES) ?? "{}") as Record<string, SeenState>;
  } catch {
    return {};
  }
}

/**
 * G11: the workspace switcher in the header. Each workspace with its state as last seen here;
 * picking another opens it (the service moves to it), and the popover shows its state once read.
 */
function WorkspaceMenu({ list, seen, close, pick }: { list: WorkspaceInfo[]; seen: Record<string, SeenState>; close: () => void; pick: (w: WorkspaceInfo) => void }) {
  const item = (key: string, label: string, run: () => void, extra?: { checked?: boolean; detail?: string }) => (
    <button
      key={key}
      type="button"
      role={extra?.checked === undefined ? "menuitem" : "menuitemradio"}
      aria-checked={extra?.checked}
      onClick={() => { close(); run(); }}
      className="flex min-h-8 w-full items-center gap-2 rounded-lg px-2.5 py-1 text-left type-body hover:bg-accent"
    >
      {extra?.checked !== undefined && <Icon name={extra.checked ? "radio-button--checked" : "radio-button"} />}
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate">{label}</span>
        {extra?.detail && <span className="type-support truncate text-muted-foreground">{extra.detail}</span>}
      </span>
    </button>
  );
  return (
    <div role="menu" aria-label="Workspaces" className="absolute left-3 top-11 z-10 flex w-60 flex-col rounded-xl border border-border bg-popover/85 p-1 shadow-lg backdrop-blur-xl">
      {list.map((w) => item(w.path, w.name, () => pick(w), { checked: w.open, detail: stateWords(seen[w.path], w.open, clock) }))}
      <div role="separator" className="mx-2 my-1 h-px bg-border" />
      {item("new", "New workspace", () => open({ to: "/start" }))}
      {item("manage", "Manage workspaces", () => open({ to: "/settings", search: { section: "workspaces" } }))}
    </div>
  );
}

/** Keeps this workspace's state as last seen, for the switcher (G11). */
function useRememberState(path: string | undefined, dot: TrayModel["dot"], live: boolean) {
  useEffect(() => {
    if (!path || !live) return;
    try {
      localStorage.setItem(SEEN_STATES, JSON.stringify(rememberState(readSeen(), path, dot, Date.now())));
    } catch {
      // The switcher shows "Open it to check" for this one.
    }
  }, [path, dot, live]);
}

export function TrayView() {
  // The appearance setting, as the window applies it (stone, graphite or the system's).
  useAppTheme();
  const queries = useQueryClient();
  const overview = useQuery({ ...overviewQuery, refetchInterval: 30_000 });
  const service = useQuery(serviceStateQuery).data;
  // G5: the Linear sign-in, read hourly from the access process's record. No mirror set up, or no
  // access process, says nothing.
  const signin = useQuery({
    queryKey: ["linear.signin"],
    queryFn: () => api<{ signed_in: boolean; expires_at: number | null }>("linear.signin", {}),
    refetchInterval: 60 * 60_000,
    retry: false,
  }).data;
  const linear = linearEnding(signin, Date.now());
  // G6: the helper model, read hourly. Down only after a day without running.
  // Pause from More: it always ends by itself. Read every minute, so the popover returns on time.
  const pauseState = useQuery({ queryKey: ["pause_state"], queryFn: () => api<{ until: string | null }>("pause_state"), refetchInterval: 60_000, retry: false });
  const pause = (on: boolean) =>
    void api<{ until: string | null }>(on ? "pause" : "resume", on ? { minutes: 60 } : {})
      .then((v) => queries.setQueryData(["pause_state"], v))
      .catch(() => {});
  const pausedUntil = pauseState.data?.until ? Date.parse(pauseState.data.until) : null;
  // G16: on digest day, the week just closed, until it's opened on this device.
  const digest = useQuery({ queryKey: ["digest"], queryFn: () => api<DigestView>("digest"), refetchInterval: 60 * 60_000, retry: false }).data;
  const [seenWeek, setSeenWeek] = useState(() => { try { return localStorage.getItem(SEEN_WEEK); } catch { return null; } });
  const lastWeek = digest?.digests[0];
  const week = lastWeek?.issued && sameDay(Date.parse(lastWeek.issued), Date.now()) && lastWeek.issued !== seenWeek
    ? { fixed: lastWeek.cleared_count, added: lastWeek.new_count, waiting: lastWeek.waiting }
    : undefined;
  // G10: what upkeep did on its own today, read every ten minutes.
  const handled = useQuery({ queryKey: ["handled"], queryFn: () => api<{ count: number }>("handled"), refetchInterval: 10 * 60_000, retry: false }).data;
  const helper = useQuery({ queryKey: ["helper"], queryFn: () => api<HelperView>("helper"), refetchInterval: 60 * 60_000, retry: false }).data;
  // A service row's action runs here; the rest open the window.
  const act = (go: TrayGo) => ("service" in go ? void recover(queries, go.service).catch(() => {}) : open(go));
  const needs = useNeedsYou();
  const [menu, setMenu] = useState(false);
  const [wsMenu, setWsMenu] = useState(false);
  const worst = overview.data ? SEVERITY.find((s) => overview.data!.issues.some((i) => i.severity === s && !leftUntil(i, overview.data!))) ?? null : undefined;
  const m = trayModel({
    first: needs.first,
    rest: needs.rest,
    unreachable: !overview.data && serviceDown(overview.error),
    worst,
    checked: overview.dataUpdatedAt ? clock(overview.dataUpdatedAt) : undefined,
    name: brand.name,
    service: service?.state === "stopped" ? { state: "stopped", at: service.at ? clock(service.at) : undefined } : service,
    linear: linear && { day: day(linear.at), ended: linear.ended },
    helperDown: helper?.down === true,
    paused: pausedUntil && pausedUntil > Date.now() ? clock(pausedUntil) : undefined,
    week,
    handled: handled?.count,
  });
  // Opening the week clears it from the tray on this device.
  const actRow = (r: TrayRow) => {
    if (r.title === "This week" && lastWeek?.issued) {
      try { localStorage.setItem(SEEN_WEEK, lastWeek.issued); } catch { /* the row just stays */ }
      setSeenWeek(lastWeek.issued);
    }
    act(r.action.go);
  };
  // The tooltip says in words what the mark only hints at.
  useIconState(m.icon, m.dot, `${brand.name}: ${[m.title, m.rows[0]?.title].filter(Boolean).join(". ")}`);
  // Escape closes the popover, as a menu would.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (menu || wsMenu) { setMenu(false); setWsMenu(false); }
      else if (IN_APP) void invoke("tray_hide");
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [menu, wsMenu]);
  const path = overview.data?.workspace;
  useRememberState(path, m.dot, !!overview.data && !m.stopped);
  const workspaces = useQuery({ queryKey: ["workspaces", path], queryFn: () => api<WorkspaceInfo[]>("workspaces"), enabled: !!path, staleTime: 60_000 });
  const list = workspaces.data ?? [];
  const [switching, setSwitching] = useState<string | null>(null);
  const pick = (w: WorkspaceInfo) => {
    if (w.open) return;
    setSwitching(w.name);
    void openWorkspace(queries, w.path)
      .catch(() => open({ to: "/settings", search: { section: "workspaces" } }))
      .finally(() => setSwitching(null));
  };
  const workspace = switching ? `Opening ${switching}…` : path ? workspaceName(path) : undefined;
  return (
    <div className="relative flex h-screen flex-col overflow-hidden bg-background text-foreground">
      <header className="flex h-11 items-center gap-1 px-3">
        {list.length > 1 ? (
          <button type="button" aria-label={`Workspace: ${workspace}. Switch`} aria-expanded={wsMenu} onClick={() => { setMenu(false); setWsMenu((o) => !o); }} className="flex h-8 min-w-0 flex-1 items-center gap-1 rounded-full pl-1 pr-2 text-left hover:bg-accent">
            <span className="type-body-strong truncate">{workspace}</span>
            <Icon name="chevron--down" />
          </button>
        ) : (
          <span className="type-body-strong flex-1 truncate">{workspace ?? brand.name}</span>
        )}
        <button type="button" aria-label={`Open ${brand.name}`} onClick={() => open()} className="grid size-7 place-items-center rounded-full text-muted-foreground hover:bg-accent">
          <Icon name="launch" />
        </button>
        <button type="button" aria-label="More" aria-expanded={menu} onClick={() => { setWsMenu(false); setMenu((o) => !o); }} className="grid size-7 place-items-center rounded-full text-muted-foreground hover:bg-accent">
          <Icon name="overflow-menu--horizontal" />
        </button>
      </header>
      {wsMenu && <WorkspaceMenu list={list} seen={readSeen()} close={() => setWsMenu(false)} pick={pick} />}
      {menu && <MoreMenu close={() => setMenu(false)} check={() => void api("run_checks").catch(() => {}).finally(() => void overview.refetch())} paused={m.paused} pause={pause} />}
      <section aria-live="polite" className="flex items-center gap-3 px-4 pb-3 pt-1">
        {m.paused && (
          <button type="button" aria-label="Resume" onClick={() => pause(false)} className="grid size-10 shrink-0 place-items-center rounded-full bg-primary text-primary-foreground hover:bg-primary/90">
            <Icon name="play" />
          </button>
        )}
        <span className="flex min-w-0 flex-col">
          <h1 className="type-section-title m-0">{m.title}</h1>
          <p className="type-support m-0 text-muted-foreground">{m.sub}</p>
        </span>
      </section>
      <div role="separator" className="mx-3 h-px bg-border" />
      <div className="flex-1 overflow-y-auto p-2">
        {m.rows.length > 0 ? (
          <ul className="m-0 flex list-none flex-col divide-y divide-border rounded-xl border border-border p-0.5">
            {m.rows.map((r) => <Row key={`${r.title}-${r.action.label}`} r={r} act={act} />)}
          </ul>
        ) : null}
        {m.quiet.length > 0 ? (
          <ul className={`m-0 flex list-none flex-col divide-y divide-border rounded-xl border border-border p-0.5 ${m.rows.length ? "mt-2" : ""}`}>
            {m.quiet.map((r) => <Row key={r.title} r={r} act={() => actRow(r)} />)}
          </ul>
        ) : null}
        {m.handled && (
          <button type="button" onClick={() => open({ to: "/settings", search: { section: "upkeep" } })} className="type-support mt-1 flex h-8 w-full items-center gap-2 rounded-full px-2.5 text-left text-muted-foreground hover:bg-accent">
            <Icon name="clean" />
            <span className="flex-1">{m.handled}</span>
            <Icon name="chevron--right" />
          </button>
        )}
      </div>
    </div>
  );
}
