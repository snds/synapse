# SP4: an MCP relay that holds the token

**Question (Stage 4, item 2):** can a stdio relay that agent apps start like any local MCP server reach Linear's hosted MCP server, with OAuth (dynamic registration) and with a bearer token, two Linear accounts side by side?

**Answer so far (2026-11-02): the relay works, and Linear's server offers what the OAuth half needs. The real sign-in waits for Sean's two Linear accounts.**

## The relay, against a local stand-in

`sp4-mcp-relay <upstream url>` reads JSON-RPC lines on stdin, posts each to the upstream over streamable HTTP with the identity's bearer token, keeps the server's `Mcp-Session-Id`, reads replies whether JSON or SSE, and writes them to stdout. The token comes from a file standing in for the access process; the app never gets it.

| Run | Token | Result |
|---|---|---|
| personal | the personal account's | `signed in to the personal workspace` |
| employer | the employer account's | `signed in to the employer workspace` |
| revoked | one the server refuses | an MCP error: "sign in again for this identity", with the server's `resource_metadata` |

- **Side by side:** the three ran at once from one binary, each with its own session.
- **No token on the app's side:** every line the relay wrote back was searched for each token; none appeared (A6, K6).
- **A byte-level relay is enough** for bearer mode: it passes any method, including ones Synapse doesn't know, so the app sees the server's real tools. A typed MCP client (`rmcp`) is needed only where Synapse itself speaks to the server: tool policy (item 12) and the sign-in.

## Linear's hosted server, read without an account

From `https://mcp.linear.app/.well-known/oauth-authorization-server` and the `401` on `/mcp`:

- **Dynamic client registration:** `registration_endpoint` is offered.
- **Public clients with PKCE:** `token_endpoint_auth_methods_supported` includes `none`, and `code_challenge_methods_supported` is `S256`. A desktop app can sign in without a client secret.
- **Client ID metadata documents:** `client_id_metadata_document_supported: true`, so a client can be identified by a document on the identity host instead of registering (D75, D76).
- **Protected resource metadata:** the `401` names `resource_metadata` and the scopes `read write`.

Nothing was registered or signed in; only public metadata was read.

## Still to run, with Sean

1. **OAuth, two accounts:** sign in to each Linear workspace through the relay's sign-in (PKCE with a loopback redirect, by client metadata document or dynamic registration), and confirm the two tokens reach two workspaces. Needs a browser and both accounts; the employer workspace on the Work MBP only.
2. **Bearer mode with a Linear API key,** if Linear accepts one on the MCP endpoint.

**Run the local part:** `cargo build --release -p sp4-mcp-relay && sp4-mcp-relay/scripts/run.sh target/release/sp4-mcp-relay` from `spikes/`. Nothing leaves the machine.
