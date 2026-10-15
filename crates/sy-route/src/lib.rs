//! Router: turns a request into an ordered load set (foundations first), suggestions and after-work lenses, matching skill-loadset.py exactly.
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, item 4.

#[cfg(test)]
mod tests {
    #[test]
    fn builds_on_the_model() {
        assert_eq!(sy_model::MODEL_VERSION, "1.0");
    }
}
