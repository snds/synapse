# id.snds-server.com

Static files for passkeys and app logins (decisions D75 and D76). They are hosted on Cloudflare Pages (project `snds-id`) with the custom domain `id.snds-server.com`, on Sean's existing Cloudflare zone.

| File | Purpose | When |
|---|---|---|
| `index.html` | A plain notice page | Now |
| `_headers` | Serves the association files as JSON, and keeps the site out of search engines | Now |
| `.well-known/apple-app-site-association` | Lets the signed Mac app use passkeys for this domain. It must name the Apple Team ID and bundle ID. | Passkey spike, after the Apple Developer Program |
| `oauth/client.json` | The client metadata document for MCP logins (D69) | When the MCP gateway is built |

## Rules (D76)

- **Public.** Apple's servers and OAuth servers fetch these files without signing in. No Zero Trust Access login may sit in front of this host.
- **Not through the tunnel.** Static files on Cloudflare Pages keep working when the home server or its connection is down.
- **No bot challenges** for this host. Apple's fetcher can't solve them.
- **Permanent.** Passkeys stay tied to the exact host they were created for (the relying-party ID is `id.snds-server.com`). Keep the domain on auto-renew while any recovery passkey exists.

## Setting it up (Cloudflare dashboard)

1. **Workers & Pages → Create → Pages → Upload assets.** Name the project `snds-id`, then upload this folder.
2. **In the project: Custom domains → Set up a custom domain →** `id.snds-server.com`. Cloudflare adds the DNS record itself, because the zone is in the same account.
3. **Zero Trust → Access → Applications.** If any application covers `*.snds-server.com` or `id.snds-server.com`, add an application for `id.snds-server.com` with a **Bypass** policy that includes Everyone. If none does, there's nothing to do.
4. **Check:** `https://id.snds-server.com/` shows the notice page with no login screen.

## Status

**Live since 2026-10-15.** It's a Pages project with the custom domain, plus an Access application for this host with a **Bypass** policy (`Bypass - public files`, include Everyone). The Bypass policy keeps a future wildcard Access app from gating it. An Access app with no policy blocks everyone, which was briefly the case during setup.

Checked from outside the account:

- `/` returns 200 with no redirect.
- The `X-Robots-Tag: noindex` header is applied.
- `/.well-known/apple-app-site-association` returns a plain 404 with no login. That file comes with the passkey spike.

## Checking what Apple sees (passkey spike)

Apple fetches the association file through its own servers and caches it. This address shows Apple's cached copy:

`https://app-site-association.cdn-apple.com/a/v1/id.snds-server.com`
