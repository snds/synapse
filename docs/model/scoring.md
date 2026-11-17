# Scoring and pausing

When two live sessions want the same file, the score decides which one continues.
The other one yields: it is paused if its app can be paused, and warned if it can't.
This is Stage L item L5.6 ([plan 18 §6.2 and §6.3](../plan/18-workspace-layers.md#62-how-it-works); D239, D266).
The code is `sy_hub::contend`, plan 13's `sy_hub::score`, and the commit guard in `sy_surface::guard`.

## Who counts as wanting a file

A session wants a file when any of these is true:

- it changed the file in its worktree, committed or not;
- it claimed the file (plan 13's `paths` claims);
- it holds a live **exclusive** lease that covers the file: an item lease on that path or on an item whose folder holds it ([claims.md](claims.md), L5.5), or a pattern lease that matches it (L5.4).

A shared lease doesn't count. Shared leases are for reading side by side.

A lease is the right to an item. The score decides who yields when two want it.
So a session can hold a lease and still yield, if the other session scores higher.

## The score

It is plan 13's score, unchanged ([`score.rs`](../../crates/sy-hub/src/score.rs)).
The first factor that differs decides, so every verdict has one plain reason:

1. a person put it first;
2. someone is there (a prompt in the last 15 minutes);
3. critical path: open items that wait on its item;
4. goal order: its item is in the current goal;
5. close to done: it has an open pull request;
6. work at risk: lines it hasn't committed in that file;
7. can't be paused: a place Synapse can't reach;
8. first claim.

A lease held by a session on **another device** counts like a place out of reach (factor 7).
Synapse can't pause it from here, so it wins over a session nobody is with, and loses to one somebody is with.

## Enforced and advised

The hub records the same pause whatever the app. What happens next depends on the app (D266):

| App | How it hears a pause | Hard stop |
|---|---|---|
| Claude Code (enforced) | Its PreToolUse hook stops the write, with who continues and why | The hook, then the commit guard |
| Codex, Cursor and others (advised) | A warning at its next prompt (Codex; Cursor's prompt hook can't carry text yet) | The commit guard |

Codex is advised because its file edits go through `apply_patch`, which its PreToolUse hook doesn't see.
`sy_surface::connect::coordination(app)` says `enforced` or `advised` for any app.

An advised session's warning comes from `contend::review`.
It checks what the session wants right now: its own exclusive item leases, and the files it changed and hasn't committed.

## Leases from the command line

```
sy sessions lease take <session> <kind> <path> [--shared] [--for <seconds>]
sy sessions lease renew <lease>
sy sessions lease release <lease>
sy sessions lease release-all <session>
sy sessions lease list [--json]
```

- `<kind>` is an item kind (`skill`, `rule`, `baton`, `plan-item`…), or `pattern` for a glob, or `branch`.
- A lease lasts 900 seconds unless `--for` says otherwise.
- A granted lease prints the trailer to add to commits: `Sy-Lease: <id> grant=<n>`.
- A clash is refused, as L5.4 does. Each clash now comes back scored: whether the asker would continue, and why. Exits 1.
- `list` also shows contested pairs (leases two hubs granted while cut off), each scored. Both carry on; git's merge decides.

Paths in leases are relative to the repository's top, which is the workspace root for a workspace repository.

## The commit guard

`sy setup git <repo>` places one marked block in the repository's `pre-commit` and `commit-msg` hooks.
Without `--apply` it only shows the plan. `--apply` writes it, and only from a person's own terminal.

- **pre-commit** finds the committing session: the live session registered in this worktree that was heard from last. Its staged files are checked as writes. A file paused for it stops the commit, with who continues and why.
- **commit-msg** reads the `Sy-Lease` trailers. A stale one (a late commit from an old holder) stops the commit. A contested one is only said.
- **No session here** (a person committing, or an app Synapse doesn't see): nothing stops. Another session's lease on a staged file is said.

How it is placed:

- The hooks live in the repository's shared hooks folder, so every worktree gets them.
- The block goes right after the script's first line, so an `exit` further down can't skip it. A new hook file is a `sh` script with the block alone.
- A hook file that isn't a shell script is left alone. So is a hooks folder another tool manages (`core.hooksPath`, as husky sets). The plan shows the line to add by hand.
- Each write has an install record (`marked-block`, content `hooks`) and a backup. `sy setup git <repo> --uninstall` puts each file back byte for byte while it is as Synapse left it; after later edits, only the block comes out.
- It fails open (LS11). When `sy` is gone the block does nothing. When the hub can't answer, the commit goes on.
- A person can always skip the hooks with `git commit --no-verify`.
- `--store <dir>` points the hooks at another hub folder, as the tests do.

## Exit test X13

`crates/sy/tests/x13_collision.rs` runs two sessions, Claude Code and Codex, in two worktrees of one repository.
Both go through the real entry points: the apps' hooks (`sy sessions hook … --surface`), `sy sessions lease`, `sy setup git`, and real `git commit`s.
Both sessions have a person there, so the critical path decides.

- **Codex scores lower:** Claude Code's write goes through. Codex edits anyway, hears a warning at its next prompt, and its commit is stopped by the guard. Claude Code's commit goes in.
- **Claude Code scores lower:** its PreToolUse hook stops the write (exit 2) with the reason, and the pause is recorded. Codex's commit, with its lease trailer, goes in. After the lease is renewed, a commit with the old trailer is stopped.

## What screen SY-62 needs from here

SY-62 shows a collision: two sessions, their scores, which pauses and why.

- `sy sessions list --json` gives each session's score (every factor with its words) and its pauses (path, who continues, the deciding sentence).
- Whether a pause is enforced or advised comes from `sy_surface::connect::coordination(surface)`, with the session's `surface`.
- `sy sessions lease list --json` gives the leases and the contested pairs, each with its verdict.
- The types are generated for the app: `LeaseTaken`, `LeaseContest`, `ContestedPair`, `CommitGuard`, beside the existing `Score`, `Factor`, `Verdict` and `Paused`.
- Missing for the screen: the service doesn't serve any of this yet; the screen item adds that call. A pause records no time of its own; the ledger's `paused` entry has it.
