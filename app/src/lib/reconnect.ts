// Reconnect (thread "Make Synapse sy gateway invisible", 2026-12-21): when an agent's gateway needs
// a service signed in again, the app asks once, in a dialog, and Reconnect opens that service's
// sign-in page in the default browser. That's the pattern Claude and other apps use when a
// session or a connection drops. The access process runs the sign-in (D210), so no token reaches
// the page. These are the dialog's rules and words, kept here so they can be tested without a
// browser.
import type { SigninNeed } from "./approvals.ts";
import { serviceName } from "./approvals.ts";

/** A need's key: the identity and when it was first seen, so a later need asks again. */
export const needKey = (n: Pick<SigninNeed, "identity" | "since">): string => `${n.identity}@${n.since}`;

/**
 * The need the dialog should show: the oldest one not put off with "Not now". A need put off
 * comes back only when it's seen again later (a new `since`), or from its notification.
 */
export function nextNeed(needs: SigninNeed[] | undefined, putOff: ReadonlySet<string>): SigninNeed | null {
  const open = [...(needs ?? [])].filter((n) => !putOff.has(needKey(n))).sort((a, b) => a.since - b.since);
  return open[0] ?? null;
}

/** The dialog's words for one need. */
export function reconnectWords(n: Pick<SigninNeed, "service" | "identity">): { title: string; body: string } {
  const name = serviceName(n.service);
  return {
    title: `Reconnect ${name}`,
    body: `${name} signed you out, so agents can't use it right now. Reconnect opens the ${name} sign-in page in your browser.`,
  };
}
