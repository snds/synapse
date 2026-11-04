# SP2: is the caller really Synapse's own program?

**Question (Stage 4, item 2):** can the access process identify and verify the program on the other end of its socket by code signature (macOS: the caller's audit token to its signature; Windows later: the pipe client's Authenticode)? It's K2's answer, and what lets D110's interim rule (install path and hash, personal identities only) be retired.

**How (Mac):** `sp2.sh` builds a stand-in server and caller in Swift and signs them with the Apple Development certificate (free Personal Team). The server takes the caller's audit token from the socket (`LOCAL_PEERTOKEN`, which a recycled process id can't fake), asks the OS for that process's code, and checks it against one requirement: Apple's chain, this team, this identifier. It checks the running process, then its file on disk, since a page changed after signing is only caught by the first once it's loaded.

| Caller | Expected |
|---|---|
| Our helper: our team, our identifier | accepted |
| Our team, another identifier | refused |
| Ad hoc signed, same identifier | refused |
| Our helper, one byte changed after signing | refused, or killed by the OS before it connects |
| A script (`python3`) | refused |

Plus the check's own time over 100 calls.

**On the Personal MBP (2026-11-04): passed.** It compiled and ran first time.

| Caller | Result | What the server saw | Check time |
|---|---|---|---|
| Our helper | accepted | `design.snds.sp2.helper`, team `2B9BGCJ7YZ` | 5.7 ms (first call) |
| Our team, another identifier | refused | `design.snds.sp2.other`, team `2B9BGCJ7YZ` | 3.5 ms |
| Ad hoc signed, same identifier | refused | `design.snds.sp2.helper`, no team | 0.35 ms |
| Our helper, changed after signing | never connected: macOS killed it at launch (exit 137) | — | — |
| A script (`python3`) | refused | `com.apple.python3`, Apple's team `59GAB85EFG` | 1.9 ms |

The check over 100 calls from our helper: p50 2.1 ms, p95 2.9 ms, max 3.5 ms.

- **The signature check works on the free Personal Team.** The requirement (Apple's chain, this team, this identifier) accepts exactly our helper. Matching the team alone isn't enough, since our own other program was refused, and neither is the identifier alone, since the ad hoc copy was refused.
- **A changed binary doesn't get as far as the check.** On Apple silicon the kernel refuses to run code whose signature no longer matches. The server's own check of the file on disk stays as the second line, for a page changed after launch, which this spike can't produce.
- **A script runs as its interpreter.** `python3` shows up as Apple's own program, so a script can never pass as one of ours, but the access process can't tell one script from another either. Tools Synapse drives as scripts need a signed helper in front of them.
- **The team is `2B9BGCJ7YZ`.** The certificate's name, "Apple Development: … (Q8C2VK86HS)", carries a personal ID, not the team. The docs said `Q8C2VK86HS` until this run; they now name the team from the signature.
- **Cost:** about 3 ms a connection at p95, well under A3's 50 ms, and paid once per connection, not per request.

**Run it again:** `spikes/sp2-caller-check/sp2.sh` from the repo, on a Mac with the certificate. It writes only to a temporary folder.
