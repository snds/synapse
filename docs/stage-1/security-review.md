# Stage 1 security review

**Date:** 2026-10-15. **Scope:** the engine as built in Stage 1: the index, checks, router, tool runner, facts engine, writer and the `sy` command line. **Plan:** [06-security.md](../plan/06-security.md), risks W2, W4, W5, W8 and W12. **Item:** 11 in [STAGE-1.md](STAGE-1.md).

**TL;DR:** The four Stage 1 threats are covered and tested. Two gaps were found and fixed during the review: a huge file was read whole into memory and the index, and the index was readable by other users on the Mac. Three smaller gaps are left for Stage 2, listed at the end.

## 1. Path escapes in the writer

**Threat:** a proposal, saved or made, names a path outside the workspace: `../`, an absolute path, or a path through a symlink. Applying it would write anywhere the user can.

**What Stage 1 does:**

- **Every write and every read the writer makes goes through one guard,** `sy_write::proposal::inside`. A path must be relative, made only of plain names (no `..`, no `.`, no root, no drive prefix), and lead through no symlink. Anything else is refused, and nothing is written.
- **A saved proposal is checked against its own hashes** before it's applied, so a proposal file edited on disk is refused.
- **Saved proposal IDs** are letters, digits and dashes only, so an ID can't name a file outside the proposals folder.
- **The index never follows symlinks** while walking (the `ignore` crate's default), and it never walks into a nested repository.

**Tests:** `paths_stay_inside_the_workspace` (`..`, absolute, `a/../../x`, empty, and a symlinked folder that points outside), and the CLI test's escape attempt.

**Left:** a symlink swapped in between the check and the write, by another program, while a proposal is applied. The rename lands on the link itself, not its target, so the write still stays inside the workspace. Acceptable for a single-user desktop app.

## 2. Resource attacks

**Threat:** a file built to exhaust memory, disk or time.

| Attack | Result before | What Stage 1 does | Tested |
|---|---|---|---|
| **YAML alias bomb** (9 levels of 9 aliases in frontmatter) | Already safe: the YAML reader's budget stops at 250,000 nodes | It becomes one "frontmatter no YAML reader accepts" issue | By hand, on a scratch workspace |
| **A huge file** (200 MB of Markdown with 1.9 million links) | **Read whole:** 4 s to index, and a 97 MB index | **Fixed:** files over 16 MB (`sy_model::text::READ_MAX`) are hashed as a stream and indexed by path only. The checks and the writer use the same limit. A `coverage.too-large` issue names each such file. Now 0.12 s and a 64 KB index. | `files_over_the_read_limit_are_indexed_but_not_read`, and by hand |
| **Pathological patterns in triggers** | Already safe | Triggers are matched as words, not compiled as patterns. Every pattern in the engine is fixed in its code, and Rust's `regex` runs in linear time, with no backtracking | Code review |
| **Huge JSON** | Already safe | JSON files go through the same 16 MB limit | Same test path |

## 3. The tool runner's trust boundary

**Threat:** workspace scripts are code (W2). Running a tool from a workspace you didn't write would run that workspace's code.

**What Stage 1 does:**

- **Nothing runs unless the caller marks the workspace as the person's own** (D80). The command line counts the workspaces you name. Imported or third-party workspaces never reach the runner before review, which is a Stage 3 rule decided now.
- **A run that writes needs `--allow-write`.** `sy check --tools` only runs checks that are read-only, offline and need no input.
- **No shell.** The program and its arguments are passed directly, so a parameter value can't add a command. Input is closed, and each run has a timeout.
- **The manifest-honesty check** compares each manifest's claims with network and write signals in its script.

**Left for Stage 2 (the tray service schedules tools):**

- **A timeout stops the tool, not processes it started.** Use a process group on macOS and a job object on Windows.
- **Tools inherit the user's environment,** including any tokens in it. For the person's own tools that's expected. Scheduled runs should get a minimal environment.

## 4. Index privacy

**Threat:** the index caches workspace text (W8). On a Mac with other users, or in a shared backup, it could leak employer text.

**What Stage 1 does:**

- **The index lives in the app's data folder,** never in the workspace, so it's never synced or committed. It's a rebuildable cache: deleting it loses nothing.
- **Fixed:** the index file and its write-ahead files are now readable by the user only (0600), and so is its folder (0700) when the index created it or it's the app's own. Before, they took the default permissions (readable by other users).
- **Saved proposals** sit beside the index with the same permissions.
- **On Windows,** the app's data folder (`%LOCALAPPDATA%`) is already the user's own.

**Tests:** `the_index_is_readable_by_the_user_only`, and the proposal store's permission check.

**Left:** Time Machine and other backups copy the data folder. The index is a cache, so Stage 2 should exclude it from backups (macOS: the `com.apple.metadata:com_apple_backup_excludeItem` attribute).

## What the review leaves for Stage 2

1. Stop a timed-out tool's whole process tree (process group or job object).
2. Run scheduled tools with a minimal environment.
3. Exclude the index from backups.
