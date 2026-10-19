# Skills

Reusable expertise the AI loads **only when relevant**. Organized as **hubs**
(broad areas) and **spokes** (sub-specialties). Each skill is a folder with a
`SKILL.md` (front matter: `name`, `description`, `triggers`, `domain`, `hub`,
`source`).

- **Pulled** skills (from a registry) are read-only; patches live in an overlay.
- **Generated** skills (your unique expertise) are authored here.

Run `wsx lint` to check for trigger overlaps. Three cross-cutting hubs ship with the
scaffold (`close-out`, `plan-ahead`, `self-improve`); the interview adds domain hubs.
