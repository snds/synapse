# id.snds.design

Static files for passkeys. Hosted on Cloudflare Pages (project `snds-id`), with the `id` subdomain pointed there by a CNAME record at Squarespace.

- `index.html`: a plain notice page.
- `_headers`: serves the passkey association files as JSON.
- `.well-known/apple-app-site-association`: added once the app has an Apple Team ID and bundle ID. It must name them.

The address is permanent on purpose: passkeys stay tied to the domain they were created for. It doesn't use the app's codename.
