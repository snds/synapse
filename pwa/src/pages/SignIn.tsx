// The fallback sign-in page: SY-P9. Figma "Synapse — Stage L designs", page 09 Phone, frame
// 8:10299 (D260, LS16). Shown when this device isn't paired, or the passkey path failed. Three
// ways in, none of them a password:
//   01 single sign-on (Cloudflare Access, or the relay owner's OpenID Connect provider);
//   02 a QR code that a desktop reads (or a paired device hands on), then the four words;
//   03 the recovery kit, which opens SY-P8.
// The QR is a sign-in request (`signin/request.ts`); once a desktop answers it, this page hands
// over to pairing's own words-and-passkey screen (SY-P2).
//
// Built from Unicron's parts: AppLockup, Button (and buttonVariants for the sign-on link), QrCode,
// Banner, Icon. The drawn QR Block (G10, size S) isn't in Unicron's code library yet: here it is
// Unicron's QrCode on the raised surface with its line under it, as SY-73 does.
import brand from "../../../brand/brand.json";
import { AppLockup, Banner, Button, Icon, QrCode, buttonVariants } from "@unicron/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { relayMailbox } from "../pair/mailbox.ts";
import { hasKeys, indexedDbVault, unlock, webAuthn } from "../pair/passkey.ts";
import { join, makeDeviceKeys, phoneHello, readOffer, type DeviceKeys, type Joining } from "../pair/protocol.ts";
import { relayClient } from "../phone/relay.ts";
import type { Paired } from "../app/usePhone.ts";
import { about, ssoStart, ssoStatus, type About, type SsoStatus } from "../signin/api.ts";
import { lockedFor, localStore } from "../signin/attempts.ts";
import { TTL_S, makeRequest, parseRequest, requestLink, ticketOf, type Request } from "../signin/request.ts";
import { Pairing } from "./Pairing.tsx";

const mmss = (s: number) => `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;

/** What this device calls itself in its request, as the desktop will list it. */
function deviceName(): string {
  const ua = navigator.userAgent;
  if (/iPhone/.test(ua)) return "iPhone";
  if (/iPad/.test(ua)) return "iPad";
  if (/Android/.test(ua)) return "Android phone";
  return "Browser";
}

type Sso = { url: string; handle: string; opened: boolean; status: SsoStatus | null };

export function SignIn() {
  // Opened from a QR that another device showed: this browser is the scanner, not the one signing in.
  const [scanned] = useState<Request | null>(() => {
    if (!location.hash.startsWith("#1.")) return null;
    try {
      return parseRequest(location.href);
    } catch {
      return null;
    }
  });
  useEffect(() => {
    if (location.hash) history.replaceState(null, "", location.pathname);
  }, []);
  if (scanned) return <Scanned request={scanned} />;
  return <Asking />;
}

/** This device asks to sign in. */
function Asking() {
  const relay = location.origin;
  const [request, setRequest] = useState<Request>(() => makeRequest(relay, deviceName()));
  const [made, setMade] = useState(Date.now());
  const [now, setNow] = useState(Date.now());
  const [info, setInfo] = useState<About | null>(null);
  const [sso, setSso] = useState<Sso | null>(null);
  const [joined, setJoined] = useState<{ joining: Joining; keys: DeviceKeys } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const keys = useRef<Promise<DeviceKeys> | null>(null);
  const looking = useRef(false);
  const mailbox = useRef(relayMailbox(relay));
  // Once someone acted on this request (single sign-on passed), it stays until it is answered.
  const held = sso?.status?.state === "signed-in";

  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  const left = Math.max(0, TTL_S - Math.floor((now - made) / 1000));

  // A fresh request when the last one runs out, unless single sign-on is carrying it.
  useEffect(() => {
    if (left > 0 || held || joined) return;
    setRequest(makeRequest(relay, deviceName()));
    setMade(Date.now());
    setSso(null);
  }, [left, held, joined, relay]);

  const refreshInfo = useCallback(() => {
    about(relay).then(setInfo).catch(() => setInfo(null));
  }, [relay]);
  useEffect(refreshInfo, [refreshInfo]);

  // Single sign-on is ready for each request, so the button is a plain link the browser opens.
  useEffect(() => {
    if (!info?.sso || info.lock.locked) return;
    let stop = false;
    ssoStart(relay, requestLink(request))
      .then((s) => !stop && setSso({ ...s, opened: false, status: null }))
      .catch((e) => !stop && setError((e as Error).message));
    return () => {
      stop = true;
    };
  }, [info?.sso, info?.lock.locked, relay, request]);

  // After the sign-on opened: how it went.
  useEffect(() => {
    if (!sso?.opened || sso.status?.state === "signed-in" || sso.status?.state === "refused") return;
    const t = setInterval(() => {
      ssoStatus(relay, sso.handle)
        .then((status) => {
          setSso((s) => (s && s.handle === sso.handle ? { ...s, status } : s));
          if (status.state === "refused") refreshInfo();
        })
        .catch(() => {});
    }, 2000);
    return () => clearInterval(t);
  }, [sso, relay, refreshInfo]);

  // Watching the meeting place for a desktop's answer to this request.
  useEffect(() => {
    if (joined) return;
    let stop = false;
    const look = async () => {
      if (looking.current) return;
      looking.current = true;
      try {
        const ticket = await readOffer(ticketOf(request), mailbox.current);
        keys.current ??= makeDeviceKeys();
        const k = await keys.current;
        const joining = await join(ticket, await phoneHello(k, request.name), mailbox.current);
        if (!stop) setJoined({ joining, keys: k });
      } catch (e) {
        // "No desktop is showing this code" until one answers; anything else is worth saying.
        if (!stop && !/No desktop/.test((e as Error).message)) setError((e as Error).message);
      } finally {
        looking.current = false;
      }
    };
    const t = setInterval(look, 1500);
    return () => {
      stop = true;
      clearInterval(t);
    };
  }, [request, joined]);

  if (joined) return <Pairing joined={joined} />;

  const localMs = lockedFor(localStore());
  const lockedS = Math.max(info?.lock.locked ? info.lock.seconds : 0, Math.ceil(localMs / 1000));
  const locked = lockedS > 0;
  const signedIn = sso?.status?.state === "signed-in" ? sso.status.who : null;
  const refused = sso?.status?.state === "refused";
  const notSetUp = "Not set up on this server.";
  const cloudflare = info?.sso?.kind === "cloudflare";

  return (
    <Shell>
      {error && <Banner tone="critical" title={error} onDismiss={() => setError(null)} />}
      {locked && <Banner tone="critical" icon="locked" title={`Sign-in is locked for ${Math.ceil(lockedS / 60)} more minutes`} />}
      <div className="flex flex-col gap-2">
        <p className="type-overline text-text-label">Sign in // Phone not paired</p>
        <h1 className="type-title text-text-body">{`Sign in to ${brand.name}`}</h1>
        <p className="type-body text-text-secondary">The quick path didn’t work. Pick one way in.</p>
      </div>

      <section className="flex flex-col gap-2">
        <p className="type-overline text-text-label">01 // Single sign-on</p>
        {signedIn ? (
          <Banner tone="success" title={`Signed in as ${signedIn}`} body="Your computer shows four words to match." />
        ) : info?.sso && sso && !locked ? (
          <a
            className={buttonVariants({ variant: "outline", block: true })}
            href={sso.url}
            target="_blank"
            rel="noopener noreferrer"
            onClick={() => setSso((s) => (s ? { ...s, opened: true } : s))}
          >
            {cloudflare && <Icon name="security" />}
            {cloudflare ? "Continue with Cloudflare Access" : `Continue with ${info.sso.name}`}
          </a>
        ) : (
          <Button block variant="outline" disabled disabledReason={locked ? undefined : notSetUp}>
            <Icon name="security" />
            Continue with Cloudflare Access
          </Button>
        )}
        {refused && <p className="type-caption text-text-secondary">Not signed in. Try again or pick another way in.</p>}
        {!signedIn && (
          <Button block size="sm" variant="outline" disabled disabledReason={info?.sso && !cloudflare ? undefined : notSetUp}>
            Another sign-on (OIDC or SAML)
          </Button>
        )}
      </section>

      <section className="flex flex-col gap-2">
        <p className="type-overline text-text-label">02 // A device you already paired</p>
        <div className="flex items-start gap-4">
          <div className="flex w-[167px] shrink-0 flex-col items-center gap-3 border bg-surface-raised p-4">
            <QrCode value={requestLink(request)} label="QR code to sign this phone in from a paired device" size={135} />
            <p className="type-overline text-text-label">{held ? "Single use // waiting for your computer" : `Single use // expires in ${mmss(left)}`}</p>
          </div>
          <p className="type-body text-text-secondary">{`Scan this with ${brand.name} on your Mac or a paired phone, then match the four words.`}</p>
        </div>
      </section>

      <section className="flex flex-col gap-2">
        <p className="type-overline text-text-label">03 // Recovery kit</p>
        <Button block variant="outline" disabled={locked} onClick={() => location.assign("/restore")}>
          <Icon name="arrow--right" />
          Use your recovery kit
        </Button>
      </section>
    </Shell>
  );
}

/** Another device's QR, opened here: hand it to the desktops, or copy it for the Mac. */
function Scanned({ request }: { request: Request }) {
  const [paired, setPaired] = useState(false);
  const [state, setState] = useState<"ready" | "sent" | "copied">("ready");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    void hasKeys(indexedDbVault()).then(setPaired).catch(() => {});
  }, []);
  const link = requestLink(request);

  const send = async () => {
    setBusy(true);
    setError(null);
    try {
      const vault = indexedDbVault();
      const p = (await vault.get("roster")) as Paired | undefined;
      const base = p?.relay?.urls[0] ?? p?.pairedVia;
      if (!p || !base || !p.relay?.workspace) throw new Error("This phone has no relay to reach.");
      const k = await unlock(webAuthn(brand.name), vault);
      await relayClient({ base, workspace: p.relay.workspace, device: p.you.device, sign: k.sign.privateKey }).signinAsk?.(link);
      setState("sent");
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Shell>
      {error && <Banner tone="critical" title={error} />}
      <div className="flex flex-col gap-2">
        <p className="type-overline text-text-label">Sign in // Another device</p>
        <h1 className="type-title text-text-body">{`${request.name} asks to sign in`}</h1>
        <p className="type-body text-text-secondary">
          {state === "sent" ? `Sent. ${brand.name} on your Mac shows four words to match.` : state === "copied" ? `Copied. Paste it in ${brand.name} on your Mac.` : `Approve it from ${brand.name} on your Mac.`}
        </p>
      </div>
      {state === "ready" && (
        <div className="flex flex-col gap-3">
          {paired && <Button block loading={busy} onClick={() => void send()}>Send to my computers</Button>}
          <Button block variant="outline" onClick={async () => {
            try {
              await navigator.clipboard.writeText(link);
              setState("copied");
            } catch {
              setError("Copying isn’t allowed here.");
            }
          }}>
            <Icon name="copy" />
            Copy the sign-in link
          </Button>
        </div>
      )}
    </Shell>
  );
}

function Shell({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex min-h-dvh flex-col bg-surface-ground px-4 pt-[max(env(safe-area-inset-top),16px)] pb-[max(env(safe-area-inset-bottom),16px)]">
      <div className="flex h-12 items-center">
        <AppLockup name={brand.name} />
      </div>
      <main className="flex flex-1 flex-col gap-6 pt-4">{children}</main>
    </div>
  );
}
