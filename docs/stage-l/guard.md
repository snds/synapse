# The destructive-tool guard

Stage L item L1.6, screen SY-05, security row LS2, exit test X4.

**In short:** an agent's destructive tool never runs without a person's yes in the app.
The app shows exactly what goes and where its text is kept.
Only the app can answer.
No answer in 2 minutes is a no.

## How an ask travels

1. An agent calls a destructive tool, such as `propose_retire`, in `sy-service --mcp`.
2. The MCP process plans the proposal and its hash, then asks the service over the local API (`guard_ask`). It waits.
3. The app's shell watches what's waiting (`guard_watch`) and sends it to the window on `sy:guard`.
4. The window opens the confirm dialog (SY-05) by itself. It names every file that goes, where each is kept, who asks, why they say, and the time left.
5. The person presses the yes ("Archive 3 items") or Cancel. The shell sends the answer with the plan's hash (`guard_answer`).
6. On a yes, the MCP process saves exactly the planned proposal. It still changes nothing until the person accepts it in Proposals.

## Who can answer

- **Only the app.** The service lets a connection watch or answer only when its program is registered as the access process's `ui` role, at its path and hash (D110). It's the same check "Ask first" uses (D199).
- **Not the agent's MCP tools.** No tool answers an ask, and unknown arguments such as `confirmed` are refused.
- **Not the agent's shell.** `sy`, a script, or any other program running as you is refused, even on the same socket.
- **The window can't either.** `guard_watch` and `guard_answer` aren't on the window's list of service methods; the shell calls them itself.

## When it's a no

| Case | What the agent hears |
|---|---|
| The service isn't running, or the app isn't open | At once: Synapse isn't open to ask |
| Synapse is locked | At once: Synapse is locked |
| No answer in 2 minutes | No one answered, so it's a no |
| The person presses Cancel, Escape or closes the dialog | The person said no |
| A yes for a different plan than the one shown | Refused; the ask still waits |

## Set up

The app must be registered as the `ui` role once, from your own terminal (not an agent's):

```text
sy-access register ui "<path to the app>"
```

The same registration already serves "Ask first". Until it's done, the dialog says how, and every destructive tool is refused.

## Code and tests

- Service: `crates/sy-service/src/guard.rs` (the waiting list is `sy_access::approvals::Approvals`, reused), the API methods in `api.rs`, the caller's process id in `server.rs`.
- MCP: `AppGuard` and `plan_hash` in `crates/sy-service/src/mcp/mod.rs`.
- X4 tests: `crates/sy-service/src/mcp/guard_tests.rs` (no app, a timeout, a no, an agent through MCP, an agent from its shell, and a yes that applies exactly the planned effect).
- App: `app/src-tauri/src/guard.rs`, `app/src/lib/guard.ts`, `app/src/shell/guard/ConfirmDestructive.tsx`.

## What it can't protect

- **A person who says yes to a bad plan.** The dialog shows every file; it can't decide for them.
- **A program that drives the app's own window** (screen automation running as you). That is outside every app's reach, as for "Ask first".
- **Windows.** The caller check isn't built there yet, so every destructive tool is refused.
