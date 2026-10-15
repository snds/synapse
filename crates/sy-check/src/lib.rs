//! Checks: the model's built-in checks, plus the tool runner (D78, D80) that runs workspace tools from their tool.json manifests and collects their results.
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, item 5 and 6.

#[cfg(test)]
mod tests {
    #[test]
    fn builds_on_the_model() {
        assert_eq!(sy_model::MODEL_VERSION, "1.0");
    }
}
