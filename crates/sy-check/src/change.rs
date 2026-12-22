//! What a fix changes, in one plain sentence per check (Sean's app feedback, 2026-10-28: "say
//! what changes in a short, plain sentence"). An issue's `fix` is written for whoever does the fix
//! and may cite the model or a decision; this is what a person reads before an agent makes it, so
//! it never does. It names the change, not the rule behind it.

/// Each check's change, in plain words.
const CHANGES: &[(&str, &str)] = &[
    (
        "batons.index",
        "The links to the baton's older history are written in, and its index is made again.",
    ),
    (
        "batons.size",
        "Older history moves out of the baton into its history folder, word for word.",
    ),
    (
        "batons.template",
        "A Live handoff section is added, with the usual fields to fill in.",
    ),
    (
        "skills.registry-stale",
        "The skills registry is rebuilt from each skill's frontmatter.",
    ),
    (
        "chain.acyclic",
        "One link in the loop of prerequisites is removed, so the loop ends.",
    ),
    (
        "changes.ledger",
        "The broken ledger line is corrected by a new row below it; old rows are never edited.",
    ),
    (
        "coverage.accounted",
        "The file gets a layout rule, or is left out on purpose with a reason.",
    ),
    (
        "coverage.should-move",
        "The project moves to the Projects folder.",
    ),
    (
        "coverage.too-large",
        "The file is split or made smaller, so its text can be read.",
    ),
    (
        "facts.drift",
        "The copied value is brought back in line with where the fact lives.",
    ),
    (
        "facts.markers",
        "The broken fact marker is fixed, or the fact moves out of the skill into a linked note.",
    ),
    (
        "facts.view-current",
        "The view is made again from its definition.",
    ),
    (
        "frontmatter.portable",
        "Values that some readers would read wrongly are quoted or tidied.",
    ),
    ("identity.present", "Each file gets a permanent ID."),
    (
        "identity.unique",
        "The copies get new IDs; the original keeps its own.",
    ),
    (
        "lifecycle.superseded",
        "The replaced file is archived, or points at the file that replaced it.",
    ),
    (
        "obsidian.agent-runner",
        "Nothing changes here: you turn the Copilot setting off in Obsidian.",
    ),
    (
        "links.ambiguous",
        "Each link gets the path of the file you mean.",
    ),
    (
        "links.anchor",
        "Each link names a heading or block mark its note has, or the whole note.",
    ),
    (
        "links.reciprocal",
        "The other skill links back to this one.",
    ),
    (
        "links.resolve",
        "Each broken link points at the right file, or is removed.",
    ),
    (
        "quality.scaffold",
        "Each leftover template placeholder is filled in or removed.",
    ),
    (
        "quality.stub-marker",
        "Each unfinished part is written, or its marker removed.",
    ),
    (
        "session-rules.ended",
        "The rule is retired, or runs one more term if the change evaluator says it still holds.",
    ),
    (
        "session-rules.records",
        "The session-start record is corrected so it matches its format.",
    ),
    (
        "session-rules.unjudged",
        "The rule gets a change-ledger row with a test, or retires at its end date.",
    ),
    (
        "session-rules.verdict",
        "The rule is retired, since the change evaluator found it didn't help.",
    ),
    (
        "skills.description-length",
        "Each description is cut to 1,024 characters or fewer, its detail moved into the skill's body.",
    ),
    (
        "skills.foundation-link",
        "The skill links to the foundation it builds on.",
    ),
    ("skills.outline", "The outline is written out in full."),
    (
        "skills.spec",
        "The skill's header is rewritten so it follows the skill format.",
    ),
    (
        "skills.thin-description",
        "The description says what the skill does and when to use it.",
    ),
    (
        "sources.disconnected",
        "Nothing changes: the entry stays so you can see where the item came from.",
    ),
    (
        "sources.licence",
        "The item is checked against its new licence, then kept, replaced or retired.",
    ),
    (
        "sources.local-drift",
        "Your edits to the adopted copy are kept and judged, or the pinned bytes are put back.",
    ),
    (
        "sources.lock",
        "The sources list is corrected so it reads again.",
    ),
    (
        "sources.missing",
        "The adopted copy is put back, or its entry is removed from the sources list.",
    ),
    (
        "sources.upstream-drift",
        "The update from the source is applied, or left waiting.",
    ),
    (
        "structure.schema",
        "Each value that doesn't fit its file type is corrected.",
    ),
    (
        "tools.manifest",
        "Each script gets a small file that says how to run it.",
    ),
    (
        "tools.manifest-honesty",
        "The tool's description is corrected to match what it does.",
    ),
    ("tools.run", "The tool's settings are fixed so it runs."),
    (
        "validity.expired",
        "Its last valid day moves later, or it moves to the archive with what replaced it.",
    ),
    (
        "validity.range",
        "Its dates are written as real dates, the last on or after the first.",
    ),
    (
        "values.standard-form",
        "Dates, times and languages are written in their standard form.",
    ),
];

/// What fixing an issue of `check` changes, in a plain sentence, when the check is known.
pub fn plain(check: &str) -> Option<&'static str> {
    CHANGES.iter().find(|(c, _)| *c == check).map(|(_, s)| *s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sentence_is_plain_and_short() {
        for (check, s) in CHANGES {
            assert!(
                !s.contains('§') && !s.contains("(D") && !s.contains('`'),
                "{check}: {s}"
            );
            assert!(s.ends_with('.') && s.len() <= 120, "{check}: {s}");
        }
    }

    #[test]
    fn known_checks_have_a_sentence() {
        assert!(plain("facts.markers").is_some());
        assert!(plain("skills.description-length").is_some());
        assert_eq!(plain("no.such-check"), None);
    }
}
