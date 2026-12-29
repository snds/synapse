//! The checks a repository's files can't answer: what the registries, OSV and GitHub say.
//!
//! Nothing is sent but public names and versions, and no credentials. A service that doesn't answer
//! leaves its check [`State::Unknown`] with the reason; it never fails the look.

use serde_json::{Value, json};

use super::{Check, CheckId, Part, State};
use crate::Http;

/// The most published packages one look asks about.
const MAX_PACKAGES: usize = 40;

/// How long without a push reads as left alone.
const QUIET_DAYS: i64 = 730;

/// One package as its registry has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Published {
    /// `npm:<name>` or `pypi:<name>`.
    pub id: String,
    /// The newest version, which is the one people would get.
    pub version: String,
    /// The repository its publisher named.
    pub home: Option<String>,
    /// Why its maker retired it, when they did.
    pub retired: Option<String>,
}

pub(super) struct Asked {
    pub published: Vec<Published>,
    pub alive: Check,
    pub security: Check,
}

impl Asked {
    /// The known problems of one published package, as the security check words them.
    pub fn problems_of(&self, id: Option<&str>) -> Vec<String> {
        let (Some(id), State::Warn) = (id, self.security.state) else {
            return Vec::new();
        };
        let its = format!("{id} ");
        let seen = self.security.seen.iter();
        seen.filter(|s| s.starts_with(&its)).cloned().collect()
    }
}

pub(super) fn ask(parts: &[Part], home: Option<&str>, http: &dyn Http) -> Asked {
    let mut published = Vec::new();
    let mut missed = Vec::new();
    let ids: Vec<&String> = parts.iter().filter_map(|p| p.published.as_ref()).collect();
    // A registry that can't be reached is asked once, not once a package: each try can take 30 s.
    let mut down: Vec<&str> = Vec::new();
    for id in ids.iter().take(MAX_PACKAGES) {
        let registry = id.split(':').next().unwrap_or_default();
        if down.contains(&registry) {
            continue;
        }
        match package(id, http) {
            Ok(p) => published.push(p),
            Err(e) => {
                if e.starts_with(crate::http::UNREACHED) {
                    down.push(registry);
                }
                missed.push(e);
            }
        }
    }
    if ids.len() > MAX_PACKAGES {
        missed.push(format!(
            "only the first {MAX_PACKAGES} packages were asked about"
        ));
    }
    let security = security(&published, missed, http);
    let alive = alive(&published, home, http);
    Asked {
        published,
        alive,
        security,
    }
}

fn get(url: &str, http: &dyn Http) -> Result<Value, String> {
    serde_json::from_slice(&http.get(url)?).map_err(|e| format!("{url}: {e}"))
}

fn package(id: &str, http: &dyn Http) -> Result<Published, String> {
    let text = |v: &Value, at: &str| v.pointer(at).and_then(Value::as_str).map(str::to_owned);
    let (registry, name) = id
        .split_once(':')
        .ok_or_else(|| format!("{id}: no registry"))?;
    // The name goes into an address, so only a registry's own characters are let through.
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@' | '/'))
        || name.contains("..")
    {
        return Err(format!("{id}: not a package name"));
    }
    if registry == "npm" {
        let v = get(
            &format!(
                "https://registry.npmjs.org/{}/latest",
                name.replace('/', "%2f")
            ),
            http,
        )?;
        return Ok(Published {
            id: id.to_owned(),
            version: text(&v, "/version").ok_or_else(|| format!("{id}: no version"))?,
            home: text(&v, "/repository/url").or_else(|| text(&v, "/repository")),
            retired: text(&v, "/deprecated"),
        });
    }
    let v = get(&format!("https://pypi.org/pypi/{name}/json"), http)?;
    let urls = v.pointer("/info/project_urls").and_then(Value::as_object);
    let home = urls.and_then(|m| {
        m.iter()
            .find(|(k, _)| {
                ["repository", "source", "source code", "github"]
                    .contains(&k.to_ascii_lowercase().as_str())
            })
            .and_then(|(_, u)| u.as_str())
            .map(str::to_owned)
    });
    Ok(Published {
        id: id.to_owned(),
        version: text(&v, "/info/version").ok_or_else(|| format!("{id}: no version"))?,
        home,
        retired: (v.pointer("/info/yanked").and_then(Value::as_bool) == Some(true)).then(|| {
            text(&v, "/info/yanked_reason").unwrap_or_else(|| "withdrawn by its maker".to_owned())
        }),
    })
}

/// OSV's known problems in the newest version of each package.
fn security(published: &[Published], missed: Vec<String>, http: &dyn Http) -> Check {
    let check = |state, seen| Check {
        id: CheckId::Security,
        state,
        seen,
    };
    if published.is_empty() {
        // Nothing published was found to ask about, which isn't the same as safe.
        return check(State::Unknown, missed);
    }
    let queries: Vec<Value> = published
        .iter()
        .map(|p| {
            let (r, name) = p.id.split_once(':').unwrap_or(("", &p.id));
            let ecosystem = if r == "npm" { "npm" } else { "PyPI" };
            json!({ "package": { "name": name, "ecosystem": ecosystem }, "version": p.version })
        })
        .collect();
    let url = "https://api.osv.dev/v1/querybatch";
    let answer = http
        .post_json(url, &json!({ "queries": queries }))
        .and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| format!("{url}: {e}")));
    let results = match answer
        .as_ref()
        .map(|v| v.get("results").and_then(Value::as_array))
    {
        Ok(Some(r)) if r.len() == published.len() => r,
        Ok(_) => {
            return check(
                State::Unknown,
                vec![format!("{url}: an answer that doesn't fit")],
            );
        }
        Err(e) => return check(State::Unknown, vec![e.clone()]),
    };
    let mut seen = Vec::new();
    for (p, r) in published.iter().zip(results) {
        for v in r
            .get("vulns")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let id = v.get("id").and_then(Value::as_str).unwrap_or("a problem");
            seen.push(format!("{} {}: {id}", p.id, p.version));
        }
    }
    if !seen.is_empty() {
        // Only the packages it names are left out ([`super::Flag`]).
        check(State::Warn, seen)
    } else if missed.is_empty() {
        check(State::Ok, seen)
    } else {
        check(State::Unknown, missed)
    }
}

/// Whether the repository is still looked after, as GitHub and the registries have it.
fn alive(published: &[Published], home: Option<&str>, http: &dyn Http) -> Check {
    let mut seen: Vec<String> = published
        .iter()
        .filter_map(|p| p.retired.as_ref().map(|why| format!("{}: {why}", p.id)))
        .collect();
    let mut state = if seen.is_empty() {
        State::Unknown
    } else {
        State::Warn
    };
    let Some(home) = home else {
        return Check {
            id: CheckId::Alive,
            state,
            seen,
        };
    };
    match get(&format!("https://api.github.com/repos/{home}"), http) {
        Ok(v) => {
            if v.get("archived").and_then(Value::as_bool) == Some(true) {
                seen.push(format!("{home} is archived"));
            }
            let pushed = v
                .get("pushed_at")
                .and_then(Value::as_str)
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok());
            if let Some(t) = pushed
                && (chrono::Utc::now() - t.to_utc()).num_days() > QUIET_DAYS
            {
                seen.push(format!("{home} last changed {}", t.format("%Y-%m-%d")));
            }
            if !seen.is_empty() {
                state = State::Warn;
            } else if pushed.is_some() {
                state = State::Ok;
            }
        }
        Err(e) => seen.push(e),
    }
    Check {
        id: CheckId::Alive,
        state,
        seen,
    }
}
