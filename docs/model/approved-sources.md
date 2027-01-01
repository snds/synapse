# Approved sources

`approved-sources.json`, at the workspace root, lists the repositories the person approved. The code is `crates/sy-source/src/approved.rs` and `nightly.rs`.

- **An approval is for one exact version** (a commit), not for a repository. A newer version waits for its own approval. So a hijacked project can't come in as an update.
- **Only the person approves.** Each approval is a proposal they apply. Stars and downloads never count.
- **It isn't in `sources.lock`**, because readers of the lock refuse a field they don't know, and an older app would stop reading it.

| Field | What it is |
|---|---|
| `approved[].id` | `owner/repo` in lowercase |
| `approved[].commit`, `version` | The version that was approved, and what its maker calls it |
| `approved[].on` | The day, `YYYY-MM-DD` |
| `approved[].before` | The version approved before it, to go back to |
| `skipped[]` | A version the person hid; the next one shows again |

## The nightly scan

`integrations_scan` reads one repository a call and keeps what it found in `scans.json`, on this device. The caller asks again until there is nothing left.

1. Approved repositories first, once a day.
2. Then the best known and the newest ones in turn: at most 12 a day, and none while 12 wait for an answer.

A repository isn't offered when it is known malware, when nothing in it can be added, or when its security reports couldn't be checked.

## What an approval does to an integration

An integration added at an approved version (its source's `ref` is that commit) stays there. When a newer version is approved, `integrations_check` and `integrations_update` look at that one. An integration added by hand follows its repository, as before.
