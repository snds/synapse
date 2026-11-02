# SP1: what git hands a credential helper

**Question (Stage 4, item 2):** does git pass the repo path to the helper (`credential.useHttpPath`), can the helper read the calling repo's remotes from its folder, and is it fast enough (A3: under 50 ms at the 95th percentile)?

**Answer on Linux (git 2.43, 2026-11-02): yes to all three.** The Mac half is still to run (below).

| Case | `path` from git | The helper's folder | Remotes it read |
|---|---|---|---|
| From a subfolder, `useHttpPath` off | none | the repo's top folder | both of the repo's remotes |
| From a subfolder, `useHttpPath` on | `snds/personal.git` | the repo's top folder | both |
| An employer repo | `acme-employer/product.git` | its top folder | its remote |
| A linked worktree | `snds/personal.git` | the worktree's folder | the main repo's remotes, through `commondir` |
| Outside any repo (a clone) | `snds/personal.git` | wherever git ran | none |

- **`useHttpPath` must be on.** Without it git sends only the host, so the owner is unknown for a clone. Item 11's install sets it for the hosts Synapse routes (`credential.https://github.com.useHttpPath`).
- **git starts the helper in the repo's top folder,** even from a subfolder, so the helper finds the repo without asking git. Reading `.git/config` as text (and `commondir` for a worktree) gives every remote: the repo-wide classification K1 needs ("any employer remote makes it employer").
- **A clone has no repo yet:** the URL's owner is the only signal, so the rule engine classifies a clone by `path`.
- **Speed:** `git credential fill` end to end, 300 runs: p50 5.6 ms, p95 7.0 ms. Inside the helper (read the request, find the repo, read its remotes): p95 0.04 ms. The access process's answer is the rest of A3's budget.

**Run it:** `cargo build --release -p sp1-git-helper && sp1-git-helper/scripts/run.sh target/release/sp1-git-helper` from `spikes/`. It uses a local HTTP server that always answers 401, so nothing leaves the machine, and empty global git config.

**Still to run:** the same script on the Personal MBP (macOS's git, and Git Credential Manager if installed), then on the Windows PC with SP6.
