// The fallback sign-in page's calls to the relay (Stage L item L5.16; D260): what it offers here,
// single sign-on, and the attempt limit (LS16). None of these is signed: this device has no key
// the relay knows yet. Written up in `docs/model/sign-in.md`.

/** Where this address stands against the limit. */
export type Lock = { locked: boolean; seconds: number; left: number };
export type About = { v: number; sso: { name: string; kind: "cloudflare" | "oidc" } | null; lock: Lock };
export type SsoStatus = { state: "waiting" | "signed-in" | "refused"; who: string | null };

const base = (relay: string) => relay.replace(/\/+$/, "");

async function answer<T>(r: Response): Promise<T> {
  if (r.ok) return (await r.json()) as T;
  const why = await r.json().then((j: { error?: string }) => j.error).catch(() => null);
  throw new Error(why ?? `The relay said no (${r.status}).`);
}

export async function about(relay: string, fetcher: typeof fetch = fetch): Promise<About> {
  return answer<About>(await fetcher(`${base(relay)}/v1/signin`));
}

/** Starts single sign-on for a request: the sign-in service's address to open, and a handle. */
export async function ssoStart(relay: string, link: string, fetcher: typeof fetch = fetch): Promise<{ url: string; handle: string }> {
  return answer(await fetcher(`${base(relay)}/v1/signin/sso/start`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ link }),
  }));
}

export async function ssoStatus(relay: string, handle: string, fetcher: typeof fetch = fetch): Promise<SsoStatus> {
  return answer(await fetcher(`${base(relay)}/v1/signin/sso/status/${encodeURIComponent(handle)}`));
}
