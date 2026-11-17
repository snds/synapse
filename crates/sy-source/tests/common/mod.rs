//! Helpers the adapter tests share: fixture copies, local git repositories and a fixture HTTP.
//! Nothing here reaches the network.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use sy_model::sources::{Source, SourceKind};
use sy_source::{Context, Http};

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Copies a fixture tree into `to`.
pub fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let next = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_tree(&e.path(), &next);
        } else {
            std::fs::copy(e.path(), next).unwrap();
        }
    }
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=test@example.com",
            "-c",
            "user.name=Test",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A local git repository holding the fixture, with one commit. Returns its HEAD.
pub fn repo(fixture_name: &str, at: &Path) -> String {
    copy_tree(&fixture(fixture_name), at);
    git(at, &["init", "--quiet"]);
    commit_all(at, "first")
}

pub fn commit_all(at: &Path, msg: &str) -> String {
    git(at, &["add", "-A"]);
    git(at, &["commit", "--quiet", "-m", msg]);
    git(at, &["rev-parse", "HEAD"])
}

pub fn source(id: &str, kind: SourceKind, location: &str) -> Source {
    Source {
        id: id.to_owned(),
        kind,
        location: location.to_owned(),
        git_ref: None,
        enabled: true,
        muted: true,
        rank: 2,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    }
}

/// Answers GETs from a map of URL to bytes, and records each URL asked for.
#[derive(Default)]
pub struct Fixtures {
    pub pages: BTreeMap<String, Vec<u8>>,
    pub asked: Mutex<Vec<String>>,
}

impl Http for Fixtures {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        self.asked.lock().unwrap().push(url.to_owned());
        self.pages
            .get(url)
            .cloned()
            .ok_or_else(|| format!("{url} answered 404"))
    }
}

/// A context whose workspace and cache are folders under `base`, with no network.
pub fn context(base: &Path) -> Context {
    let ws = base.join("workspace");
    std::fs::create_dir_all(&ws).unwrap();
    Context::new(ws, base.join("cache")).with_http(Arc::new(Fixtures::default()))
}

/// A scratch folder outside the workspace to fetch into.
pub fn scratch(base: &Path) -> PathBuf {
    let d = base.join("scratch");
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub fn paths(l: &sy_source::Listing) -> Vec<&str> {
    l.items.iter().map(|i| i.path.as_str()).collect()
}

pub fn item<'a>(l: &'a sy_source::Listing, path: &str) -> &'a sy_source::Item {
    l.items
        .iter()
        .find(|i| i.path == path)
        .unwrap_or_else(|| panic!("no item {path} in {:?}", paths(l)))
}
