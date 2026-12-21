# Plan: check callers by Apple code signature instead of SHA-256

_Status: **plan only, for Sean's approval** (2026-12-21). Nothing here is built yet._
_Ties to: K2 ([security review](security-review.md)), [D110](../plan/decisions.md#d110),
[D202](../plan/decisions.md#d202), [D272](../plan/decisions.md#d272),
[SP2](../../spikes/sp2-caller-check/RESULT.md)._

## Recommendation

1. **Build it for the personal class now.** Callers that pass Apple's signature check, with our team and the right
   identifier, are accepted with no registration and no carried-forward hash. The SHA-256
   registry stays only for unsigned builds (`target/debug/sy`).
2. **Keep employer identities refused (D110) until the signing key is out of an agent's reach.**
   An agent running as you can sign with your certificate. The signature check doesn't stop that,
   so it shouldn't unlock employer accounts alone. Phase 5 below closes it.
3. **Retire the workspace's carry-forward step on its own.** Once signed builds are accepted,
   `sy-access register` stops advertising `--next`, and the recipe step already skips itself when
   it doesn't see `--next`. A small workspace PR removes the dead step afterwards.
4. **On Windows, allow one small reviewed crate with `unsafe`** for the pipe caller check, when
   item 17 starts. Everything on the Mac needs no `unsafe` at all.

**What you would approve:** phases 1 to 4 now, phase 5 before any employer brokering, and the
Windows exception for later.

## Why

Every Synapse update changes `sy`'s SHA-256. The access process refuses any hash it hasn't been
told about. So each update needs a step that records the next hash (D202, D272). When that step
missed `sy` on 2026-12-14, every `*-sy` entry broke at once.

A signature check asks a different question: "was this program signed by us, with this name?"
That stays true across every build we sign. The spike (SP2, 2026-11-04) proved it on the free
Personal Team:

- It accepted only our helper.
- It refused our team with another identifier, an ad hoc copy, and a script.
- macOS killed a changed binary before it could connect.
- It cost under 3 ms per connection.

## What changes in the access process

**The check, on each new connection (Mac):**

1. Get the caller's **audit token** from the socket: `getsockopt(LOCAL_PEERTOKEN)`. The `nix`
   crate already exposes it safely (`sockopt::LocalPeerToken`). An audit token names one process
   for its whole life. Unlike a process id, it can't be reused by another program.
2. Ask macOS for that process's code: `SecCode::copy_guest_with_attribues` with the token. Then
   check it against a **requirement** compiled into `sy-access`:
   `anchor apple generic and certificate leaf[subject.OU] = "2B9BGCJ7YZ" and identifier "<id>"`.
   - **Team ID:** `2B9BGCJ7YZ`, read from the signatures on the Mac.
   - **Role:** the identifier sets it. `design.snds.sy.helper` is `sy`. `design.snds.sy` is
     `sy-app` (ui). `design.snds.sy.access` is the admin CLI.
   - **Where it lives:** the requirement is inside the signed `sy-access`, so editing a file can't
     widen it. Today anything running as you can edit `helpers.json` (K2's named residual).
3. Check the file on disk as well, as SP2 did: `SecStaticCode` at the path macOS reports for that
   code. That catches a page changed after launch.
4. Refuse a caller that a debugger or injected library could steer:
   - Require the **hardened runtime** flag in the caller's signing information.
   - Refuse **`get-task-allow`**. Apple Development builds often carry it, and it lets any program
     running as you attach to the process.

**Two side effects:**

- The program's path now comes from macOS (`SecCode::path`), not from `ps`. That closes K2's
  relative-path gap ("start helpers by full path"). It does it without the `unsafe` that
  `proc_pidpath` would have needed.
- **Unsigned builds** (a `cargo build` in a terminal) still go through today's SHA-256 registry.
  That keeps your own development working. The audit log and `sy-access status` say which way
  each caller was accepted: "by signature" or "by hash".

**Builds:** today the installed `sy` is signed with the bare identifier `sy`. Whether it has the
hardened runtime hasn't been checked yet. The bundle script (`scripts/rebuild-mac.sh` and the signing step it shares
with the recipe) must sign each program with:

- its explicit identifier (`--identifier`),
- `--options runtime`,
- no `get-task-allow`.

## The rule against `unsafe` code

The workspace sets `unsafe_code = "forbid"`. On the Mac, every call above has a safe API in crates
we already use:

- `nix`'s `LocalPeerToken`, which returns `audit_token_t`. Its eight `u32`s become bytes in plain
  Rust.
- `security-framework` 3.7's `os::macos::code_signing`: `GuestAttributes::set_audit_token`,
  `SecCode::copy_guest_with_attribues`, `check_validity`, `SecRequirement`, `SecStaticCode`.

Phase 1 proves this in Rust before anything depends on it. SP2 was written in Swift. If any step
turns out to need `unsafe`, the work stops and comes back to you. It won't be worked around.

## Threats

| Threat | Today (SHA-256) | With signatures |
|---|---|---|
| **K2: a script poses as a helper** | Refused unless its hash is registered. Weak spots: a reused process id, and `ps`'s typed path. | Refused. A script runs as its interpreter, which carries Apple's team. The audit token can't be reused. The path comes from macOS. |
| **A swapped `sy`** (anything put at the path that we didn't build) | Refused unless the rebuild recorded its hash. | Refused unless it's signed by our team with the helper identifier. A changed signed binary is killed at launch. |
| **D202 and D272: an update locks the app or `sy` out** | Needs the carry-forward step on every update. A missed step breaks everything (2026-12-14). | Not needed for signed builds. Every build we sign is accepted. |
| **An agent running as you signs its own program with your certificate** | Not stopped. It could also just edit `helpers.json`, or run the rebuild (D272's residual). | **Still not stopped.** The Apple Development key sits in your login keychain. Once `codesign` has been allowed, any program running as you can sign with it. So signatures are not worse than today, but not a fix either. That's why D110 stays. |
| **D110: employer identities** | Refused, by rule. | Still refused, by rule, until phase 5. |
| **A debugger or injected library inside an accepted program** | Not checked. | Refused: hardened runtime required, `get-task-allow` refused. |

**Closing the signing gap (phase 5).** Options, strongest first:

1. **A separate macOS user for builds** (recommended).
   - The Developer ID key you bought (Apple Developer Program, 2026-12-02) lives only in that
     user's login keychain.
   - The rebuild runs as that user from its own launchd job. An agent running as you can't use
     another user's keychain.
   - The requirement then pins that Developer ID certificate.
   - Cost: a one-time setup by you, and the review timer moves to that user.
2. **Signing in CI.** Strong too, but the Actions budget is out, and secrets would live on GitHub.
3. **Ask for the keychain password on every signature.** Simple, but it ends unattended updates.
4. **Notarization on top.** It raises the bar and leaves a record with Apple. But the notarytool
   credentials would sit in your keychain too, so it isn't enough alone.

## Windows

The access process doesn't run on Windows yet (item 17). When it does, the matching check is:

1. Named-pipe server, then `GetNamedPipeClientProcessId`.
2. `OpenProcess`. Holding that handle keeps the process id from being reused during the check.
3. `QueryFullProcessImageNameW`.
4. `WinVerifyTrust`, then check the signer against our Azure Trusted Signing identity.
   - Trusted Signing certificates last days, not years. So pin the publisher identity, not a
     certificate thumbprint.

Every one of those calls is `unsafe` in `windows` / `windows-sys`. The choices:

- **A tiny separate crate** (`sy-wincheck`, Windows only, about 150 lines, `#![allow(unsafe_code)]`,
  reviewed line by line, with tests). **Recommended.**
- **`Get-AuthenticodeSignature` through PowerShell.** It needs no `unsafe`. But it costs about
  300 ms per connection, and it checks a path, not the running process (a race).
- Waiting for a safe wrapper crate. None is mature today.

## Retiring the workspace recipe step

The recipe's step only runs when the usage of `sy-access register` mentions `--next`. Otherwise it
prints "skipped" and exits 0. So:

1. **Phases 1 to 3 ship.** Signed builds are accepted by signature. The recipe step still runs and
   records a hash nobody needs. That's harmless.
2. **One update cycle later,** once Watch shows the installed `sy` and app accepted "by signature":
   - The usage line stops mentioning `--next`. **This changes item 2 of the recipe's contract,
     so it's flagged here for your OK.**
   - `--next` is still accepted, as a no-op, for one release, so an old recipe never fails.
   - The recipe step then skips itself on its own.
3. **Then the workspace removes the dead step.** Prompt for the Workspace project:

   > In snds/workspace, 02-shared-references/review-recipes.json, repo snds/synapse: remove the
   > build steps "carry the app's ask-first answer to the new build" and "keep the installed sy
   > accepted in the new build". Synapse now accepts its own signed builds by code signature (see
   > snds/synapse docs/stage-4/signature-check-plan.md). The access-process restart step
   > (`register admin … --next`) goes too. Update the file's `doc` string to match. Keep the
   > step that registers `target/debug/sy`: unsigned development builds still use the hash
   > registry.

Item 3 of the contract stays as it is: `sy` remains at
`Contents/Library/LoginItems/Synapse Service.app/Contents/MacOS/sy`.

## Phases (one PR each)

1. **Rust port of SP2, safe code only.** A test command checks a given connection. Run it on the
   Mac with signed and unsigned callers. Gate: the same five outcomes as SP2, no `unsafe`.
2. **The check in the access process.** Signature first, hash as the fallback. The audit log and
   `status` say which one accepted each caller. Regression tests: our signed `sy` is accepted
   after an update with no registry change, and a swapped or ad hoc `sy` is refused.
3. **Signing in the build.** Explicit identifiers, hardened runtime, no `get-task-allow`. Watch
   reports a program that's accepted only by hash when it should be signed.
4. **Retire `--next`.** As above, after one update cycle and your OK. Then the workspace prompt.
5. **Builder user, before any employer identity.** Your setup, then a requirement that pins the
   Developer ID certificate. Only then is D110 up for review.
6. **Windows, with item 17.** Includes the `unsafe` exception if you approve it.

## Decisions for you

- **A. Approve phases 1 to 4 for the personal class.** Recommended: yes.
- **B. Phase 5: a separate macOS builder user** holding the Developer ID key, before any employer
  brokering. Recommended: yes. The alternatives are CI, or a password on every signature.
- **C. Windows: one small reviewed crate allowed to use `unsafe`.** Recommended: yes, when item
  17 starts.
