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

**State (2026-11-04):** written, not yet run. It needs macOS and its Swift compiler, so it couldn't run in the cloud container, and the first run may need a small fix.

**Run it:** `spikes/sp2-caller-check/sp2.sh` from the repo, on the Personal MBP. It writes only to a temporary folder.
