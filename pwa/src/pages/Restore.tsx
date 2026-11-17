// Restore from the recovery kit on the phone: SY-P8. Figma "Synapse — Stage L designs", page 09
// Phone, frame 8:10250. The fastest way in leads: scanning the kit's QR (the camera app opens this
// page from it too). Typing the 24 words and using the kit file follow. The words never leave the
// phone; the desktop that holds the kit signs the phone in, and every device is told.
//
// Built from Unicron's parts: AppLockup, FloatButton, Button, TextField, Banner, Icon. Scanning
// inside the page uses the browser's BarcodeDetector where it has one; where it doesn't (Safari),
// the camera app opens this page from the QR instead.
import brand from "../../../brand/brand.json";
import { AppLockup, Banner, Button, FloatButton, Icon, TextField } from "@unicron/ui";
import { useEffect, useRef, useState } from "react";
import { relayMailbox } from "../pair/mailbox.ts";
import { indexedDbVault, savePasskey, webAuthn } from "../pair/passkey.ts";
import { makeDeviceKeys, phoneHello, type DeviceKeys, type HelloBody } from "../pair/protocol.ts";
import { WORDS, counted, parseKit, restoreAnswer, restoreHello, type Kit, type Restored } from "../restore/kit.ts";
import { fail, localStore, lockedFor } from "../signin/attempts.ts";
import { checkKit } from "../signin/fleet.ts";

type Stage =
  | { at: "enter" }
  | { at: "waiting"; kit: Kit; relay: string; keys: DeviceKeys; me: HelloBody }
  | { at: "joined"; keys: DeviceKeys; restored: Restored; relay: string }
  | { at: "done"; mode: "wrapped" | "gated" }
  | { at: "ended"; title: string };

/** What the browser's BarcodeDetector offers, where there is one. */
type Detector = { detect(source: CanvasImageSource): Promise<{ rawValue: string }[]> };
const detectorClass = () => (globalThis as { BarcodeDetector?: new (o: { formats: string[] }) => Detector }).BarcodeDetector;

export function Restore() {
  const [stage, setStage] = useState<Stage>({ at: "enter" });
  const [typed, setTyped] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [noCamera, setNoCamera] = useState(false);
  const file = useRef<HTMLInputElement>(null);

  const start = async (text: string) => {
    setBusy(true);
    setError(null);
    try {
      // The attempt limit (LS16, L5.16): kits typed wrong count here; the relay counts the rest.
      const lockMs = lockedFor(localStore());
      if (lockMs > 0) throw new Error(`Sign-in is locked for ${Math.ceil(lockMs / 60_000)} more minutes after too many tries.`);
      let parsed;
      try {
        parsed = await parseKit(text);
      } catch (e) {
        fail(localStore());
        throw e;
      }
      const { kit, where } = parsed;
      const relay = where.relay ?? location.origin;
      // Only the live kit goes on: a kit for a retired fleet key is refused here, at once.
      await checkKit(relay, kit, where.workspace);
      const keys = await makeDeviceKeys();
      const me = await phoneHello(keys);
      await restoreHello(kit, me, relayMailbox(relay));
      setStage({ at: "waiting", kit, relay, keys, me });
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  // Opened from the kit's QR by the camera app: the kit is after `#`, and leaves the address bar
  // once read.
  useEffect(() => {
    if (!location.hash.startsWith("#1.")) return;
    const link = location.href;
    history.replaceState(null, "", location.pathname);
    void start(link);
  }, []);

  // Waiting for the desktop that holds the kit.
  useEffect(() => {
    if (stage.at !== "waiting") return;
    let stop = false;
    const look = async () => {
      try {
        const r = await restoreAnswer(stage.kit, stage.me, relayMailbox(stage.relay));
        if (!stop && r) setStage({ at: "joined", keys: stage.keys, restored: r, relay: stage.relay });
      } catch (e) {
        if (!stop) setError((e as Error).message);
      }
    };
    const t = setInterval(look, 2000);
    void look();
    return () => {
      stop = true;
      clearInterval(t);
    };
  }, [stage]);

  const n = counted(typed);
  useEffect(() => {
    if (stage.at === "enter" && n === WORDS && !busy) void start(typed);
    // Only a change in the count starts it, so a wrong 24 isn't retried on every keystroke.
  }, [n]);

  const close = () => setStage({ at: "ended", title: "Not restored." });

  const top = (
    <div className="flex h-12 items-center justify-between">
      <AppLockup name={brand.name} />
      {stage.at !== "done" && <FloatButton label="Close" icon="close" onClick={close} />}
    </div>
  );
  const title = (overline: string, heading: string, lead?: string) => (
    <div className="flex flex-col gap-2">
      <p className="type-overline text-text-label">{overline}</p>
      <h1 className="type-title text-text-body">{heading}</h1>
      {lead && <p className="type-body text-text-secondary">{lead}</p>}
    </div>
  );

  let body: React.ReactNode;
  let footer: React.ReactNode = null;
  if (stage.at === "enter") {
    body = (
      <>
        {title("Restore // Recovery kit", "Restore from your recovery kit", "Scan the QR code from your recovery kit, or type its 24 words.")}
        {scanning ? (
          <Scanner onRead={(text) => { setScanning(false); void start(text); }} onFail={() => { setScanning(false); setNoCamera(true); }} />
        ) : (
          <Button block loading={busy} onClick={() => (detectorClass() ? setScanning(true) : setNoCamera(true))}>
            <Icon name="qr-code" />
            Scan the kit’s QR code
          </Button>
        )}
        {noCamera && <p className="type-caption text-text-secondary">Open your camera app and point it at the kit’s QR code.</p>}
        <div className="flex flex-col gap-2">
          <p className="type-overline text-text-label">Or type the 24 words</p>
          <TextField
            multiline
            minRows={1}
            maxRows={6}
            label="Words, in order"
            helper={`${n} of ${WORDS}`}
            autoCapitalize="none"
            autoCorrect="off"
            autoComplete="off"
            spellCheck={false}
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
          />
        </div>
        <div className="flex flex-col gap-2">
          <p className="type-overline text-text-label">Or use the kit file</p>
          <input
            ref={file}
            type="file"
            accept=".html,.htm,.txt,.pdf,text/html,text/plain,application/pdf"
            className="hidden"
            onChange={async (e) => {
              const f = e.target.files?.[0];
              e.target.value = "";
              if (f) void start(await f.text());
            }}
          />
          <Button block variant="outline" loading={busy} onClick={() => file.current?.click()}>
            <Icon name="document" />
            Upload the kit file
          </Button>
        </div>
        <Banner tone="info" icon="security" title="This phone joins as a new device" body="Any device you still have gets an alert and 24 hours to undo." />
      </>
    );
  } else if (stage.at === "waiting") {
    body = title("Restore // Recovery kit", "Waiting for your computer", `Open ${brand.name} on the computer that holds your kit. This phone joins when it answers.`);
    footer = <Button block variant="outline" onClick={close}>Cancel</Button>;
  } else if (stage.at === "joined") {
    body = (
      <>
        {title("Restore // Recovery kit", `Restored with ${stage.restored.by.name}`, "Save a passkey to open the app with Face ID.")}
        <Banner tone="success" title="This phone joins as a new device" body="Every device you have was told." />
      </>
    );
    footer = (
      <Button block loading={busy} onClick={async () => {
        setBusy(true);
        setError(null);
        try {
          const vault = indexedDbVault();
          const mode = await savePasskey(webAuthn(brand.name), vault, stage.keys, `${brand.name} on this phone`);
          // The same record pairing keeps, which the phone app (L5.14) signs in with.
          await vault.set("roster", {
            you: stage.restored.you, by: stage.restored.by, roster: stage.restored.roster,
            relay: stage.restored.relayLink, pairedVia: stage.relay, workspace: null,
          });
          setStage({ at: "done", mode });
        } catch (e) {
          setError((e as Error).message);
        } finally {
          setBusy(false);
        }
      }}>Save passkey</Button>
    );
  } else if (stage.at === "done") {
    body = title("Restored", "This phone is back", `Face ID opens ${brand.name} from now on.`);
  } else {
    body = title("Restore", stage.title, "Open the kit’s QR code or type its words to try again.");
  }

  return (
    <div className="flex min-h-dvh flex-col bg-surface-ground px-4 pt-[max(env(safe-area-inset-top),16px)] pb-[max(env(safe-area-inset-bottom),16px)]">
      {top}
      <main className="flex flex-1 flex-col gap-6 pt-4">
        {error && <Banner tone="critical" title={error} />}
        {body}
      </main>
      {footer && <footer className="flex flex-col gap-3 pt-6">{footer}</footer>}
    </div>
  );
}

/** The camera, read with the browser's BarcodeDetector until a QR code shows. */
function Scanner({ onRead, onFail }: { onRead: (text: string) => void; onFail: () => void }) {
  const video = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    const Det = detectorClass();
    if (!Det) return onFail();
    const det = new Det({ formats: ["qr_code"] });
    let stream: MediaStream | null = null;
    let stop = false;
    void (async () => {
      try {
        stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" } });
        if (!video.current) return;
        video.current.srcObject = stream;
        await video.current.play();
        while (!stop) {
          const codes = await det.detect(video.current).catch(() => []);
          if (codes[0]?.rawValue) return onRead(codes[0].rawValue);
          await new Promise((r) => setTimeout(r, 300));
        }
      } catch {
        if (!stop) onFail();
      }
    })();
    return () => {
      stop = true;
      stream?.getTracks().forEach((t) => t.stop());
    };
  }, [onRead, onFail]);
  return <video ref={video} className="aspect-square w-full bg-surface-raised object-cover" muted playsInline aria-label="The camera, looking for the kit’s QR code" />;
}
