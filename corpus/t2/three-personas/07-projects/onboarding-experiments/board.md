# onboarding-experiments — board

_Task board for this project. Tag tasks with `#status/todo`, `#status/doing`,
or `#status/done`. If you have the **Dataview** community plugin, the queries
below auto-populate; if not, the plain checklists are the source of truth._

## Doing
```dataview
TASK FROM "07-projects/onboarding-experiments" WHERE contains(tags, "#status/doing")
```
- [ ] _(a task in progress)_ #status/doing

## To do
```dataview
TASK FROM "07-projects/onboarding-experiments" WHERE contains(tags, "#status/todo")
```
- [ ] _(a queued task)_ #status/todo

## Done
```dataview
TASK FROM "07-projects/onboarding-experiments" WHERE contains(tags, "#status/done")
```
- [x] _(a finished task)_ #status/done

