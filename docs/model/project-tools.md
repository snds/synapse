# Which chats start with Synapse's servers

Synapse places its servers in each agent app's own settings: one per connected service (`linear-sy`, `github-sy`), and `sy-health` (D197).
So every chat in every project starts them.
A workspace can say which projects should ([D295](../plan/decisions.md#d295)).

## What a chat gets

| The workspace | The chat gets |
|---|---|
| Lists the server for this project, or for every project | The server, from the start |
| Has lists, and this project isn't on them | Two small tools: `open_server` starts it for this chat, `use_tool` calls one of its tools |
| Has lists that can't be read | The same two tools |
| Has no lists, or there is no workspace | The server, from the start |

Opening needs no restart, and works in apps that don't notice a changed tool list.
A server can have so many tools that their descriptions would fill the chat (Linear has 151, about 500,000 characters).
Past 20,000 characters, `open_server` answers with one line per tool, and gives any in full when called again with their names (`tools: ["name"]`).
Those tools then stay off the app's own list, and `use_tool` calls them.

Until a server is opened, nothing of it runs, and the access process isn't asked.
After that, every rule holds as before: the access process still decides, and still asks you about writes.

## Where the lists are

In the workspace's `02-shared-references/capability-registry.md`, in its JSON block:

```json
{"mcp_projects": {
  "every": [],
  "repos": {"owner/name": ["linear-sy", "sy-health"]},
  "servers": {"linear-sy": {"about": "Linear, through Synapse."}}
}}
```

- `every`: servers all projects start with.
- `repos`: a project's git remote, and the servers it starts with.
- `servers`: optional. `about` is what an agent reads to decide whether to open one.

Synapse only reads this file. It never writes it, and never runs a program from the workspace to get the answer.

## Which project, which workspace

- The project is the git remote of the folder the chat is in. Clones and worktrees match. Cursor names its open folders itself (`WORKSPACE_FOLDER_PATHS`), and any of them counts.
- `sy-health` follows the lists of the workspace it serves. A service follows every workspace this device knows, and starts when any of them lists it.
- A change to the lists holds from the next chat.

The code is `crates/sy/src/tool_lists.rs` (the choice) and `crates/sy/src/standby.rs` (the two tools).
