// Pairing on the phone: SY-P1 (the landing after scanning the QR) and SY-P2 (the words, then a
// passkey). Figma "Synapse — Stage L designs", page 09 Phone, frames 8:2 and 8:105. Four steps:
// connect, Add to Home Screen, match the words, save a passkey. With no camera, the code under the
// Mac's QR is typed on a plain page first (not drawn; a Unicron Text Field and a Button).
//
// Built from Unicron's parts: AppLockup, FloatButton, Steps, FieldRow, Button, Badge, Banner. Two
// drawn parts aren't in Unicron's code library yet: the Safety Phrase (G11), here as four stacked
// Field Rows in the lead type, and the small step index the frames draw, here as Unicron's Steps.
import brand from "../../../brand/brand.json";
import { AppLockup, Badge, Banner, Button, FieldRow, FloatButton, Step, Steps, TextField } from "@unicron/ui";
import { useEffect, useRef, useState } from "react";
import { relayMailbox } from "../pair/mailbox.ts";
import { hasKeys, indexedDbVault, savePasskey, webAuthn } from "../pair/passkey.ts";
import {
  TTL_S, fromCode, join, makeDeviceKeys, parseLink, phoneHello, type Answer, type DeviceKeys, type Joining, type Mailbox, type Ticket,
} from "../pair/protocol.ts";

type Stage =
  | { at: "code" }
  | { at: "landing"; ticket: Ticket }
  | { at: "words"; joining: Joining; keys: DeviceKeys; matched: Date | null; answer: Answer | null }
  | { at: "done"; mode: "wrapped" | "gated" }
  | { at: "ended"; title: string };

const mmss = (s: number) => `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
const hhmm = (d: Date) => `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

/**
 * The page: from a QR's link, or a typed code when there was no camera. The fallback sign-in page
 * (L5.16) hands over here with `joined` once a desktop answered its request: the words come next.
 */
export function Pairing({ joined }: { joined?: { joining: Joining; keys: DeviceKeys } } = {}) {
  const [stage, setStage] = useState<Stage>(() => {
    if (joined) return { at: "words", joining: joined.joining, keys: joined.keys, matched: null, answer: null };
    try {
      return location.hash.startsWith("#1.") ? { at: "landing", ticket: parseLink(location.href) } : { at: "code" };
    } catch (e) {
      return { at: "ended", title: (e as Error).message };
    }
  });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // The secret is in the address after `#`: it leaves the address bar once read.
  useEffect(() => {
    if (location.hash) history.replaceState(null, "", location.pathname);
  }, []);
  const opened = useRef(Date.now());
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  const left = Math.max(0, TTL_S - Math.floor((now - opened.current) / 1000));
  const mailbox = useRef<Mailbox | null>(null);
  const box = (relay: string) => (mailbox.current ??= relayMailbox(relay));

  // While the words show, wait for the desktop's answer.
  useEffect(() => {
    if (stage.at !== "words" || stage.answer) return;
    let stop = false;
    const look = async () => {
      try {
        const a = await stage.joining.answer(box(stage.joining.ticket.relay));
        if (stop || !a) return;
        if (a.kind === "declined") setStage({ at: "ended", title: "Not paired. Nothing was shared." });
        else setStage({ ...stage, answer: a, matched: new Date() });
      } catch (e) {
        if (!stop) setError((e as Error).message);
      }
    };
    const t = setInterval(look, 1500);
    void look();
    return () => {
      stop = true;
      clearInterval(t);
    };
  }, [stage]);

  const close = () => setStage({ at: "ended", title: "Not paired." });

  const connect = async (ticket: Ticket) => {
    setBusy(true);
    setError(null);
    try {
      const keys = await makeDeviceKeys();
      const joining = await join(ticket, await phoneHello(keys), box(ticket.relay));
      setStage({ at: "words", joining, keys, matched: null, answer: null });
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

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

  const steps = (current: number) => (
    <Steps>
      {["Connect", "Add to Home Screen", "Match four words", "Save a passkey"].map((s, i) => (
        <Step key={s} title={i === 0 && desk ? `Connect to ${desk}` : s} status={i < current ? "done" : i === current ? "current" : "upcoming"} statusLabel={null} />
      ))}
    </Steps>
  );

  const desk = stage.at === "landing" ? stage.ticket.name : stage.at === "words" ? stage.joining.ticket.name : null;

  let body: React.ReactNode;
  let footer: React.ReactNode = null;
  if (stage.at === "code") {
    body = <CodeEntry busy={busy} onCode={async (code) => {
      setBusy(true);
      setError(null);
      try {
        await connect(await fromCode(code, location.origin));
      } catch (e) {
        setError((e as Error).message);
        setBusy(false);
      }
    }} />;
  } else if (stage.at === "landing") {
    body = (
      <>
        {title("Pairing // Step 1 of 4", `Pair this phone with ${desk}`, "This phone will show live sessions and let you approve requests.")}
        {steps(0)}
        <div className="flex flex-col">
          <FieldRow label="Mac">{desk ?? ""}</FieldRow>
          <FieldRow label="Workspace">{stage.ticket.workspace ?? ""}</FieldRow>
          <FieldRow label="This phone can">See sessions, approve</FieldRow>
        </div>
      </>
    );
    footer = (
      <>
        <Button block disabled={left === 0} loading={busy} onClick={() => void connect(stage.ticket)}>{`Connect to ${desk}`}</Button>
        <Button block variant="outline" onClick={close}>Not my Mac — cancel</Button>
        <p className="type-caption text-text-label">{left > 0 ? `Single use · expires in ${mmss(left)}` : "This code expired. Make a new one on the Mac."}</p>
      </>
    );
  } else if (stage.at === "words") {
    const matched = stage.answer?.kind === "welcome" ? stage.matched : null;
    body = (
      <>
        {title("Pairing // Step 3 of 4", "Do these words match your Mac?", `${desk} shows four words too. If they match, tap Matches on the Mac. If not, cancel.`)}
        <div className="flex flex-col gap-2">
          <p className="type-overline text-text-label">Check both screens show the same words</p>
          <div className="grid grid-cols-2 gap-x-2">
            {stage.joining.words.map((w, i) => (
              <FieldRow key={i} size="stacked" label={String(i + 1).padStart(2, "0")}><span className="type-lead text-text-body">{w}</span></FieldRow>
            ))}
          </div>
        </div>
        {matched && (
          <div className="flex items-center gap-2">
            <Badge tone="live">{`Matched on ${desk}`}</Badge>
            <span className="type-meta text-text-label">{hhmm(matched)}</span>
          </div>
        )}
        {matched && (
          <div className="flex flex-col gap-2">
            <p className="type-overline text-text-label">Step 4 // Save a passkey</p>
            <p className="type-subtitle text-text-body">{`Open ${brand.name} with Face ID`}</p>
            <p className="type-body text-text-secondary">Saved in iCloud Keychain or your password manager. Face ID opens the app.</p>
          </div>
        )}
      </>
    );
    footer = (
      <>
        <Button block disabled={!matched} loading={busy} onClick={async () => {
          setBusy(true);
          setError(null);
          try {
            const vault = indexedDbVault();
            const mode = await savePasskey(webAuthn(brand.name), vault, stage.keys, `${brand.name} on this phone`);
            if (stage.answer?.kind === "welcome") {
              const t = stage.joining.ticket;
              await vault.set("roster", {
                you: stage.answer.you, by: stage.answer.by, roster: stage.answer.roster,
                // Where the phone web app (L5.14) signs in, and the names it shows.
                relay: stage.answer.relayLink, pairedVia: t.relay, workspace: t.workspace,
              });
            }
            setStage({ at: "done", mode });
          } catch (e) {
            setError((e as Error).message);
          } finally {
            setBusy(false);
          }
        }}>Save passkey</Button>
        <Button block variant="outline" onClick={async () => {
          await stage.joining.cancel(box(stage.joining.ticket.relay)).catch(() => {});
          setStage({ at: "ended", title: "Not paired. Nothing was shared." });
        }}>Words don’t match — cancel</Button>
      </>
    );
  } else if (stage.at === "done") {
    body = title("Paired", "This phone is paired", `Face ID opens ${brand.name} from now on.`);
    footer = <Button block onClick={() => location.assign("/")}>{`Open ${brand.name}`}</Button>;
  } else {
    body = title("Pairing", stage.title, "Make a new code on the Mac to try again.");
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

/** No camera: the code under the Mac's QR, typed here. */
function CodeEntry({ busy, onCode }: { busy: boolean; onCode: (code: string) => void }) {
  const [code, setCode] = useState("");
  const [paired, setPaired] = useState(false);
  useEffect(() => {
    void hasKeys(indexedDbVault()).then(setPaired).catch(() => {});
  }, []);
  return (
    <form className="flex flex-col gap-6" onSubmit={(e) => {
      e.preventDefault();
      onCode(code);
    }}>
      <div className="flex flex-col gap-2">
        <p className="type-overline text-text-label">Pairing // Step 1 of 4</p>
        <h1 className="type-title text-text-body">Type the code from your Mac</h1>
        {paired && <p className="type-body text-text-secondary">This phone is paired already.</p>}
      </div>
      <TextField
        label="Code"
        autoComplete="one-time-code"
        autoCapitalize="characters"
        maxLength={9}
        placeholder="XXXX-XXXX"
        value={code}
        onChange={(e) => setCode(e.target.value)}
      />
      <Button block type="submit" loading={busy}>Connect</Button>
    </form>
  );
}
