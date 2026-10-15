//! Writer: the only path that changes files. Proposals with diffs, atomic writes, compare-and-swap, and line-targeted frontmatter edits (D79).
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, item 8.

#[cfg(test)]
mod tests {
    #[test]
    fn builds_on_the_model() {
        assert_eq!(sy_model::MODEL_VERSION, "1.0");
    }
}
