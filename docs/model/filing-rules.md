# The filing rules

When an agent finds work it can't just do, it files it where that work lives, and it can always tell whether it's done.
The same rules say where context and memories go.
Synapse carries a copy of them and installs it in a workspace, so any agent can follow them without Synapse running.
The rules themselves are [filing-rules.md](../../templates/rules/filing/filing-rules.md).

## Where the copy comes from

The workspace project owns the rules, their shared examples and their check.
`templates/rules/filing/` holds them byte for byte, and `pin.json` names the commit and each file's hash.
To take a new version, copy the files, then update the pin.
`scripts/template-check.py` fails when a copy differs from its pin, looks personal, or fails the shared examples.
That project is private and this repository is public, so nothing else from it is copied. Its settings, which name its own teams and folders, never are.

## What a workspace gets

| In the workspace | What it is |
|---|---|
| `.sy/rules/filing/filing-rules.md`, `.json` | The rules, for people and for programs |
| `.sy/rules/filing/filing-check.py`, `.tool.json` | The check and its manifest. Like any workspace tool, it runs only for a workspace the person trusts |
| `.sy/rules/filing/filing-cases.jsonl` | The shared examples |
| `.sy/rules/filing/installed.json` | The version, and each file's fingerprint as installed |
| A marked block in `AGENTS.md` | One sentence pointing at the rules. A workspace with only `CLAUDE.md` or `GEMINI.md` gets it there |
| `.sy/rules/filing/filing-settings.json` | New workspaces only: which folder each kind of record uses |

To run the check by hand, from the workspace's folder: `python3 .sy/rules/filing/filing-check.py check --root .`

## When it's installed

- **Create** writes the rules with every new workspace.
- **Any other workspace** is offered them when Synapse opens it, as one proposal to review. That covers one you connect and one an import wrote.
- **A newer version** is another proposal.
- **Each version is offered once** on a device. Turning it down or undoing it is remembered there.

## When nothing is added

| `sy filing show` says | Because |
|---|---|
| It keeps the rules itself | The workspace already has a `filing-rules.json` of its own, as the workspace project does |
| Instructions here already speak about this | A file agents read, or a file one of those names, has a line about tasks, tickets, memory, decisions and the like. The lines are listed |
| Files changed since they were installed | An update would lose someone's edit |
| It's newer than this app's | Another device has a newer Synapse |

**How conflicts are settled isn't built.** It waits on a decision.
Until then this only holds back. It looks for words, not meaning, so it stops for many rules that would agree, and a rule in other words can get past it. The person reviewing the proposal is the last check.

## Taking it out

`sy filing remove <workspace>` saves a proposal that removes only what was installed and hasn't changed since. It names what it left.
Removing the app doesn't touch the workspace, so the rules stay and still work.

The code is `sy_plan::filing`; the service's half is `sy_service::filing`.
