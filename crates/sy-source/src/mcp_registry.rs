//! The MCP-registry adapter: the official registry's server list (`GET <location>/v0/servers`,
//! page by page). An `mcp-registry` source's location is the registry's `https://` address, such
//! as `https://registry.modelcontextprotocol.io`.
//!
//! - **Each server is an item** keyed by its registry name (`io.github.owner/server`), kind
//!   `mcp-server`, with its version. Only a server's latest version is listed.
//! - **Its bytes are its `server.json`:** the record, written as compact JSON with sorted keys.
//!   The hash is over those bytes, and a fetch writes exactly them, so the copy's hash matches.
//! - Both shapes of a list entry are read: `{"server": {...}, "_meta": {...}}` and the older bare
//!   record. A page without a `servers` list is this adapter's error (plan 18 T8).
//! - Pages are followed by `metadata.nextCursor`, up to [`MAX_PAGES`]; a repeated cursor stops.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};
use sy_model::sources::{ItemKind, Source};

use crate::{Connector, Context, Error, Fetched, Item, Listing};

pub struct McpRegistry;

const FORMAT: &str = "mcp-registry";

/// The most pages one listing reads.
pub const MAX_PAGES: usize = 200;

/// Servers asked for per page.
pub const PAGE: usize = 100;

/// The registry's own metadata key on each entry.
const OFFICIAL: &str = "io.modelcontextprotocol.registry/official";

fn base(source: &Source) -> Result<String, Error> {
    let b = source.location.trim().trim_end_matches('/');
    if !b.starts_with("https://") {
        return Err(Error::new(
            FORMAT,
            format!("{b}: a registry's location is its https:// address"),
        ));
    }
    Ok(b.to_owned())
}

/// The URL of one page.
pub fn page_url(base: &str, cursor: Option<&str>) -> String {
    let mut u = format!("{base}/v0/servers?limit={PAGE}");
    if let Some(c) = cursor {
        u.push_str("&cursor=");
        u.push_str(&encode(c));
    }
    u
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// One page of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Each server's record, and whether it is the server's latest version.
    pub servers: Vec<(Value, bool)>,
    pub next: Option<String>,
}

/// Reads one page.
pub fn parse_page(bytes: &[u8]) -> Result<Page, String> {
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("not JSON: {e}"))?;
    let list = v
        .get("servers")
        .and_then(Value::as_array)
        .ok_or("the answer has no servers list")?;
    let mut out = Vec::new();
    for e in list {
        let (record, meta) = match e.get("server") {
            Some(s) => (s.clone(), e.get("_meta")),
            None => {
                let mut s = e.clone();
                if let Some(o) = s.as_object_mut() {
                    o.remove("_meta");
                }
                (s, e.get("_meta"))
            }
        };
        let official = meta.and_then(|m| m.get(OFFICIAL));
        let latest = official
            .and_then(|o| o.get("isLatest"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let deleted = official
            .and_then(|o| o.get("status"))
            .and_then(Value::as_str)
            .is_some_and(|s| s == "deleted");
        if !deleted {
            out.push((record, latest));
        }
    }
    let next = v
        .get("metadata")
        .and_then(|m| m.get("nextCursor").or_else(|| m.get("next_cursor")))
        .and_then(Value::as_str)
        .filter(|c| !c.is_empty())
        .map(str::to_owned);
    Ok(Page { servers: out, next })
}

/// A server record's bytes: compact JSON with keys sorted at every level, and a final newline.
pub fn record_bytes(record: &Value) -> Vec<u8> {
    let mut b = serde_json::to_vec(&sorted(record)).expect("a JSON value serializes");
    b.push(b'\n');
    b
}

/// The same value with every object's keys in sorted order, whatever order the registry sent.
fn sorted(v: &Value) -> Value {
    match v {
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sorted(&o[k])))
                    .collect(),
            )
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

fn sha(bytes: &[u8]) -> String {
    format!(
        "sha256:{}",
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

/// Every latest server in the registry, by name.
fn servers(source: &Source, cx: &Context) -> Result<(BTreeMap<String, Value>, Vec<String>), Error> {
    let base = base(source)?;
    let mut out = BTreeMap::new();
    let mut notes = Vec::new();
    let mut cursor: Option<String> = None;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..MAX_PAGES {
        let url = page_url(&base, cursor.as_deref());
        let bytes = cx.http.get(&url).map_err(|e| Error::new(FORMAT, e))?;
        let Page {
            servers: list,
            next,
        } = parse_page(&bytes).map_err(|e| Error::new(FORMAT, format!("{url}: {e}")))?;
        for (record, latest) in list {
            let Some(name) = record
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty() && !n.starts_with(['/', '~']))
                .map(str::to_owned)
            else {
                notes.push("left out: a server with no name".to_owned());
                continue;
            };
            if latest || !out.contains_key(&name) {
                out.insert(name, record);
            }
        }
        match next {
            Some(c) if seen.insert(c.clone()) => cursor = Some(c),
            Some(_) => {
                notes.push("stopped: the registry gave the same page twice".to_owned());
                return Ok((out, notes));
            }
            None => return Ok((out, notes)),
        }
    }
    notes.push(format!("cut short: more than {MAX_PAGES} pages"));
    Ok((out, notes))
}

impl Connector for McpRegistry {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error> {
        let (all, notes) = servers(source, cx)?;
        let items = all
            .into_iter()
            .map(|(name, record)| {
                let text = |k: &str| record.get(k).and_then(Value::as_str).map(str::to_owned);
                let mut item = Item::new(&name, ItemKind::McpServer, &name);
                item.description = text("description");
                item.version = text("version");
                item.hash = Some(sha(&record_bytes(&record)));
                item
            })
            .collect();
        Ok(Listing {
            source: source.id.clone(),
            kind: source.kind,
            format: FORMAT,
            commit: None,
            version: None,
            items,
            notes,
        })
    }

    fn fetch(
        &self,
        source: &Source,
        item: &Item,
        cx: &Context,
        dest: &Path,
    ) -> Result<Fetched, Error> {
        let (all, _) = servers(source, cx)?;
        let record = all.get(&item.path).ok_or_else(|| {
            Error::new(
                FORMAT,
                format!("{} is no longer in the registry", item.path),
            )
        })?;
        let bytes = record_bytes(record);
        let leaf = format!("{}.server.json", crate::slug(&item.path));
        let path =
            crate::tree::write_new(dest, &leaf, &bytes).map_err(|e| Error::new(FORMAT, e))?;
        Ok(Fetched {
            path,
            hash: sha(&bytes),
            commit: None,
            version: record
                .get("version")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
    }
}
