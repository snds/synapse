---
title: Synapse — Obsidian side by side (L8.14)
type: note
project: 26-synapse
status: built
updated: 2026-11-22
---

# Obsidian side by side (L8.14)

**TL;DR:** Synapse now calls Obsidian's command line only for three read-only commands. A new Health check also reports when Obsidian Copilot's agent can change files on its own. The Copilot settings stay yours to change. Synapse only reports them.

## The CLI allow-list

`sy_surface::obsidian::check` lets through `tabs`, `search` and `base:query`, and refuses everything else.

- `eval`, `command`, `append`, `property:set`, `plugin:install`, `dev:cdp` and `create` are refused by name. Each one writes the vault or runs code, so a change made with it would skip Synapse's proposals and race Obsidian's editor.
- A command the list doesn't know is refused too.
- So is a second command, or a line break, hidden in the arguments.
- `run` takes the program's full path, so a different `obsidian` on the path is never run.

## The Health check: `obsidian.agent-runner`

It reads `.obsidian/plugins/copilot/data.json` and reports three things:

- **Medium:** Copilot's autonomous agent is on with write tools (`writeFile`, `editFile`, `updateMemory`). Its changes skip review, and Warpcore can't see its sessions.
- **Medium:** Agent Mode has a coding agent backend set up. That agent runs in the workspace outside Warpcore.
- **Low:** Copilot's saved memory is on. That makes a second memory store beside the workspace's.

On Sean's workspace on 2026-11-22, the check found the first and third. Agent Mode had no backend set up.

## The recommendation on Copilot Agent Mode

Retire it in favour of Warpcore. Turn off the autonomous agent's write tools, or the agent itself, and leave Agent Mode's backends empty. Coding agents then start from Warpcore, where their sessions and locks are visible. If an agent in Obsidian is still wanted, point it at Synapse's MCP server, so its writes become proposals. The `.gitignore` already keeps `copilot/copilot-conversations/` and `copilot/memory/` out of git (since 2026-11-21).
