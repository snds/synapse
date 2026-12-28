# Skill notes

A skill copied from a library is written for everyone.
A **note** says how it should work for this person ([D291](../plan/decisions.md#d291), SEA-155).

The note is `04-preferences/skills/<skill>.md`: a heading and up to six short lines.
It is the person's own file. They can edit or delete it at any time.

The skill itself never changes.
Its pin in `sources.lock` still covers every file it covered before, so a note is never seen as a hand edit, and an update can't erase it.

## Where agents read it

An agent reads the note right after the skill. Where the two differ, the note wins.
Three places say so, so it works in any agent app:

- The `AGENTS.md` that Create writes.
- Synapse's directions, which list the note as the step after its skill. A skill that only loads before the one asked for doesn't bring its note into a request.
- The pointer skills installed in agent apps, when the skill has a note.

## In setup

While the preview is open, one short run on a small model drafts the notes.

- `skills_fit {id, spec, keep}` starts it. `run` is null when there is nothing to fit.
- `skills_fitted {run}` gives the fits, once.
- `start_preview` and `start_write` take the kept ones as `fits`.

It runs only when the person said what they do. A tone alone fits nothing, and personal interests are never sent.
The model sees that, their tone, audience and banned words, and the first 4,000 characters of at most 24 skills.
All of it is marked as data, and the run has no tools.
Its answer is cut to plain lines: no links, no markup, and only skills it was asked about.

With no agent app, or a run that fails or gives nothing usable, every skill is written as it came. Setup never waits on it to write.

## In a workspace that already exists

`sy create fit-skills <workspace>` finds the copied skills with no note and says what a run would cost.
`--yes` runs it and saves one proposal to review.
A note that is already there is never written over.
If `AGENTS.md` doesn't mention the notes yet, the proposal adds that.

The code is `sy_plan::fit`; the service's half is `sy-service`'s `fits`.
