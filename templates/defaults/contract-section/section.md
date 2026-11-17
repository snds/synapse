## How this workspace runs

These rules keep the workspace usable by any agent, on any app, from one session to the next.

- **Start of a session:** use the `session-start` skill. It reads `06-context/CRITICAL_FACTS.md`, the project's `SESSION-STATE.md` and the top of `06-context/session-log.md`, and nothing more.
- **End of a session:** use the `session-end` skill. It updates the project's handoff and logs the session, so the next agent starts where you stopped.
- **Finding a skill:** each skill's `metadata.triggers` say which requests it's for. Load only the skills a request calls for; never read every skill. If the `sy` command is installed, `sy route . "<the request>"` lists them in order.
- **Checks:** when `sy` is installed, run `sy check .` before you finish and fix what it finds.
- **Changes are recorded:** a change to how this workspace works is written to `06-context/change-ledger.jsonl`, one line each, so it can be checked later and undone.
- **Starter defaults:** files marked as starter defaults were set up with the workspace. They're meant to be changed. Edit them freely, or replace them.
