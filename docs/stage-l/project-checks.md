# Organising checks on projects

Stage L item L3.6, [plan 18 §5.3](../plan/18-workspace-layers.md#53-organising-rules-and-course-corrections).

**In short:** `sy check` now looks at the shape of every project.
It reports what's missing or misplaced, and names the workspace rule each finding serves.
It never writes a project's files.
A fix inside a project becomes an ask (L3.9); a fix that touches only workspace files becomes a course correction (L3.7).

## What counts as a project

The layout decides, the same way the steward's fence does ([own-harness.md](own-harness.md#project-files)).
A **project folder** is a folder holding a file the layout types as a project: its README or its baton.
The **projects area** is the folder a project rule puts projects in.
In Sean's layout that is `07-projects`, from `07-projects/*/SESSION-STATE.md` and `07-projects/[0-9][0-9]-*/README.md`.
A wsx workspace keeps its projects there too, as `07-projects/<slug>/PROJECT.md`, which the layout also types as a project.
In PARA it is `Projects` (or `1 Projects`), from `*Projects/*/README.md`.

## The checks

| Check | Finds | Rule it names | Who fixes it |
|---|---|---|---|
| `projects.baton` | A project folder with no baton | The layout's baton rule | Ask |
| `projects.readme` | A project folder with no README (the file the layout types as the project). When the layout names more than one such file, such as `README.md` and `PROJECT.md`, any one of them is enough | The layout's first README rule for the folder | Ask |
| `projects.name` | A folder in the projects area whose name doesn't fit the layout's pattern, so it isn't read as a project | The layout's README rule | Ask |
| `projects.next-action` | A baton whose Live handoff has no Next action, or only the template's placeholder (`baton.schema.json` requires it) | The rule that types the baton | Ask |
| `projects.stray` | A file loose in the projects area, outside every project | The layout's README rule | Ask if the layout types it as project work; otherwise a correction |
| `projects.wrong-layer` | A baton or a `type: project` note outside the projects, or a file inside a project that says it's a skill, knowledge, memory, a framework, a domain or a persona | The layout's project rule | Ask |

Every rule is named as `layout:<pattern>`, exactly as a correction names it, so the steward's first gate accepts it.
Every finding is severity `low`, so these checks never fail a run on their own.
None has a mechanical fix, so `sy check --fix` never touches a project.

Other checks already cover the rest of a project's shape, and the per-project report includes them:
`batons.size` (a baton past its size limit, with history not moved out), `batons.index` (history's links), `batons.template` (no Live handoff), `links.resolve` (a dead link) and `coverage.accounted` (a file no rule types).

## Only conventions the workspace follows

The folder checks (`baton`, `readme`, `name`, `stray`) run only where the workspace follows the rule.
If no project in an area has a baton, a missing baton isn't reported there.
If the layout sees no project at all in an area, that area is skipped.
This keeps a workspace that never kept batons, or one whose dialect doesn't see its projects, free of noise.

## The per-project report (for SY-33 and SY-50)

`sy_check::projects::report(snap, layout, issues)` (or `report_for(index)`) groups a run's issues by project.
Each `ProjectCheck` has the folder, its title, its baton and its findings.
Each `ProjectFinding` carries:

- the issue;
- `rule`: the workspace rule it serves;
- `route`: `ask` or `correction`;
- `delivery`: `live` for what blocks or misleads agents (no baton, no Next action, wrong layer, a dead link, no Live handoff, a fact out of date), and `digest` for the rest (D267).

Files loose in the projects area are filed under the area, with `project: false`.
The types are exported to `app/src/generated` (`ProjectCheck`, `ProjectFinding`, `FindingRoute`, `FindingDelivery`).

What the screens still need, which this item doesn't build:

- **SY-33 (Projects):** a service call or MCP tool that returns `report_for`, and the asks from L3.9 beside each project's findings. Built by L3.9: the `project_checks` service call ([project-asks.md](project-asks.md)).
- **SY-50 (Findings by area):** the area label (`projects`) and the live/digest mark come from here; the schedule and the digest itself are L7.2.

## Results

- The fixture project set (one clean project, one of each defect, a PARA set and a plain layout): every defect found once, nothing else (`cargo test -p sy-check projects`).
- The T3 seeded workspace: its project is clean, and `scripts/t3-check.py` still passes with no extras.
- All ten T2 workspaces (`sy check corpus/t2/<id> --dialect wsx`) and the six T4 workspaces: no project findings, and the same issue counts as before.
- Sean's workspace at `998c0765` (tracked files, employer projects left out): six findings, all real. Two projects without a baton, two without a README, two batons without a Next action.

## wsx projects

Fixed after L3.6: the layout now types `07-projects/*/PROJECT.md` as a project (and `projects/*/PROJECT.md` in the flat wsx layout).
So the T2 workspaces' projects are projects to the engine: these checks see them, and the steward's fence covers them.
They come out clean, since every one has its `PROJECT.md`.
