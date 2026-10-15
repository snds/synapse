//! Stage 0 spike: can the index read all of a workspace in under 3 seconds?
//!
//! Walks the tree (respecting .gitignore), reads every text file in parallel, parses Markdown
//! frontmatter with serde-saphyr (D74) and links with pulldown-cmark (wikilinks on), then loads
//! nodes, links and a full-text index into SQLite (FTS5). Prints one JSON line of timings.
//!
//! Usage: index-speed <workspace-root> [db-path]   (db-path defaults to an in-memory database)

use pulldown_cmark::{Event, Options, Parser, Tag};
use rayon::prelude::*;
use rusqlite::{Connection, params};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

const TEXT_EXT: &[&str] = &["md", "json", "jsonl", "yaml", "yml", "toml", "txt", "py", "js", "ts", "tsx", "rs", "sh", "css", "html", "csv", "mdc"];
const FTS_MAX_BYTES: usize = 2 * 1024 * 1024;

struct Doc {
    path: String,
    kind: &'static str,
    title: Option<String>,
    frontmatter: Option<Result<usize, String>>, // Ok(number of top-level keys) or the parse error
    links: Vec<String>,
    body: Option<String>,
    bytes: usize,
}

fn split_frontmatter(text: &str) -> (Option<&str>, &str) {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rest = match t.strip_prefix("---\n").or_else(|| t.strip_prefix("---\r\n")) {
        Some(r) => r,
        None => return (None, t),
    };
    for marker in ["\n---\n", "\n---\r\n"] {
        if let Some(end) = rest.find(marker) {
            return (Some(&rest[..end]), &rest[end + marker.len()..]);
        }
    }
    if let Some(stripped) = rest.strip_suffix("\n---") {
        return (Some(stripped), "");
    }
    (None, t)
}

fn parse(root: &Path, path: &Path) -> Option<Doc> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !TEXT_EXT.contains(&ext.as_str()) {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let len = bytes.len();
    let rel = path.strip_prefix(root).ok()?.to_string_lossy().into_owned();
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Some(Doc { path: rel, kind: "binary", title: None, frontmatter: None, links: vec![], body: None, bytes: len }),
    };
    if ext != "md" {
        let body = (len <= FTS_MAX_BYTES).then_some(text);
        return Some(Doc { path: rel, kind: "text", title: None, frontmatter: None, links: vec![], body, bytes: len });
    }
    let (fm, body) = split_frontmatter(&text);
    let mut title = None;
    let frontmatter = fm.map(|y| match serde_saphyr::from_str::<serde_json::Value>(y) {
        Ok(v) => {
            title = v.get("title").and_then(|t| t.as_str()).map(str::to_owned);
            Ok(v.as_object().map_or(0, |o| o.len()))
        }
        Err(e) => Err(e.to_string().lines().next().unwrap_or("").chars().take(160).collect()),
    });
    let mut links = Vec::new();
    let mut in_h1 = false;
    let mut h1 = String::new();
    let opts = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_WIKILINKS | Options::ENABLE_STRIKETHROUGH;
    for ev in Parser::new_ext(body, opts) {
        match ev {
            Event::Start(Tag::Link { dest_url, .. }) => links.push(dest_url.into_string()),
            Event::Start(Tag::Heading { level: pulldown_cmark::HeadingLevel::H1, .. }) if h1.is_empty() => in_h1 = true,
            Event::Text(t) if in_h1 => h1.push_str(&t),
            Event::End(pulldown_cmark::TagEnd::Heading(_)) => in_h1 = false,
            _ => {}
        }
    }
    if title.is_none() && !h1.is_empty() {
        title = Some(h1);
    }
    Some(Doc { path: rel, kind: "markdown", title, frontmatter, links, body: Some(text), bytes: len })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = PathBuf::from(args.get(1).expect("usage: index-speed <root> [db]"));
    let db = args.get(2).map(String::as_str).unwrap_or(":memory:");

    let t0 = Instant::now();
    let mut paths = Vec::new();
    let walker = ignore::WalkBuilder::new(&root)
        .hidden(false)
        .filter_entry(|e| e.file_name() != ".git")
        .build();
    for entry in walker.flatten() {
        if entry.file_type().is_some_and(|t| t.is_file()) {
            paths.push(entry.into_path());
        }
    }
    let t_walk = t0.elapsed();

    let docs: Vec<Doc> = paths.par_iter().filter_map(|p| parse(&root, p)).collect();
    let t_parse = t0.elapsed();

    let mut conn = Connection::open(db).expect("open db");
    conn.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
         CREATE TABLE nodes(path TEXT PRIMARY KEY, kind TEXT, title TEXT, bytes INTEGER, fm_ok INTEGER);
         CREATE TABLE links(src TEXT, target TEXT);
         CREATE VIRTUAL TABLE fts USING fts5(path UNINDEXED, title, body, tokenize='unicode61 remove_diacritics 2');",
    )
    .expect("schema");
    let tx = conn.transaction().expect("tx");
    {
        let mut n = tx.prepare("INSERT INTO nodes VALUES (?1, ?2, ?3, ?4, ?5)").unwrap();
        let mut l = tx.prepare("INSERT INTO links VALUES (?1, ?2)").unwrap();
        let mut f = tx.prepare("INSERT INTO fts VALUES (?1, ?2, ?3)").unwrap();
        for d in &docs {
            let fm_ok = d.frontmatter.as_ref().map(|r| r.is_ok() as i64);
            n.execute(params![d.path, d.kind, d.title, d.bytes as i64, fm_ok]).unwrap();
            for t in &d.links {
                l.execute(params![d.path, t]).unwrap();
            }
            if let Some(b) = &d.body {
                f.execute(params![d.path, d.title, b]).unwrap();
            }
        }
    }
    tx.commit().expect("commit");
    let t_insert = t0.elapsed();

    let hits: i64 = conn.query_row("SELECT count(*) FROM fts WHERE fts MATCH 'passkey OR wikilink'", [], |r| r.get(0)).unwrap();
    let t_query = t0.elapsed();

    let md = docs.iter().filter(|d| d.kind == "markdown").count();
    let with_fm = docs.iter().filter(|d| d.frontmatter.is_some()).count();
    let fm_errors: Vec<String> = docs
        .iter()
        .filter_map(|d| match &d.frontmatter {
            Some(Err(e)) => Some(format!("{}: {}", d.path, e)),
            _ => None,
        })
        .collect();
    let out = serde_json::json!({
        "files_walked": paths.len(),
        "indexed": docs.len(),
        "markdown": md,
        "with_frontmatter": with_fm,
        "frontmatter_errors": fm_errors.len(),
        "frontmatter_error_samples": fm_errors.iter().take(8).collect::<Vec<_>>(),
        "links": docs.iter().map(|d| d.links.len()).sum::<usize>(),
        "binary_or_non_utf8": docs.iter().filter(|d| d.kind == "binary").count(),
        "bytes_read": docs.iter().map(|d| d.bytes).sum::<usize>(),
        "fts_hits_sample": hits,
        "db": db,
        "ms": {
            "walk": t_walk.as_millis(),
            "read_parse": (t_parse - t_walk).as_millis(),
            "sqlite_insert": (t_insert - t_parse).as_millis(),
            "query": (t_query - t_insert).as_millis(),
            "total": t_query.as_millis(),
        }
    });
    println!("{out}");
}
