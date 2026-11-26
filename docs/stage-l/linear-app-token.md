---
title: Synapse — Linear app token and rebuild-safe registration (L8.11)
type: note
project: 26-synapse
status: built
updated: 2026-11-22
---

# Linear app token and rebuild-safe registration (L8.11)

**TL;DR:** The access process can now hold a second Linear token: one that acts as an app, for Warpcore's Linear mirror. It sits next to your personal one, and Warpcore never sees it. The Mac rebuild now checks that the installed `sy` is really accepted, instead of trusting an earlier message.

## The app token

Warpcore's mirror posts agent sessions, states and comments to Linear. Those should show as the app, not as you. Linear calls this an app actor (`actor=app`).

**What you do once, in Linear:**

1. In Linear, open Settings → API → OAuth applications, and create an app named "Warpcore".
2. Turn on the client credentials grant for it.
3. Copy its client id and client secret.

**What you do once, in your own terminal:**

1. Add the identity to the policy: `id = "linear-app"`, `provider = "linear"`, `class = "app"`, and `workspace = "<your Linear workspace key>"`. Then route it for the repos the mirror works in.
2. Sign in. The secret is read from stdin, so it never appears in your shell history:

```bash
pbpaste | "/Users/snds/Applications/Synapse Access.app/Contents/MacOS/sy-access" signin linear-app --linear-app <client id>
```

**What the sign-in does:**

- It asks Linear for exactly four scopes: `read`, `write`, `app:assignable` and `app:mentionable`. Those are what the mirror needs. It never asks for `admin`. The list is code, not config, so no setting can widen it.
- It refuses the answer, and keeps nothing, if Linear grants an extra scope, grants too few, or doesn't say what it granted (threat LS29).
- It checks that the token belongs to the identity's workspace, the same way a personal sign-in is checked.
- It hands only the token to the running access process. The secret is dropped after the one request.
- Tokens from this grant last 30 days and have no refresh token. To get the next one, run the sign-in again.

**Not yet proven:**

- The sign-in hasn't run against Linear, because it needs your app. The tests answer for Linear by hand (`linear_app_tests`).
- Linear's MCP server may not accept an app token, and the workspace check goes through it. If it refuses, the sign-in says so and keeps nothing. Warpcore's mirror would then need a GraphQL route through `linear-sy`, which is Warpcore's T3.2 to decide.

## The mirror route (L8.12)

**TL;DR:** Warpcore's mirror asks Synapse for one of five named Linear calls. The access process makes each one with the app token, so the token stays here. Warpcore chose this route over Linear's MCP (Warpcore T3.2, 2026-11-25), because Linear's MCP has no agent-session tools and per-write OKs would make statuses lag.

**The five calls** (Warpcore's `docs/linear/mirror.md` has the full shape):

| Call | What Linear gets |
|---|---|
| `ensure_issue` | finds the issue with `Warpcore task: <uuid>` in team SEA, or files it |
| `open_session` | the app's agent session on that issue, with a link back to Warpcore |
| `activity` | a thought, elicitation, response or error in that session |
| `plan` | that session's plan |
| `status` | that issue moves to one of SEA's Agent states (Agent Todo, Working, Needs Input, Review, Done) |

**What keeps it narrow:**

- There is no free-form query. Each call is one fixed GraphQL request, and unknown fields, values or oversized text are refused before anything is sent.
- Every call that names an issue or a session first checks that the issue carries the marker and is in team SEA. Anything else is refused and nothing is written.
- Only a registered helper reaches it (`linear.mirror` on the access socket), and each call is recorded in the audit log before it goes out.
- The policy needs exactly one Linear identity with `class = "app"`.

**How it's reached:**

- `sy linear-mirror <call>`, with the call's params as JSON on stdin. It's the same registered `sy` the agent apps use, so there's nothing new to register.
- The service's local API: `linear.<call>`, for a Warpcore on this Mac.
- The remote listener: `POST /v1/linear/<call>`, for Warpcore on the server. It is off unless `"remote_linear": "on"` is in `settings.json`. It uses the same address, allowed peers and token as remote context ([remote-context.md](../remote-context.md)).

**Not yet proven:** the agent-session mutations' input shapes follow Linear's docs. The tests answer for Linear by hand.

## Registration that survives rebuilds

D272 already carries a registration forward on each rebuild: `scripts/rebuild-mac.sh` adds the new build's hash to your entry before installing it. On 2026-11-22 that still left `linear-sy` refused. The installed `sy` had a hash the entry didn't list, and the script had printed nothing wrong.

The script now checks the result rather than the message. After installing, it hashes the installed `sy`, then looks for that hash in `sy-access helpers`. If the hash isn't there, it prints the one `register helper` line for you to run. It also says when the carry step itself failed, for example when a sandboxed run couldn't write the access folder. Agents still never register a program. Only you do (K2, D272).
