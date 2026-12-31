---
title: Filing rules
version: 1.0.0
status: canonical
---

# Filing rules

_Version 1.0.0. Written by `filing-check.py render` from `filing-rules.json`. Edit that file, not this one._

When an agent finds work it can't just do, it files the work where that work lives, and it can always tell whether it's done. The same rules say where context and memories go. They hold for any agent, from any provider.

## Where work goes

| When | It goes to |
|---|---|
| The project names a tracker | That tracker: Linear, Jira, GitHub issues, or any other |
| The project names none, but has a repo | The repo's GitHub issues, or its host's own issue list |
| The project has neither | A backlog file in the project's workspace folder |
| The work isn't about a project | The workspace's own backlog |

Each project says where its work goes in one line of its notes. A project with no line names no tracker. For example: `Work goes to: Linear, ENG`.

## Where context and memories go

These aren't work, so they never go to a tracker. The workspace's settings say which folder each one uses.

| What | It goes to | How |
|---|---|---|
| Where a project stands and what comes next | The project's state file | Rewrite it in place, so nothing in it is out of date |
| What happened in one session | The session log | One entry per session |
| A lasting fact that isn't about one project | Memory | One fact per file, listed in the memory index |
| Why a choice was made | Memory, marked as a decision | Say who decided, and when |
| How the person wants things done | Preferences | Only when the person says so |
| What real work taught about a subject | Knowledge, under that subject | Add to the entry for the subject before starting a new one |

## What an item says

- **Title:** what to do
- **Now:** what is true now
- **Done when:** what done looks like
- **Proof:** a link that shows the need

In a tracker, write these as plain sentences and follow the workspace's own ticket rule if it has one.

## How an agent knows it's done

1. **One place holds the status.** It is wherever the item was filed. When you file an item, add its title and link to the project's notes, or to the workspace's notes if it isn't about a project. The notes never say its status.
2. **Every agent looks there first.** When it starts on a project, it opens each link and takes what's finished off the notes, whoever filed it.
3. **Done needs proof.** The item is closed, with a link to the result in a field, a comment, or a linked change. In a backlog file, that is a ticked box with a date and the link.
4. **If it can't open the place, it says "Can't tell".** It never assumes done.

| Say | When |
|---|---|
| Open | The place opens, and the item isn't closed |
| Finished | The place opens, and the item is closed with a link to the result |
| Closed, no proof | The place opens, and the item is closed with no link to the result |
| Can't tell | The place doesn't open |

## Limits

- Work that belongs to an employer or a client goes only to their tracker, or their repo's issues. If neither is known, ask the person.
- A public repo never gets private details. If you can't tell whether a repo is public, treat it as public.

## The backlog file

It is named `BACKLOG.md`. One list item per piece of work. A ticked item has a Done line: the date as YYYY-MM-DD, then the link to the result.

```markdown
- [ ] Make the export button work in Safari
  - Now: Clicking Export does nothing in Safari.
  - Done when: Clicking Export downloads the file in Safari.
  - Proof: https://example.com/report/12
- [x] Rename the Settings page to Preferences
  - Now: The menu says Preferences and the page says Settings.
  - Done when: Both say Preferences.
  - Proof: https://example.com/report/9
  - Done: 2026-01-15, https://example.com/change/31
```

## Settings

Names of teams, projects, and folders are settings, not rules. Each workspace keeps its own in `filing-settings.json`.

- `workspace_work`: where work that isn't about a project goes, written like a project's line. Leave it out to use a backlog file at the top of the workspace.
- `notes_files`: the files in a project's folder that may hold its "Work goes to" line, in the order to look
- `homes`: the folder or file each kind of record uses in this workspace
