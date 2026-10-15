//! Parser and index: walks a workspace, parses files into nodes and edges by the layout map, and keeps a SQLite index (with full-text search) in the app's data folder, never in the workspace.
//!
//! Scope and exit tests: docs/stage-1/STAGE-1.md, item 3.

#[cfg(test)]
mod tests {
    #[test]
    fn builds_on_the_model() {
        assert_eq!(sy_model::MODEL_VERSION, "1.0");
    }
}
