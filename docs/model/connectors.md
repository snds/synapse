# Connectors

A connector reads one connected source and says what it holds.
It can also copy one item out into a scratch folder.
This is Stage L item L2.1 ([plan 18 §4](../plan/18-workspace-layers.md#4-layer-1-sources), T8; D232).
The code is the `sy-source` crate.

## What a connector does, and what it never does

- It **lists** a source's items. Each item has a path in the source, a kind and a content hash.
- It **fetches** one item into a folder outside the workspace. The copy must still have the hash it was listed with; if not, the copy is removed and the error says to list again.
- It **never writes the workspace.** A fetch into the workspace is refused. Checkouts live in the app's cache folder.
- It **never adopts.** Placing an item in the workspace, pinning it and recording it is the adopt gate (L2.4).
- A **new source starts muted** (security review LS3). `sy_source::connect` adds it at the end of the order, and the lock changes only through a proposal.

## One adapter per format

Each format has its own adapter and its own fixture test, so a format that changes breaks one adapter, not the app (plan 18 T8).
Listing every source lists each on its own; one broken source never stops the others.

| Source kind | Adapter | Reads | Location |
|---|---|---|---|
| `workspace` | `workspace` | The workspace's files, classified by its dialect (L0.3) | `.` |
| `git-repo` | `git` | A read-only checkout in the cache, at the source's `ref` | `owner/repo`, an `https://` URL, or a local repository |
| `git-repo` | `folder` | A local folder that isn't a repository, read in place | A local path |
| `plugin-marketplace` | `marketplace` | `.claude-plugin/marketplace.json` | As for `git-repo` |
| `skill-index` | `skills-sh` | skills.sh's lock file, versions 1 to 3 | The lock, or the folder that holds it |
| `package-manifest` | `apm` | `apm.yml`, and `apm.lock.yaml` when there is one | The manifest, or its folder |
| `mcp-registry` | `mcp-registry` | The registry's `v0/servers` list, page by page | The registry's `https://` address |

A relative local path is read from the workspace root.

### How items are found in a tree

The git, folder and marketplace adapters share one scan:

| Shape | Kind | The item is |
|---|---|---|
| A folder holding `SKILL.md` | skill | the folder |
| A folder holding `.claude-plugin/plugin.json` | plugin | the folder; what's inside is listed too, tagged with the plugin |
| `agents/*.md` | agent | the file |
| `commands/**/*.md` | command | the file |
| `hooks/hooks.json` | hook | the file |
| `.mcp.json` | mcp-server | the file |
| `.cursor/rules/**/*.mdc`, `rules/**/*.md` | rule | the file |

An item that holds a symlink is left out, and the listing's notes say so.

### Per-format details

- **Marketplace.** Each plugin is keyed by its **name**, the way Claude Code's settings and the L0.6 migration key a plugin's switch. Its bytes are in its folder (the item's `dir`). The plugin's skills, agents and commands are listed too. A plugin kept in another repository is listed with no hash and a `remote`; fetching it checks out that repository at its pinned commit.
- **skills.sh.** Each skill is an item at `skills/<name>`. A copy installed beside the lock gives it a hash. Otherwise a fetch checks out its repository.
- **APM.** Each dependency is keyed as `apm.yml` writes it, without its ref (`owner/repo`, or `owner/repo/path` for part of a repository). The lock gives its commit. An MCP dependency is listed at `mcp/<name>`, but the registry fetches servers.
- **MCP registry.** Each server's latest version is an item keyed by its registry name. Its bytes are its `server.json`, written as compact JSON with sorted keys, so the hash is stable.

## Git is run defensively

A checkout never runs the repository's hooks and never follows its submodules.
It writes symlinks as plain files, so a hostile repository can't point an item outside itself.
A location or ref that starts with `-` is refused, so it can't pass as a git option.
Only `https://` addresses are read over the network.
Nothing a connector does holds a token; a private repository uses git's own credential set-up.

## The command line

- `sy sources list <workspace> [<source>] [--json]` lists what each connected source holds.
- `sy sources connect <workspace> <kind>|auto <location> [--ref <ref>]` saves a proposal that adds a muted source. `auto` guesses the kind (`sy_source::detect`).

## What later items build on

- **SY-21, "Connect a source"** (built in L2.9): `detect` gives the kind for a pasted location; `connect` makes the muted record and the proposal; `list` gives the first look at what the source holds. A listing's `notes` are what the screen shows as "left out".
- **L2.2 switches:** an item's `path` is its key: its switch, its preference and its lock entry use it. For a marketplace plugin that key is its name. `category` and `plugin` give the groups. See [switches.md](switches.md).
- **L2.3 listener:** compare two listings: the commit, then each item's hash. Built: see [listener.md](listener.md). Each checkout in the cache is now locked while it is read.
- **L2.4 adopt gate:** `fetch` gives the bytes to preview and scan, with their commit and hash for the lock entry. The licence check is the gate's.
- **L2.7 overlap:** every item has a name and, where the source gives one, a description.
