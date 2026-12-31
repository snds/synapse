//! Whether a chat starts with one of the servers Synapse places in agent apps (D295).
//!
//! The entries are in each app's own settings, so every chat starts every one of them. A workspace
//! can say which tool servers each project starts with: `mcp_projects`, in the JSON block of its
//! `02-shared-references/capability-registry.md`. Here `sy mcp <service>` and `sy health mcp` read
//! it, for the folder the chat is in, and a server the project doesn't list waits
//! ([`crate::standby`]) in place of starting.
//!
//! - **Read as data, never run.** The workspace has a program that answers the same question. An
//!   entry starts on its own in every chat, so it reads the list and runs nothing from the folder.
//! - **No lists, nothing changes.** With no workspace, or none with lists, the server starts.
//! - **Lists that don't read** make the server wait. One call still opens it, so nothing is lost.
//! - **Any agent app.** Cursor names its open folders in `WORKSPACE_FOLDER_PATHS`; the others start
//!   servers in the chat's own folder. The project is the folder's git remote, so clones and
//!   worktrees match.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The file that holds the lists, in a workspace.
const FILE: &str = "02-shared-references/capability-registry.md";
/// The lists' member in its JSON block.
const KEY: &str = "mcp_projects";

/// What a chat gets of one server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Start {
    /// The server itself.
    Now,
    /// Two small tools that open it, with what the lists say it's for.
    Wait(Option<String>),
}

/// The lists in one workspace.
enum Lists {
    None,
    Unreadable,
    Read(Value),
}

fn lists_in(workspace: &Path) -> Lists {
    let text = match std::fs::read_to_string(workspace.join(FILE)) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Lists::None,
        Err(_) => return Lists::Unreadable,
    };
    // Prose can name the member; only a JSON block that holds it is a set of lists.
    let mut broken = false;
    for part in text.split("```json").skip(1) {
        let block = part.split("\n```").next().unwrap_or_default();
        match serde_json::from_str::<Value>(block) {
            Ok(mut v) => {
                let lists = v[KEY].take();
                if lists["every"].is_array() && lists["repos"].is_object() {
                    return Lists::Read(lists);
                }
                broken |= !lists.is_null();
            }
            Err(_) => broken |= block.contains(&format!("\"{KEY}\"")),
        }
    }
    if broken {
        Lists::Unreadable
    } else {
        Lists::None
    }
}

/// `owner/name`, in lower case, from a remote's address.
fn repo_of(remote: &str) -> Option<String> {
    let r = remote.trim().trim_end_matches('/');
    let r = r.strip_suffix(".git").unwrap_or(r);
    let mut parts = r.rsplit(['/', ':']);
    let (name, owner) = (parts.next()?, parts.next()?);
    (!name.is_empty() && !owner.is_empty()).then(|| format!("{owner}/{name}").to_lowercase())
}

/// The folders the chat has open: the app's own word for it, or the one it started us in.
pub(crate) fn chat_folders() -> Vec<PathBuf> {
    let named: Vec<PathBuf> = std::env::var("WORKSPACE_FOLDER_PATHS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .collect();
    if named.is_empty() {
        std::env::current_dir().into_iter().collect()
    } else {
        named
    }
}

/// Whether a chat in `folders` starts with `server`, by the lists in `workspaces`.
pub(crate) fn decide(server: &str, workspaces: &[PathBuf], folders: &[PathBuf]) -> Start {
    let repos: Vec<String> = folders
        .iter()
        .flat_map(|f| sy_access::policy::remotes_in(f).unwrap_or_default())
        .filter_map(|r| repo_of(&r))
        .collect();
    let names = |list: &Value| {
        list.as_array()
            .is_some_and(|a| a.iter().any(|s| s == server))
    };
    let mut any = false;
    let mut about = None;
    for w in workspaces {
        let lists = match lists_in(w) {
            Lists::None => continue,
            Lists::Unreadable => {
                any = true;
                continue;
            }
            Lists::Read(v) => v,
        };
        any = true;
        let listed = lists["repos"].as_object().is_some_and(|all| {
            all.iter()
                .any(|(repo, list)| repos.contains(&repo.to_lowercase()) && names(list))
        });
        if listed || names(&lists["every"]) {
            return Start::Now;
        }
        about = about.or_else(|| {
            lists["servers"][server]["about"]
                .as_str()
                .map(str::to_owned)
        });
    }
    if any { Start::Wait(about) } else { Start::Now }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTS: &str = r#"{"mcp_projects": {"every": ["always"],
        "servers": {"linear-sy": {"about": "Tickets."}},
        "repos": {"Me/App": ["linear-sy"]}}}"#;

    fn workspace(text: Option<&str>) -> (tempfile::TempDir, Vec<PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        if let Some(t) = text {
            std::fs::create_dir_all(d.path().join("02-shared-references")).unwrap();
            std::fs::write(d.path().join(FILE), t).unwrap();
        }
        let p = vec![d.path().to_path_buf()];
        (d, p)
    }

    fn block(json: &str) -> String {
        format!("# Registry\n\nThe lists are `mcp_projects`.\n\n```json\n{json}\n```\n")
    }

    fn repo(remote: &str) -> (tempfile::TempDir, Vec<PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".git")).unwrap();
        std::fs::write(
            d.path().join(".git/config"),
            format!("[remote \"origin\"]\n\turl = {remote}\n"),
        )
        .unwrap();
        let p = vec![d.path().to_path_buf()];
        (d, p)
    }

    #[test]
    fn a_listed_project_starts_with_the_server_and_another_waits() {
        let (_w, ws) = workspace(Some(&block(LISTS)));
        for r in [
            "git@github.com:me/app.git",
            "https://github.com/Me/App",
            "ssh://git@github.com/me/app.git/",
        ] {
            let (_r, f) = repo(r);
            assert_eq!(decide("linear-sy", &ws, &f), Start::Now, "{r}");
        }
        let (_r, other) = repo("https://github.com/me/other.git");
        assert_eq!(
            decide("linear-sy", &ws, &other),
            Start::Wait(Some("Tickets.".into()))
        );
        assert_eq!(decide("always", &ws, &other), Start::Now);
        // One the lists don't describe waits too, and so does a chat in no project.
        assert_eq!(decide("jira-sy", &ws, &other), Start::Wait(None));
        let plain = tempfile::tempdir().unwrap();
        let plain = [plain.path().to_path_buf()];
        assert!(matches!(decide("linear-sy", &ws, &plain), Start::Wait(_)));
        // Any open folder counts.
        let (_a, app) = repo("https://github.com/me/app");
        let both = [other[0].clone(), app[0].clone()];
        assert_eq!(decide("linear-sy", &ws, &both), Start::Now);
    }

    #[test]
    fn without_lists_every_chat_starts_with_the_server() {
        let (_r, f) = repo("https://github.com/me/other.git");
        assert_eq!(decide("linear-sy", &[], &f), Start::Now);
        for text in [
            None,
            Some("No block, only the word mcp_projects."),
            Some(&*block(r#"{"capabilities": {}}"#)),
        ] {
            let (_w, ws) = workspace(text);
            assert_eq!(decide("linear-sy", &ws, &f), Start::Now, "{text:?}");
        }
    }

    #[test]
    fn lists_that_dont_read_make_it_wait_and_another_workspaces_can_still_name_it() {
        let (_r, app) = repo("https://github.com/me/app");
        for bad in [r#"{"mcp_projects": {"every": "#, r#"{"mcp_projects": []}"#] {
            let (_w, ws) = workspace(Some(&block(bad)));
            assert_eq!(decide("linear-sy", &ws, &app), Start::Wait(None), "{bad}");
            let (_g, good) = workspace(Some(&block(LISTS)));
            let two = [ws[0].clone(), good[0].clone()];
            assert_eq!(decide("linear-sy", &two, &app), Start::Now);
        }
    }
}
