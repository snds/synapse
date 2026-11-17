# Detecting agent apps and wiring them: `sy setup detected`

`sy setup detected <workspace>` finds the agent apps on this computer and plans wiring them all.
A person applies the plan once, and every app kept is wired.
This is Stage L item L6.1, the guided start's detect and wire steps ([plan 18 §7.2](../plan/18-workspace-layers.md#72-the-guided-start-d243), steps 1 and 4).

## Detecting

- It runs the surface catalog's detection rules (`catalog/surfaces.json`), and nothing else.
- Each rule asks one thing: does a path exist, is a command on PATH, is an app bundle in `/Applications` or `~/Applications`, which editors hold an extension.
- It opens no config file. The only file it reads is an app bundle's own `Info.plist`, for the version.
- It never tries a network port, so model servers found only by their port aren't looked for.
- Model runners (`local-llm`) and people's own apps (`human`) aren't agent apps, so they aren't listed.
- It takes a few milliseconds. The result says how long.

Each app found comes with:

- **How it was found:** one plain line per rule that matched, such as "the command `claude` on PATH".
- **Enforced or advised** (D266). Enforced means a hook can pause a write (Claude Code). Advised means a collision is a warning and the git pre-commit hook is the hard stop.
- **Whether it has a connector** (hooks Synapse writes, L5.2), and whether that hook format was checked on a device.

## One plan

- Each app's part is exactly `sy setup <app>`'s plan ([app-setup.md](app-setup.md)): its hooks and its rules block.
- `--only codex,cursor` keeps only those. `--skip cline` leaves one out. Each app left out is listed, with why.
- If two apps read the same file, the first app's part writes it, and the second says so.
- The plan has an id: a hash of every write's file, its text now, and its text after.
- Planning writes nothing.

## Applying it

- `--apply` writes the whole plan. Each file gets a backup and an install record, as for `sy setup <app>`.
- An agent's shell is refused. An agent can only show the plan and ask the person to run it.
- `--expect <id>` refuses a plan whose id isn't the one the person reviewed.
- Every file is checked before anything is written. If one changed since the plan, nothing is written.
- Undo is per app: `sy setup <app> <workspace> --uninstall`, or `sy uninstall` for everything.
- The MCP entry and the contract section aren't part of the plan. The output says whether each is in place and which command places it, as `sy setup <app>` does.

## In code

`sy_surface::wire`:

- `detect(catalog, env)` gives `Detected`: the apps found, how many were checked, and the time taken.
- `plan(catalog, env, found, choice, workspace, sy, installs)` gives `WirePlan`: one `Part` per app (its `connect::Setup`), what was left out, and the id.
- `apply(plan, installs, now, by)` writes it. `Applier` carries the agent sign (`sy_access::install::agent_sign`) and the expected id.
- For tests, `SY_APP_DIRS` (a PATH-style list) replaces the app folders, so a fake home holds the app bundles too.

## What the SY-81 screen needs from here

- `sy setup detected <workspace> --json` gives: each app found (label, kind, how it was found, version, enforced or advised, connector, verified), the plan per app (writes with their text, skipped with why), what was left out, the plan id, the MCP entries missing, the contract section's state, and the command to apply.
- The screen's tick boxes map to `--only` and `--skip`. Changing them gives a new plan and a new id.
- Applying is a person's click. The service should call `sy_surface::wire::plan` and `wire::apply` with the reviewed id as `expect`, as Settings → Agent apps does for one app.
- Not built here: a service endpoint and TypeScript bindings for these types. They belong with the screen.
