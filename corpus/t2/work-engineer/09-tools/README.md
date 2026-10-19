# Tools — the workspace's own scripts

_Small, zero-dependency maintenance/validation scripts this vault runs on **itself**.
They read your own frontmatter and registry — there is no hardcoded content. Back to [[HOME]]._

The `wsx` CLI (copied into `.wsx/`, run via `python3 wsx.py …`) is the front door; these
are the pieces it and the hooks call:

- **build-registry.py** — regenerate `03-skills/skills.registry.json` from every
  skill's front matter (the machine index the trigger-router reads).
- **build-related.py** — (optional) weave the typed `## Related` graph across skills.
- **skill-loadset.py** — utterance → ordered `SKILL.md` paths from declared triggers
  (never ingest the registry).
- **close-out-dispatch.py** — named detector for a produce hub (`wsx verify`/`lint`/`health`
  or honest skip). Non-zero exit.
- **reachability.py** — well-formed ≠ reachable: layer-0 files, silent hubs, knowledge routes.
- **validate.py** — verify + lint + health + reach + secret-scan of vault notes.
- Extra validators (link/workspace/integrity, terminology) install as an optional module.
- **github-action.yml** — copy into `.github/workflows/` on a *personal-solo* repo only.

Run them via the CLI: `python3 wsx.py health`, `python3 wsx.py lint`, `python3 wsx.py emit all`.
