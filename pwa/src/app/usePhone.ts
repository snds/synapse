// The phone app's state (Stage L item L5.14): locked until one passkey touch opens the device keys
// (X15a), then a round with the relay every few seconds while the app is on screen. What the hubs
// send is opened only here and kept only in memory (LS12); what is stored between visits is the
// read position, the trusted roster and the keys behind the passkey. The app locks itself after five
// minutes away, and every approval asks for its own touch.
import { useCallback, useEffect, useRef, useState } from "react";
import brand from "../../../brand/brand.json";
import { indexedDbVault, unlock as openKeys, webAuthn, type Authenticator, type Vault } from "../pair/passkey.ts";
import { b64uDecode, type DeviceKeys, type Entry, type RelayLink, type Sponsor } from "../pair/protocol.ts";
import { decide, type PhoneAsk, type PhoneVerdict } from "../phone/decide.ts";
import { Offline, pushSub, relayClient, type RelayClient } from "../phone/relay.ts";
import { round } from "../phone/sync.ts";
import { fresh, queue, waiting, type View } from "../phone/view.ts";

/** What pairing stored (`pages/Pairing.tsx`). */
export type Paired = { you: Entry; by: Sponsor; roster: Entry[]; relay?: RelayLink | null; pairedVia?: string; workspace?: string | null };

/** How often the app asks the relay while it is on screen, in milliseconds. */
export const EVERY_MS = 5_000;
/** The app locks after this long away, in milliseconds. */
export const LOCK_AFTER_MS = 5 * 60_000;
const VIEW_SLOT = "phone-view";
/** Whether alerts on the lock screen may name what waits (SY-P6's switch). */
export const DETAILS_SLOT = "lock-details";
/** The newest waiting ask's title, for the service worker when that switch is on. */
export const DETAIL_TEXT_SLOT = "lock-text";

export type Phase = "loading" | "unpaired" | "locked" | "open";

export type PhoneState = {
  phase: Phase;
  paired: Paired | null;
  view: View | null;
  /** When the relay was last reached; the view is what the hubs said then. */
  syncedAt: number | null;
  /** The relay can't be reached: since when. */
  offline: number | null;
  error: string | null;
  unlocking: boolean;
};

/** What is kept between visits: where each hub's stream was read to, and who is trusted. Never content. */
type Kept = { trusted: View["trusted"]; sent: number; hubs: Record<string, { n: number; cursor: number }> };

const keep = (v: View): Kept => ({
  trusted: v.trusted,
  sent: v.sent,
  hubs: Object.fromEntries(Object.values(v.hubs).map((h) => [h.device, { n: h.n, cursor: h.cursor }])),
});

function restore(p: Paired, k: Kept | undefined): View {
  const v = fresh({ device: p.you.device, key: p.you.key }, p.roster);
  if (!k) return v;
  const hubs: View["hubs"] = {};
  for (const [device, h] of Object.entries(k.hubs))
    hubs[device] = { device, name: "", n: h.n, cursor: h.cursor, told: -1, at: 0, heard: 0, gap: false, sessions: [], asks: [], devices: [], events: [] };
  return { ...v, trusted: { ...v.trusted, ...k.trusted }, sent: k.sent, hubs };
}

export function usePhone(
  opts: { vault?: Vault; auth?: Authenticator; relay?: (p: Paired, keys: DeviceKeys) => RelayClient; demo?: View; demoMode?: string | null } = {},
) {
  const vault = useRef(opts.vault ?? indexedDbVault()).current;
  const auth = useRef(opts.auth ?? webAuthn(brand.name)).current;
  const keys = useRef<DeviceKeys | null>(null);
  const relay = useRef<RelayClient | null>(null);
  const viewRef = useRef<View | null>(null);
  const busy = useRef(false);
  const [s, set] = useState<PhoneState>({ phase: "loading", paired: null, view: null, syncedAt: null, offline: null, error: null, unlocking: false });

  useEffect(() => {
    if (opts.demo) {
      viewRef.current = opts.demo;
      const paired = { you: { device: opts.demo.me.device, key: opts.demo.me.key }, workspace: "snds/workspace" } as Paired;
      const m = opts.demoMode;
      set((x) => ({
        ...x, paired, phase: m === "locked" ? "locked" : "open", view: m === "locked" ? null : opts.demo!,
        syncedAt: m === "offline" ? null : Date.now(), offline: m === "offline" ? Date.now() - 13 * 60_000 : null,
      }));
      return;
    }
    void vault
      .get("roster")
      .then((p) => set((x) => ({ ...x, phase: p ? "locked" : "unpaired", paired: (p as Paired) ?? null })))
      .catch(() => set((x) => ({ ...x, phase: "unpaired" })));
  }, [vault, opts.demo, opts.demoMode]);

  const lock = useCallback(() => {
    keys.current = null;
    relay.current = null;
    viewRef.current = null;
    set((x) => ({ ...x, phase: x.paired ? "locked" : "unpaired", view: null, syncedAt: null, offline: null, error: null }));
  }, []);

  /** One round with the relay. */
  const sync = useCallback(
    async (hello = false) => {
      const k = keys.current;
      const r = relay.current;
      let v = viewRef.current;
      if (!k || !r || !v || busy.current) return;
      busy.current = true;
      try {
        const out = await round(r, k, v, hello);
        v = out.view;
        if (viewRef.current) viewRef.current = v;
        await vault.set(VIEW_SLOT, keep(v));
        if (await vault.get(DETAILS_SLOT)) await vault.set(DETAIL_TEXT_SLOT, waiting(v)[0]?.title ?? null);
        set((x) => (x.phase === "open" ? { ...x, view: v, syncedAt: Date.now(), offline: null, error: null } : x));
      } catch (e) {
        if (e instanceof Offline) set((x) => (x.phase === "open" ? { ...x, offline: x.offline ?? Date.now() } : x));
        else set((x) => (x.phase === "open" ? { ...x, error: (e as Error).message } : x));
      } finally {
        busy.current = false;
      }
    },
    [vault],
  );

  /** One passkey touch: the device keys, then the first round. */
  const unlock = useCallback(async () => {
    const p = s.paired;
    if (!p) return;
    set((x) => ({ ...x, unlocking: true, error: null }));
    try {
      const k = await openKeys(auth, vault);
      const base = p.relay?.urls[0] ?? p.pairedVia;
      if (!base || !p.relay?.workspace) throw new Error("This phone has no relay to reach. Pair it again from your Mac.");
      keys.current = k;
      relay.current = opts.relay
        ? opts.relay(p, k)
        : relayClient({ base, workspace: p.relay.workspace, device: p.you.device, sign: k.sign.privateKey });
      viewRef.current = restore(p, (await vault.get(VIEW_SLOT)) as Kept | undefined);
      set((x) => ({ ...x, phase: "open", unlocking: false, view: viewRef.current }));
      void sync(true);
    } catch (e) {
      set((x) => ({ ...x, unlocking: false, error: (e as Error).message }));
    }
  }, [auth, vault, s.paired, sync, opts]);

  // While open and on screen: a round every few seconds, and at once on coming back.
  useEffect(() => {
    if (s.phase !== "open") return;
    let away: number | null = null;
    const tick = () => {
      if (document.visibilityState === "visible") void sync();
    };
    const t = setInterval(tick, EVERY_MS);
    const vis = () => {
      if (document.visibilityState === "hidden") away = Date.now();
      else if (away !== null && Date.now() - away > LOCK_AFTER_MS) lock();
      else {
        away = null;
        void sync();
      }
    };
    document.addEventListener("visibilitychange", vis);
    return () => {
      clearInterval(t);
      document.removeEventListener("visibilitychange", vis);
    };
  }, [s.phase, sync, lock]);

  /** Answers one ask. An approval asks for its own passkey touch first (SY-P5). */
  const answer = useCallback(
    async (hub: string, ask: PhoneAsk, verdict: PhoneVerdict) => {
      const k = keys.current;
      const v = viewRef.current;
      const p = s.paired;
      if (!k || !v || !p) throw new Error("Unlock first.");
      if (verdict === "approve") await openKeys(auth, vault);
      const d = await decide({ device: p.you.device, key: p.you.key, sign: k.sign.privateKey }, hub, ask, verdict);
      viewRef.current = queue(v, d);
      set((x) => ({ ...x, view: viewRef.current }));
      await sync();
    },
    [auth, vault, s.paired, sync],
  );

  /** Turns on alerts for this phone: the browser's push subscription, given to the relay. */
  const enablePush = useCallback(async () => {
    const r = relay.current;
    if (!r) throw new Error("Unlock first.");
    if (!("serviceWorker" in navigator) || !("PushManager" in window)) throw new Error("Add this app to your Home Screen first, then turn alerts on.");
    if ((await Notification.requestPermission()) !== "granted") throw new Error("Alerts are off in this phone's settings.");
    const reg = await navigator.serviceWorker.register("/sw.js");
    await navigator.serviceWorker.ready;
    const key = b64uDecode(await r.pushKey());
    const sub = (await reg.pushManager.getSubscription()) ?? (await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key }));
    await r.subscribe(pushSub(sub));
  }, []);

  const setDetails = useCallback(
    async (on: boolean) => {
      await vault.set(DETAILS_SLOT, on);
      await vault.set(DETAIL_TEXT_SLOT, on && viewRef.current ? (waiting(viewRef.current)[0]?.title ?? null) : null);
    },
    [vault],
  );

  return { ...s, unlock, lock, sync, answer, enablePush, setDetails, vault };
}
