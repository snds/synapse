# The Workspace place

Stage L item L3.10, [DESIGN-L](DESIGN-L.md) §2 place 3. Screens SY-30 to SY-33.

**In short:** the app has a Workspace place at `/workspace`.
It shows everything an agent can use, sorted by kind; the summaries agents read first; and each project's context.
It only reads.
Every change it offers is a proposal, reviewed under Checks › Fixes before anything is written.

## The views

| View | Address | Screen | What it shows |
|---|---|---|---|
| Structure | `/workspace` (`kind`, `folder`, `source`) | SY-30 | The kinds with counts, knowledge folders under Knowledge, and the chosen kind as a table: one line, where it came from, and its summary's state. A source filter over the table. One info banner when a file sits outside every project. |
| An item | `/workspace?item=<key>&from=<source>` | SY-31 | The L0 line and L1 overview, the directions in read order with each step's hash in words, then source, version, token cost, validity dates and what it contradicts. "Ask about this" opens the chat scoped to the item. |
| Summaries | `/workspace?tab=summaries` (`summaries`, `entry`) | SY-32 | One folder's four counts, its entries out of date first with hashes then and now, and the chosen entry as it sits in `_summaries.json`. "Regenerate N" saves a proposal and opens it for review. |
| Projects | `/workspace?tab=projects` (`project`) | SY-33 | Each project with its state in words; the chosen project's owner-only ask as the screen's one needs-you block; the four context checks; and what Synapse changed there, each with its rule and notice. |

The chat is scoped by the address: an item's page scopes it to the item, the Projects view to the project (`lib/chat.ts`).

## What it reads

New service methods, read-only, in `crates/sy-service/src/workspace.rs`:

| Method | Gives |
|---|---|
| `workspace_structure {source?}` | `WorkspaceStructure`: each kind's count, every source, and the workspace's knowledge by folder when it sits in more than one |
| `workspace_items {kind?, folder?, source?, text?}` | `WorkspaceItems`: the rows, each with its summary's state and L0 line, and how many each source holds |
| `workspace_item {source, path}` | `WorkspaceItem`: the item, the file an agent reads for it, its size, its validity (`ItemValidity`), what it contradicts (`Contradiction`, with the item when the index has it), its `validity.*` issues and its summary row |

It also calls what earlier items built: `summaries_list` and `summaries_propose` (L3.3), `directions_item` and `directions_check` (L3.4), `project_checks` (L3.6, L3.9) and `corrections` (L3.7).
The app's allow-list has the three `workspace_*` methods, the five `summaries_*` and the three `directions_*`.

## Also built here

- **Projects' checklist** shows a `check` row (a finding only the owner can settle, L3.9) with "Ask about this".
- **The Workspace entry** in Projects lists the finding asks that belong to no one project (`project: false`).

## What isn't built

- **Tree Row (DESIGN-L G3) isn't in the app's Unicron yet.** The kinds tree uses NavSection's tree of NavItems, which carry the indent, count and open/close. It has no per-row switch; switches live on the Sources place.
- **Licence** on SY-31: the index doesn't hold an item's licence, so the row is left out.
- **"On since" a date** on SY-31's subtitle: the index doesn't record when an item was turned on.
- **"Move it"** on SY-30's banner: there is no service call that proposes a move for a misplaced file. The banner offers "Ask about this".
- **"Later"** on SY-33's ask hides it for the page's life only.
- **"Ask my agent"** for summaries (`summaries_ask`, `summaries_take`) is on the allow-list but not on SY-32, which draws only Regenerate.

## Tests

- `cargo test -p sy-service workspace`: structure by kind, knowledge folders, rows with their summary state, an item's file, validity, contradicts and issues.
- `npm test` in `app/`: the address (`places/workspace/route.test.ts`), the words and orders (`places/workspace/model.test.ts`), the chat's scope, and the sidebar.
- The browser build's sample (`app/src/mock/workspace.ts`) draws the Figma frames' rows. Its cases are `workspace:empty` and `workspace:fresh`.
