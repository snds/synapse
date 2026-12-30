# `wsx` parity (Stage 3 item 14, C12)

**Status (2026-12-28):** all 11 of `wsx`'s promises are met, each with a test. The last two were closed for [SEA-154](https://linear.app/snds/issue/SEA-154): skills written from cited sources (row 3), and the MCP server (row 6). On 2026-12-30 its commands were compared too ([below](#commands-the-promises-dont-cover)), the one real gap was closed, and Sean had project 18 archived ([D293](../plan/decisions.md#d293)). The dated notes in other rows are as they were on 2026-10-18.

The promises are the ones `wsx`'s own `VALIDATION.md` makes. "Met" means `sy create` keeps the promise for the same reason `wsx` does, not that it makes the same files: `sy create` writes this workspace's numbered layout with permanent IDs and model v1 from the first write, which `wsx` doesn't.

| # | `wsx` promises | `sy create` | Shown by |
|---|---|---|---|
| 0 | **Skills match your level, per domain** (the headline: a hobbyist's skill teaches, an expert's captures judgment) | **Met.** Each skill is written at its domain's level with `wsx`'s altitudes; a staff expert's adds setting the bar. | `create::tests::a_skill_is_written_at_its_level` |
| 1 | **Your workspace is yours:** an Obsidian vault and a git repository, no vendor lock-in | **Met.** Plain markdown with wikilinks in a folder you pick, a git repository with its first commit (`--no-git` to skip), nothing tied to an app. | `create::tests::a_new_workspace_can_be_a_git_repository_with_its_first_commit` |
| 2 | **Personal context stays walled:** separate files, the private one local only | **Met.** Walled workspaces keep `06-context/personal.md` in `.gitignore`, so it's never committed; the contract says never to copy from it into work files. The index leaves it out too, with or without git, so no MCP tool can find, read or change it. `wsx`'s server could be asked for it with a flag; ours can't. Until 2026-12-28 a workspace made with `--no-git` did index it. | `create::tests::a_new_workspace_can_be_a_git_repository_with_its_first_commit` (the personal file isn't tracked); `mcp::tests::a_walled_personal_file_never_reaches_an_agent`; `sy-index`'s `a_workspace_without_git_keeps_its_own_ignore_rules`; `create::tests::every_t2_profile_makes_a_clean_workspace_that_routes` (walled profiles) |
| 3 | **Skills fuse your judgment with industry-leading references,** citing their sources | **Met.** `sy create write-skills <workspace> --sources` has an agent write each outline from at least two sources it finds on the web, at the outline's level. The engine refuses an answer with a missing, undated or uncited source, or a quote over 15 words. `sy harness research` does the same for skills a harness needs ([plan 10](../plan/10-harness-compiler.md#6-the-reference-track-d129)). As with `wsx`, your judgment comes in through the outline and your review: the writer never sees your profile, because it searches the web. | `crates/sy-harness/tests/research.rs` (a scripted agent; one real run of `sy harness research` is in plan 10, and `--sources` hasn't had one yet) |
| 4 | **Nothing from an unvetted source installs silently** | **Met, by having nothing to install.** `sy create` fetches nothing: its templates and pattern skills are in the app, checked in CI for anyone's content (U9). | `scripts/template-check.py --self-test` |
| 5 | **It works with more than one AI:** Claude Code, Cursor, Codex and `AGENTS.md`, a context pack for chats without files | **Met.** `AGENTS.md`, pointers for Claude, Gemini, Cursor, Copilot and Windsurf, and `.agents/context-pack.md` to paste into a chat that can't read files. | `create::tests::a_new_workspace_can_be_a_git_repository_with_its_first_commit` (the pack is tracked); every T2 profile's file list |
| 6 | **A universal MCP server** (part of `wsx`'s row 5) | **Met.** `sy-service --mcp <workspace>` serves any workspace, created or not, to any MCP client, with [ten tools](../stage-l/mcp-tools.md). See the comparison below. | `crates/sy-service/src/mcp/tests.rs` |
| 7 | **A stranger can't accidentally ship a half-built workspace:** lint fails on unfilled skeletons | **Met.** `sy check` reports every skill still an outline (`skills.outline`, medium), with how to finish it; Health lists them. The Create gate allows them, because Create makes them. | `create::tests::every_t2_profile_makes_a_clean_workspace_that_routes` (one outline per domain skill); `scripts/t2-check.py` |
| 8 | **The rigor keeps working after the generator is done:** every workspace ships the skill-authoring rule | **Met.** `01-frameworks/skill-authoring.md` (the learned defaults), which `AGENTS.md` points every new skill to. | every T2 profile's file list |
| 9 | **You choose where it lives,** and `wsx` never touches your accounts | **Met.** A new folder you pick; nothing is pushed, no account is touched. (`wsx remote`'s hosting suggestions aren't carried over.) | `sy create` refuses anything but a new or empty folder (`sy_plan::write`) |
| 10 | **It runs on your tools and your tokens:** no API key, no model calls of its own | **Met.** `sy create` makes no model calls. `sy create write-skills` uses your own Claude Code sign-in, only after showing the cost and only on `--yes`, with no tools for the agent. `sy surfaces` finds the agent apps you have. | `author::tests::the_writer_has_no_tools_and_runs_stop_at_their_budget` |

**Same inputs, both tools:** `scripts/t2-check.py` makes each of T2's ten profiles with `sy create` and checks it against the workspace `wsx` made from the same profile: every skill, project and note `wsx`'s has is there, each expected request loads its skill in both, and the created one has no issue but its outlines, while `wsx`'s fail gate 3 on its own conventions template.

## The two MCP servers, tool by tool

| `wsx`'s tool | In `sy` |
|---|---|
| `context_load` (profile, project context, session log) | `rules` gives the contract, session rules and notices; `directions` and `read` give the files |
| `skills_search` | `search`, or `directions` with the request |
| `skills_load` | `directions` with the skill's name (what to read first, too), then `read` |
| `session_start` | `rules` |
| `session_end` (writes a note into the workspace) | `propose_change`: the note is a proposal a person accepts. No tool writes a workspace file (D249) |
| `reconcile` | Nothing to match: `wsx`'s only answered that it wasn't built |

`wsx` put a server file inside each workspace, which needed only Python. Ours needs the app installed. That is the one thing given up, and it is why the server can check, review and undo.

## Commands the promises don't cover

`wsx` has commands its eleven promises never mention. Compared on 2026-12-30, before archiving it:

| `wsx` command | In Synapse |
|---|---|
| `ingest` (bring outside notes in, never a file with a secret) | **Was a gap, now closed.** Import into this workspace brought files in without looking for secrets. It now holds back any file that looks like it has a password, key or token, and names the line, never the value. It goes by look, so a password made of plain words can still pass. `merge::tests::a_file_with_a_secret_is_held_back_and_cannot_be_chosen` |
| `bridge extract` (another AI tool's saved memory) | Import that tool's memory folder; its notes come in under one project. `merge::tests::another_tools_memory_folder_comes_in_as_notes` |
| `bridge point`, `scan` | `sy setup`, `sy surfaces` |
| `examine`, `consume`, `diagnose`, `health`, `reach`, `verify`, `lint` | `sy import inventory`, `sy check`, `sy routing test`, and Checks in the app |
| `upgrade`, `restructure`, `wire`, `reindex` | Fixes, `sy cleanup`, `sy registry build` and import, each as a proposal with undo |
| `interview` (resume a stopped one) | The interview keeps its answers and picks up where it stopped |
| `project new`, `skill add` | New project and New skill in the app |
| `resolve`, `search` | Sources and the adopt gate |
| `identity`, `ssh-setup`, `remote --scope` | `sy access` |
| `session`, `compact`, `sync` | `sy sessions`, handoffs, and nightly upkeep |
| `loadset`, `dispatch` | `sy route`, `sy directions` |

**Left out on purpose:**

- **The zip for someone without Synapse.** They need the app now.
- **`push` and `collab`.** Synapse never pushes a new workspace or changes who can open a repository.
- **`project adopt`'s record of a repository.** New project makes the page; you add the link to the repository.
- **`canvas harvest` and `dest`.** They copied one editor's local files into chosen folders.
