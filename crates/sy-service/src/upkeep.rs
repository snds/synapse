//! Workspace upkeep is not the user's decision (D193). Some issues are about how the workspace
//! works inside: a baton's size, a file no layout rule covers, a tool manifest's honesty. Without
//! deep knowledge of the workspace a person can't tell how to decide, let alone decide well, so
//! Synapse resolves them for the workspace and keeps a quiet log; they don't count toward Home or
//! the sidebar's badge.
//!
//! Each upkeep check names how Synapse handles it. Batons fix themselves (D100, `conform`); the
//! rest go to an agent that can see what the fix needs (D194), or wait for Synapse's own update.

/// The upkeep checks and how each is handled, in the words Health's log shows.
pub const UPKEEP: [(&str, &str); 5] = [
    (
        "batons.size",
        "Synapse moves older history to the baton's history folder by itself when nothing is lost; standing reference text goes to reference.md beside it",
    ),
    (
        "batons.index",
        "Synapse writes the links to a baton's older history by itself",
    ),
    (
        "coverage.accounted",
        "a layout rule or an exclude for the file, which ships in Synapse's next update; nothing in the workspace changes",
    ),
    (
        "tools.manifest",
        "a manifest beside the script; it waits here until an agent that can read the script is handed it (Hand to an agent)",
    ),
    (
        "tools.manifest-honesty",
        "the manifest's safety, corrected by an agent that can read the tool's source; it waits here until one is handed it (Hand to an agent)",
    ),
];

/// Whether a check is upkeep.
pub fn is_upkeep(check: &str) -> bool {
    UPKEEP.iter().any(|(c, _)| *c == check)
}
