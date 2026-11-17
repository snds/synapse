//! The MCP-registry adapter, from recorded pages (plan 18 T8: its own fixture test).

mod common;

use std::sync::Arc;

use common::*;
use sy_model::sources::{ItemKind, SourceKind, content_hash};
use sy_source::mcp_registry::page_url;

const BASE: &str = "https://registry.example.test";

fn registry(pages: &[(&str, Option<&str>)]) -> Arc<Fixtures> {
    let mut f = Fixtures::default();
    for (file, cursor) in pages {
        f.pages.insert(
            page_url(BASE, *cursor),
            std::fs::read(fixture("mcp-registry").join(file)).unwrap(),
        );
    }
    Arc::new(f)
}

#[test]
fn lists_each_servers_latest_version_across_pages() {
    let t = tempfile::tempdir().unwrap();
    let http = registry(&[
        ("page1.json", None),
        ("page2.json", Some("io.github.example/weather:1.1.0")),
    ]);
    let cx = context(t.path()).with_http(http.clone());
    let s = source("mcp", SourceKind::McpRegistry, BASE);
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.format, "mcp-registry");
    assert_eq!(
        paths(&l),
        ["com.example/notes", "io.github.example/weather"]
    );
    let w = item(&l, "io.github.example/weather");
    assert_eq!(w.kind, ItemKind::McpServer);
    assert_eq!(w.version.as_deref(), Some("1.1.0"));
    assert_eq!(
        item(&l, "com.example/notes").version.as_deref(),
        Some("0.3.0")
    );
    assert!(
        l.notes.iter().any(|n| n.contains("no name")),
        "{:?}",
        l.notes
    );
    assert_eq!(
        http.asked.lock().unwrap().as_slice(),
        [
            "https://registry.example.test/v0/servers?limit=100",
            "https://registry.example.test/v0/servers?limit=100&cursor=io.github.example%2Fweather%3A1.1.0",
        ]
    );
    // The fetched server.json hashes to the listed hash.
    let dest = scratch(t.path());
    let got = sy_source::fetch(&s, w, &cx, &dest).unwrap();
    assert_eq!(Some(got.hash.as_str()), w.hash.as_deref());
    assert_eq!(content_hash(&got.path).unwrap(), got.hash);
    assert_eq!(got.version.as_deref(), Some("1.1.0"));
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&got.path).unwrap()).unwrap();
    assert_eq!(v["name"], "io.github.example/weather");
}

#[test]
fn the_hash_doesnt_depend_on_key_order() {
    use serde_json::json;
    use sy_source::mcp_registry::record_bytes;
    let a = json!({"name": "x", "version": "1", "packages": [{"b": 1, "a": 2}]});
    let b: serde_json::Value =
        serde_json::from_str(r#"{"version": "1", "packages": [{"a": 2, "b": 1}], "name": "x"}"#)
            .unwrap();
    assert_eq!(record_bytes(&a), record_bytes(&b));
}

#[test]
fn a_changed_answer_fails_this_adapter_only() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path()).with_http(registry(&[("changed.json", None)]));
    let s = source("mcp", SourceKind::McpRegistry, BASE);
    let err = sy_source::list(&s, &cx).unwrap_err();
    assert_eq!(err.format, "mcp-registry");
    assert!(err.message.contains("no servers list"), "{err}");
}

#[test]
fn only_https_registries_are_read() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let s = source(
        "mcp",
        SourceKind::McpRegistry,
        "http://registry.example.test",
    );
    assert!(sy_source::list(&s, &cx).is_err());
}
