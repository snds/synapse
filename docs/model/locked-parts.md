# Locked parts

`locked-parts.json`, at the workspace root: the parts that are a clear risk
([integration-ratings.md](integration-ratings.md)) and what was decided about each. Code:
`sy_model::sources::locked` and `sy_source::integrate::locked`.

| A clear risk that | Can be |
|---|---|
| hides instructions | left out only. Reading it is the harm, so a lock wouldn't help |
| is known malware | nothing: the whole repository is refused |
| is anything else | left out, or added as a locked copy with `<part>/locked` in `consent` |

## What a lock does

- **The part is `quarantined` in `sources.lock`.** An app or router that doesn't know this file sees a part out of use,
  so it never reads or runs it.
- **It is only given to a caller that sends `limits: true`** to `integrations_fit` or `integrations_part`. That caller
  promises to keep the chat away from saved keys, to ask before anything is sent, and to run none of the part's scripts.
- **An agent can't ask for any of this.** The MCP server leaves out approving and unlocking, and drops `limits` and
  `<part>/locked` from what an agent sends.
- **It is a link, never a copy in the workspace.** The copy on each device can't be written to. Its hash is kept beside
  the copies, and one that no longer matches is refused (`copy: "changed"`). `integrations_copies` with `id` and `part`
  gets a clean one.
- **An npm package is the exception.** It sits in npm's own cache, which npm checks, so it isn't made read-only.
- **Restoring isn't a way around it.** `integrations_hold` refuses. `integrations_unlock` lifts the lock on every device,
  and the mark stays, with the day.

The lock guards against accidents and against another tool changing the copy. It can't stop a program that already runs
as the person.

## The file

Each mark has the integration, the part, the version it was looked at, the reasons with their lines, and the day. A mark
holds for that version only. `left_out` marks one that wasn't added, so it can't be switched on later as if it were
ordinary. `unlocked` is the day the person unlocked it.
