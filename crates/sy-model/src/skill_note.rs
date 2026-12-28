//! The person's note on a skill from a library (SEA-155, D291): how that skill should work for
//! them. It sits outside the skill's folder, so the skill's pin still matches and an update can't
//! erase it. Whoever tells an agent to read a skill names its note right after it.

/// The folder the notes live in.
pub const DIR: &str = "04-preferences/skills";

/// The note for a skill, by the name of its folder in `03-skills/`.
pub fn path(skill: &str) -> String {
    format!("{DIR}/{skill}.md")
}

/// The note for a skill's `SKILL.md`, when the path is one.
pub fn of(skill_file: &str) -> Option<String> {
    let name = skill_file
        .strip_prefix("03-skills/")?
        .strip_suffix("/SKILL.md")?;
    (!name.is_empty() && !name.contains('/')).then(|| path(name))
}
