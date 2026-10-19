# Writing a skill

Every skill in `03-skills/` follows these rules, whoever writes it. They're the defaults the first scans of real workspaces taught.

- **A folder and a `SKILL.md`.** The folder's name is the skill's `name`.
- **Inside the Agent Skills spec.** Only `name` and `description` at the top of the frontmatter; everything else under `metadata`, as text, lists comma-separated.
- **Triggers in `metadata.triggers`, never only in the description.** Every skill has them, a spoke as much as a hub. A trigger is a phrase someone would actually type.
- **A description of 1,024 characters or fewer** that says what the skill does and when to use it.
- **A hub and its spokes.** A hub owns a domain and routes to its spokes; a spoke does one job well. A spoke names its hub in `metadata.hub`.
- **No hard prerequisites across domains.** When one domain needs another, link it from the body where it's needed.
- **Lenses only where they serve.** A check that runs after the work (`governed_by`) belongs to the domains it checks.
- **Project skills say so** with `metadata.project`, and never act as a domain's hub.
- **Written at the person's level in this domain.** A beginner's skill teaches the basics; an expert's captures their own judgment.
- **One source per rule.** When a rule changes, the old note says what replaced it.
