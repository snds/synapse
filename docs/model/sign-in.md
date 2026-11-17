# The fallback sign-in page

When the fast path fails, Synapse shows its own sign-in page: Stage L item L5.16, plan 18 §6.5, decision D260, security review LS16.
The fast path is scanning the Mac's pairing QR, then one Face ID touch on later visits.
The page shows when this device isn't paired, or when the passkey didn't open the app.
It works the same in the installed app as in the browser, so a pairing done in Safari that didn't carry over to the Home Screen app is fixed from inside the app.

Code: `pwa/src/pages/SignIn.tsx` (screen SY-P9) and `pwa/src/signin/`; `sy_relay::signin` (`relay/src/signin.rs`); `sy_hub::pair::Request` and `Offer::answering`; `pair_answer` in `sy_service::pairing`.

## Three ways in, no password

| Way | What happens | What it proves |
|---|---|---|
| **01 Single sign-on** | The relay runs the OpenID Connect sign-in with your provider. If you are on the owner's list, your device's sign-in request goes to your desktops | Who you are. It never adds a device by itself |
| **02 A device you already paired** | The page shows a QR code. A desktop reads it and answers. Both screens show four words, and you choose **Matches** on the desktop | That you hold a paired desktop |
| **03 Recovery kit** | Opens the restore page (SY-P8, [recovery-kit.md](recovery-kit.md)) | That you hold the live kit |

Every way ends as a pairing join or a kit restore.
Both record a join that every desktop lists with its 24-hour undo, and the phones see it on Devices.
So every success alerts every device (LS16).

## A device you already paired: the sign-in request

A sign-in request is a pairing code made the other way round.
The device that isn't paired makes a fresh one-time id and secret, and shows them as a QR code:

```
<relay>/signin#1.<base64url of {"r": relay, "i": id, "s": secret, "n": device name}>
```

The part after `#` never reaches the relay that serves the page.
A new request replaces it every 2 minutes.

1. A desktop reads the QR. The service's `pair_answer` takes the link (scanned or pasted), checks it names this desktop's relay, and calls `Offer::answering`.
2. The desktop leaves its sealed offer in the pairing meeting place under the request's id, sealed with the request's secret. This is exactly what it does for a typed code.
3. The device has been watching that mailbox. It opens the offer and answers with pairing's own `join`.
4. Both screens show the four words. The person chooses **Matches** on the desktop. The device saves a passkey (SY-P2).

The request grants nothing on its own: only a desktop's **Matches** adds a device, with the `phone` scope.
A replayed answer is refused, and an unanswered request expires after 2 minutes, as a pairing code does.

**A paired phone that scans it.** The phone's camera opens `/signin#1.…` in the browser.
If that browser holds the phone's keys, **Send to my computers** unlocks them with Face ID and hands the request to the desktops (`POST /v1/signin/ask`, signed by the phone).
Otherwise the page offers **Copy the sign-in link**, to paste on the Mac.

## Single sign-on

For people whose server sits behind Cloudflare Access or another sign-in service.
It is on a home relay only, and only when its owner turns it on:

```
sy-relay --home --public-url https://relay.example.com \
  --sso-issuer https://<team>.cloudflareaccess.com/cdn-cgi/access/sso/oidc/<app> \
  --sso-client-id <client id> \
  --sso-allow sean@example.com,@family.example
```

Register `https://<relay>/v1/signin/sso/callback` as the redirect address at the provider.
The relay is a public client with PKCE, so there is no client secret to keep.

How it runs:

1. For each sign-in request, the page asks `POST /v1/signin/sso/start`. The relay makes a fresh `state`, `nonce` and PKCE verifier, and keeps them in memory for 5 minutes.
2. **Continue with Cloudflare Access** opens the provider in a new browser window. On iPhone that is the in-app browser over the installed app, which keeps waiting underneath.
3. The provider sends the browser back to the relay's callback. The relay trades the code for an ID token, with the verifier.
4. The relay checks the token's issuer, audience (and `azp` when there are several), times and nonce, and that the email is on the list and not marked unverified. The token comes straight from the provider over TLS, so its signature need not be checked (OpenID Connect Core §3.1.3.7).
5. The callback page says "Signed in as …" and to go back to the app. The request goes to the workspace's desktops (`POST /v1/signin/requests`, members only).
6. A desktop answers it as above: four words, **Matches**.

A `state` works once. A wrong person, a token for another app, an unknown or replayed `state`, or a damaged request is refused, and counts as a failed attempt.

**SAML** isn't built. The page shows **Another sign-on (OIDC or SAML)** as not set up unless the relay's provider is another OIDC one. SAML would be a follow-up item.

## The recovery kit's check

Before the phone leaves its restore hello, it signs one request as the kit's fleet key (`POST /v1/signin/kit`).
The phone makes the key from the kit as `sy_hub::kit` does; only a signature crosses, never a word.
With only the 24 words typed, no workspace is named, and the relay finds the fleet key's own.
A kit for a retired fleet key is no longer a member, so it is refused at once, with "a newer kit replaced it" (LS16).

## The attempt limit (LS16)

- Sign-in calls have their own rate: 30 a minute from one address.
- Each failure counts against the address: a refused kit, a single sign-on that didn't pass, a damaged request.
- Ten failures within 15 minutes lock sign-in from that address for 15 minutes. While locked, even a good kit and single sign-on are refused with 429.
- `GET /v1/signin` tells the page whether single sign-on is set up and where the lock stands. The page shows the lock and turns off single sign-on and the kit.
- Kit words typed wrong never leave the phone, so the page counts those itself, with the same numbers.

`sy-relay` takes `Config::signin_fails` and `Config::signin_lock_secs` for tests.
The relay's sign-in state lives in memory and lasts minutes.

## What the relay sees

As for pairing, the meeting place holds only sealed bytes.
A request handed on by single sign-on or by a paired phone passes through the relay, so the relay sees its secret.
The four words, compared on both screens, are what stop a relay in the middle, as with a typed code.
For single sign-on the relay is the owner's own server.

## Tests

- `relay/tests/signin.rs`: single sign-on with PKCE against a local fake OIDC provider, end to end to a joined phone; the wrong person, another app's token, a replayed or unknown `state`; a paired device handing on a request; the live kit, a retired kit, and ten failures locking sign-in; the lock lifting.
- `relay/src/signin.rs` unit tests: each ID token claim, the settings, the lock, forms and the callback page.
- `sy-hub` `tests::signin`: a phone signs in by a request; a replay and a decline; expiry; only a desktop answers (LS13); damaged links; the shared test vector.
- `pwa/src/signin/signin.test.ts`: the link against the vector, the fleet key against the kit's vector, the kit check's signature, and the page's own count.

## Still to come

- **The desktop's side on screen.** Built in L5.19: each sync round reads `Client::signin_requests`; SY-70 shows a waiting one as Needs You, and SY-73 takes a pasted sign-in link; both answer with `pair_answer` ([coordination-and-devices.md](../stage-l/coordination-and-devices.md)).
- **A scanner inside the phone app.** iPhone's browser has no barcode reader, so a paired phone scans with the camera app.
- **SAML.**
- **Device checks** on a real iPhone: the installed app opening single sign-on and coming back, and the QR scanned from the Mac.
