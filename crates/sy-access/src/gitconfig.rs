//! What the doors put in git's config from the rules (Stage 4, item 8): the commit identity for
//! each repo route, and `sy ssh` as the SSH command for the hosts the rules route.
//!
//! Each is a small include file in the access process's folder, named in the global config by
//! `includeIf "hasconfig:remote.*.url:<glob>"` (git 2.36). [`crate::install`] writes them, with
//! backups and records, and takes them out again on uninstall.
//!
//! - **The class decides, as in the engine.** A repo is personal only when nothing else claims
//!   it, so the personal includes come first and every other class's come after: git keeps the
//!   last value it reads, and a repo with any employer remote commits as the employer identity.
//!   Within a class, wider routes come before narrower ones, so the most specific route wins.
//! - **A class this device doesn't hold** gets an include with an empty name, so git refuses to
//!   commit there ("empty ident name not allowed") rather than commit as the wrong person.
//! - **`sy ssh`** is set only for repos with a remote on a host the rules route; SSH to any
//!   other host is left as it was.
//! - **Globs ignore case** in owners and names (`[sS][nN][dD][sS]`), as the engine does, since
//!   GitHub's URLs keep whatever case they were typed in.
//!
//! - **A workspace has a class too** ([`crate::workspaces`]). Its folder is matched with
//!   `gitdir:`, before the remotes of the same class: so a repo with no remote commits as its
//!   workspace's identity, a remote of the workspace's class still picks the exact one, and
//!   between the two classes the stricter holds. The folders live in one file per class that
//!   the global config always includes, so moving a workspace to another class rewrites only the
//!   doors' own files ([`crate::install::refresh_workspaces`]), never the person's `.gitconfig`.
//!
//! Residual: `hasconfig` reads `remote.*.url` only, not `pushurl`, so a repo whose employer
//! remote is a push URL alone keeps the personal commit identity. The credential doors still
//! classify it by every URL and refuse the push.

use crate::policy::{Commit, OPEN_CLASS, Pattern, Policy};
use crate::workspaces::Workspace;
use std::path::{Path, PathBuf};

/// One include file and the conditions that bring it in. The list is in config order; a file
/// can appear more than once (one identity, several routes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Include {
    pub file: PathBuf,
    pub contents: String,
    /// What it's for, in a few words: `gh-personal's commit identity`.
    pub what: String,
    /// `hasconfig:remote.*.url:…` conditions; one `includeIf` each.
    pub conditions: Vec<String>,
}

/// The folder the include files live in.
pub fn dir(access: &Path) -> PathBuf {
    access.join("git")
}

/// A value for a git config file: quoted, with `"` and `\` escaped.
fn quoted(v: &str) -> String {
    format!(
        "\"{}\"",
        v.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
    )
}

/// `snds` → `[sS][nN][dD][sS]`; glob characters are escaped.
fn any_case(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            c if c.is_ascii_alphabetic() => {
                format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase())
            }
            '*' | '?' | '[' | ']' | '\\' => format!("\\{c}"),
            c => c.to_string(),
        })
        .collect()
}

/// The remote URL globs a pattern matches: https and SSH, with or without a user.
pub fn url_globs(p: &Pattern) -> Vec<String> {
    let rests: Vec<String> = match (&p.owner, &p.name) {
        (Some(o), Some(n)) => {
            let base = format!("{}/{}", any_case(o), any_case(n));
            vec![base.clone(), format!("{base}.git")]
        }
        (Some(o), None) => vec![format!("{}/**", any_case(o))],
        _ => vec!["*/**".into()],
    };
    let h = &p.host;
    let prefixes = [
        format!("https://{h}/"),
        format!("https://*@{h}/"),
        format!("ssh://{h}/"),
        format!("ssh://*@{h}/"),
        format!("*@{h}:"),
        format!("{h}:"),
    ];
    let mut out = vec![];
    for pre in &prefixes {
        for r in &rests {
            out.push(format!("hasconfig:remote.*.url:{pre}{r}"));
        }
    }
    out
}

/// The SSH-only globs for a host: `sy ssh` is git's SSH command there.
fn ssh_globs(host: &str) -> Vec<String> {
    [
        format!("ssh://{host}/**"),
        format!("ssh://*@{host}/**"),
        format!("*@{host}:*/**"),
        format!("{host}:*/**"),
    ]
    .into_iter()
    .map(|g| format!("hasconfig:remote.*.url:{g}"))
    .collect()
}

/// The classes the policy names, the open one first.
fn classes(policy: &Policy) -> Vec<&str> {
    let mut c: Vec<&str> = policy.identities.iter().map(|i| i.class.as_str()).collect();
    c.sort_unstable_by_key(|c| (*c != OPEN_CLASS, *c));
    c.dedup();
    c
}

/// The file every repo reads: it names each workspace of one class.
fn workspaces_file(access: &Path, class: &str) -> PathBuf {
    dir(access).join(format!("workspaces-{class}.gitconfig"))
}

/// What a workspace of one class sets.
fn folder_file(access: &Path, class: &str) -> PathBuf {
    dir(access).join(format!("folder-{class}.gitconfig"))
}

/// A folder as a `gitdir:` condition that matches every repo inside it.
fn gitdir(folder: &Path) -> String {
    let p = folder.display().to_string();
    let p = p.strip_prefix(r"\\?\").unwrap_or(&p);
    let p = if cfg!(windows) {
        p.replace('\\', "/")
    } else {
        p.to_owned()
    };
    let glob: String = p
        .trim_end_matches('/')
        .chars()
        .map(|c| match c {
            '*' | '?' | '[' | ']' | '\\' => format!("\\{c}"),
            c => c.to_string(),
        })
        .collect();
    let how = if cfg!(any(windows, target_os = "macos")) {
        "gitdir/i"
    } else {
        "gitdir"
    };
    format!("{how}:{glob}/")
}

/// The commit identity a class's workspaces use: `Some(None)` when git must refuse to commit
/// there, `None` when the class names nobody and the person's own config stands.
fn folder_commit<'p>(policy: &'p Policy, class: &str, held: bool) -> Option<Option<&'p Commit>> {
    if !held {
        return Some(None);
    }
    let mut all: Vec<&Commit> = policy
        .identities
        .iter()
        .filter(|i| i.class == class)
        .filter_map(|i| i.commit.as_ref())
        .collect();
    all.dedup_by(|a, b| a.name == b.name && a.email == b.email);
    match all.as_slice() {
        [] => None,
        [one] => Some(Some(one)),
        // Several: a remote says which. Without one, a walled class refuses rather than guess.
        _ => (class != OPEN_CLASS).then_some(None),
    }
}

/// The files that give each workspace's repos their class's commit identity: (file, contents).
pub fn workspace_files(
    policy: &Policy,
    device: &str,
    access: &Path,
    workspaces: &[Workspace],
) -> Vec<(PathBuf, String)> {
    let held: &[String] = policy.device(device).map_or(&[], |d| &d.classes);
    let commit = |c: &str| folder_commit(policy, c, held.iter().any(|h| h == c));
    let mut out = vec![];
    for class in classes(policy) {
        if let Some(c) = commit(class) {
            let (name, email) = c.map_or(("", ""), |c| (c.name.as_str(), c.email.as_str()));
            out.push((
                folder_file(access, class),
                format!(
                    "# sy-doors: the commit identity in {class} workspaces.\n[user]\n\tname = {}\n\temail = {}\n",
                    quoted(name),
                    quoted(email)
                ),
            ));
        }
        // This class's workspaces, and any inside them, outermost first: the nearest one wins.
        let mut mine: Vec<&Workspace> = workspaces
            .iter()
            .filter(|w| {
                workspaces
                    .iter()
                    .any(|o| o.class == class && w.path.starts_with(&o.path))
            })
            .collect();
        mine.sort_by_key(|w| (w.path.components().count(), &w.path));
        let mut text =
            format!("# sy-doors: this device's {class} workspaces, set in the app's settings.\n");
        for w in mine.iter().filter(|w| commit(&w.class).is_some()) {
            text += &format!(
                "[includeIf {}]\n\tpath = {}\n",
                quoted(&gitdir(&w.path)),
                quoted(&folder_file(access, &w.class).display().to_string())
            );
        }
        out.push((workspaces_file(access, class), text));
    }
    out
}

/// Every include for this device, in the order they must go in the config. `sy` is the program
/// git runs as its SSH command.
pub fn includes(
    policy: &Policy,
    device: &str,
    access: &Path,
    sy: &Path,
    workspaces: &[Workspace],
) -> Vec<Include> {
    let held: Vec<String> = policy
        .device(device)
        .map(|d| d.classes.clone())
        .unwrap_or_default();
    let mut routes: Vec<(Pattern, &crate::policy::Identity)> = policy
        .routes
        .iter()
        .filter_map(|r| {
            let p = Pattern::parse(r.repos.as_deref()?).ok()?;
            Some((p, policy.identity(&r.identity)?))
        })
        .collect();
    // The open class first, then the others by name; wider routes before narrower ones.
    routes.sort_by(|(pa, ia), (pb, ib)| {
        (ia.class != OPEN_CLASS, &ia.class, pa.specificity(), pa).cmp(&(
            ib.class != OPEN_CLASS,
            &ib.class,
            pb.specificity(),
            pb,
        ))
    });
    let mut out = vec![];
    // `sy ssh` for each host the rules route.
    let mut hosts: Vec<&str> = routes.iter().map(|(p, _)| p.host.as_str()).collect();
    hosts.sort_unstable();
    hosts.dedup();
    if !hosts.is_empty() {
        out.push(Include {
            file: dir(access).join("ssh.gitconfig"),
            contents: format!(
                "# sy-doors: git over SSH asks the access process which key to use (sy ssh).\n[core]\n\tsshCommand = {}\n",
                quoted(&format!("'{}' ssh", sy.display()))
            ),
            what: format!("`sy ssh` as git's SSH command for {}", hosts.join(", ")),
            conditions: hosts.iter().flat_map(|h| ssh_globs(h)).collect(),
        });
    }
    let files = workspace_files(policy, device, access, workspaces);
    // Every repo, spelled once per class: git keeps equal conditions together in one section, and
    // the order of the classes is what decides.
    let all = classes(policy);
    let every_repo = |class: &str| {
        let n = all.iter().position(|c| *c == class).unwrap_or_default();
        format!("gitdir:{}**", "**/".repeat(n))
    };
    // A class's workspaces, just before its first remote. Each file it names comes along with
    // no condition of its own.
    let push_workspaces = |out: &mut Vec<Include>, class: &str| {
        for (file, contents) in &files {
            let (what, conditions) = if *file == folder_file(access, class) {
                (format!("the commit identity in {class} workspaces"), vec![])
            } else if *file == workspaces_file(access, class) {
                (
                    format!("this device's {class} workspaces"),
                    vec![every_repo(class)],
                )
            } else {
                continue;
            };
            out.push(Include {
                file: file.clone(),
                contents: contents.clone(),
                what,
                conditions,
            });
        }
    };
    let mut waiting = classes(policy).into_iter().peekable();
    let blocked_file = |class: &str| dir(access).join(format!("blocked-{class}.gitconfig"));
    for (p, identity) in &routes {
        // Both lists run open class first, then by name.
        while let Some(c) = waiting.next_if(|c| {
            (*c != OPEN_CLASS, *c) <= (identity.class != OPEN_CLASS, identity.class.as_str())
        }) {
            push_workspaces(&mut out, c);
        }
        let inc = if held.contains(&identity.class) {
            let Some(c) = &identity.commit else { continue };
            Include {
                file: dir(access).join(format!("{}.gitconfig", identity.id)),
                contents: format!(
                    "# sy-doors: {}'s commit identity, from the access policy's routes.\n[user]\n\tname = {}\n\temail = {}\n",
                    identity.id,
                    quoted(&c.name),
                    quoted(&c.email)
                ),
                what: format!("{}'s commit identity", identity.id),
                conditions: url_globs(p),
            }
        } else {
            Include {
                file: blocked_file(&identity.class),
                contents: format!(
                    "# sy-doors: this device doesn't hold the {} class, so git refuses to commit in its repos.\n[user]\n\tname = \"\"\n\temail = \"\"\n",
                    identity.class
                ),
                what: format!("no commits in {} repos on this device", identity.class),
                conditions: url_globs(p),
            }
        };
        // One include per route, in route order; an identity with several routes names its
        // file several times, each at its own place.
        out.push(inc);
    }
    for c in waiting {
        push_workspaces(&mut out, c);
    }
    out
}

/// The (`includeIf.<condition>.path`, file) pairs, in config order.
pub fn entries(includes: &[Include]) -> Vec<(String, String)> {
    includes
        .iter()
        .flat_map(|i| {
            i.conditions
                .iter()
                .map(|c| (format!("includeif.{c}.path"), i.file.display().to_string()))
        })
        .collect()
}
