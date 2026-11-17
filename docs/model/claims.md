# Claims on context items

A session can claim a context item, not just a file: a skill, a rule, a knowledge entry.
The claim is a lease on the whole item, so it covers the item's folder and every file in it.
This is Stage L item L5.5 ([plan 18 §6.2](../plan/18-workspace-layers.md#62-how-it-works); D238).
The code is `sy_index::claim` for finding the item, and `sy_hub::lease` for what a lease covers.

## Naming the item

A session names the item the way a person would.
The one index ([one-index.md](one-index.md)) finds it, trying these in order:

1. **Its key.** A skill's key is its folder, such as `03-skills/figma-use`. Any other item's key is its file.
2. **A file inside it.** `03-skills/figma-use/reference/api.md` finds the skill `03-skills/figma-use`. The claim goes on the whole skill.
3. **Its name.** `figma-use` finds the skill of that name, ignoring case. When two items share a name, the claim has to use a key.

Only the workspace's own items can be claimed.
A claim is about files in the repository, and other sources' items live somewhere else.

## From the command line

```
sy sessions lease take <session> <kind> <path|name> [--shared] [--for <seconds>] [--workspace <dir>]
```

- `<kind>` can be `item`. Then the words can name an item of any kind, and something must be found.
- An item kind (`skill`, `rule`, `knowledge`…) finds its item the same way. A key or file of another kind is refused with the item's real kind, so nothing is held under the wrong kind.
- Something the index doesn't hold as an item is held by its path, as before: a baton, a plan item, a note.
- When the words were turned into a key, the first line says so: `figma-use is the skill 03-skills/figma-use (found by its name); the lease covers its folder and files.`
- The workspace is the session's worktree. `--workspace <dir>` names a workspace inside it; the lease's path then starts with that folder, since lease paths are relative to the repository's top.
- The index is built in memory each time, so the tray service's index file is never touched.

`pattern` and `branch` leases work as before ([scoring.md](scoring.md#leases-from-the-command-line)).

## What a lease on an item covers

`LeaseTarget::covers(file)` answers "does a write to this file touch this lease?".

| Lease | Covers |
|---|---|
| An item at a folder, such as a skill | The folder and every file in it, at any depth. Not a sibling such as `03-skills/figma-use-two` |
| An item that is one file | That file |
| An item at `.` | Everything (a source that is one skill) |
| A pattern | The files it matches |
| A branch | No file |

Two leases clash the same way.
A lease on a skill's folder clashes with one on its `SKILL.md`, and with a pattern such as `03-skills/**/SKILL.md` that reaches into it.
Two shared leases never clash.

## Writes count against the item's lease

`score::check_paths` asks, for each file a session wants to write, whose live exclusive lease covers it.
So a write to any file inside a claimed skill is scored against the skill's holder, and paused or warned as [scoring.md](scoring.md) says.
The same goes for Claude Code's PreToolUse hook, an advised app's warning and the commit guard, which all go through that check.

A holder's own review (`contend::review`) wants the item's folder.
Another session's uncommitted change to any file inside that folder counts as wanting it too.

## What screen SY-61 needs from here

SY-61 shows claims and leases with time left, and contested items.

- `sy sessions lease list --json` gives each lease's target. For an item it is the kind and key, such as `skill` and `03-skills/figma-use`.
- The screen should show the item's name, not only its key. `Index::item(source, key)` gives it; the service doesn't serve that pairing yet, so the screen item adds it.
- Whether a lease came from a name, a key or a file isn't kept. Only the item's key is, since that is what the lease holds.

## Tests

- `crates/sy-index/tests/claim.rs`: finding by key, file and name; a shared name; another source's item is never claimed.
- `crates/sy-hub/src/tests/claim.rs`: what an item covers; a lease on a skill clashes with one on a file inside it; a write to any file inside counts against it; the commit guard's notice.
- `crates/sy/tests/l5_5_claims.rs`: the command line and Claude Code's hook, end to end.
