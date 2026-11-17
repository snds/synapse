//! The hub's transport in the service (Stage L item L5.9; plan 18 §6.5): the persona walls (D15)
//! over the access policy, so nothing from an employer repository ever leaves this machine.
//!
//! - **One rule.** A repository is classed by its remotes exactly as the access gateway classes it
//!   (`sy_access::engine::classify` over the policy, D145). Only the open class, `personal`, leaves.
//! - **Fails closed.** No policy, a remote that doesn't read, a repository with only local remotes,
//!   or one that matches no route: its state stays here.
//! - **No secret here.** The hub gets a classing function, never the policy file or a credential.
//!
//! The links (the network, the relay, git) are added by the caller. Pairing (L5.13) fills the
//! roster of devices it talks to; until a device is paired, a transport here has no one to talk to.

use std::path::Path;

use sy_access::policy::{Policy, Remote, parse_remote};
use sy_session::device_key::DeviceKey;
use sy_session::registry::Store;
use sy_session::stream::{ByRemotes, Walls};
use sy_session::transport::Transport;

/// The class of a repository with these remote URLs under `policy`. `None` keeps it here.
pub fn class_of(policy: Option<&Policy>, urls: &[String]) -> Option<String> {
    let policy = policy?;
    let mut repos = Vec::new();
    for u in urls {
        match parse_remote(u) {
            Ok(Remote::Repo(r)) => repos.push(r),
            Ok(Remote::Local) => {}
            Err(_) => return None,
        }
    }
    if repos.is_empty() {
        return None;
    }
    sy_access::engine::classify(policy, &repos).ok().flatten()
}

/// The persona walls over the access policy in the access process's data folder, read once.
pub fn walls(access: &Path) -> impl Walls + 'static {
    walls_for(sy_access::daemon::load_policy(access).ok())
}

/// The persona walls over a policy already read.
pub fn walls_for(policy: Option<Policy>) -> impl Walls + 'static {
    ByRemotes::new(move |urls: &[String]| class_of(policy.as_ref(), urls))
}

/// This hub's transport, walled by the access policy and signed with the hub's device key. It has no
/// links yet; the caller adds them in order.
pub fn transport(store: &Store, access: &Path) -> Result<Transport, String> {
    Transport::new(
        store,
        Box::new(walls(access)),
        Box::new(DeviceKey::load(store)?),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../docs/stage-4/policy.example.toml");

    fn urls(u: &[&str]) -> Vec<String> {
        u.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_personal_repositories_may_leave_and_everything_unclear_stays() {
        let p = Policy::parse(EXAMPLE).unwrap();
        let p = Some(&p);
        assert_eq!(
            class_of(p, &urls(&["https://github.com/snds/workspace.git"])).as_deref(),
            Some("personal")
        );
        assert_eq!(
            class_of(p, &urls(&["git@github.com:acme-employer/app.git"])).as_deref(),
            Some("employer")
        );
        // A personal clone with an employer remote added is the employer's (D15).
        assert_eq!(
            class_of(
                p,
                &urls(&[
                    "https://github.com/snds/fork.git",
                    "https://github.com/acme-employer/app.git"
                ])
            )
            .as_deref(),
            Some("employer")
        );
        for unclear in [
            urls(&[]),
            urls(&["/srv/git/local.git"]),
            urls(&["https://gitlab.com/someone/else.git"]),
            urls(&["not a url at all"]),
        ] {
            assert_eq!(class_of(p, &unclear), None, "{unclear:?}");
        }
        // No policy: nothing leaves.
        assert_eq!(
            class_of(None, &urls(&["https://github.com/snds/workspace.git"])),
            None
        );
    }

    #[test]
    fn the_walls_read_a_repositorys_remotes() {
        let d = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(d.path())
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}");
        };
        git(&["init", "-q", "--bare", "work.git"]);
        git(&[
            "--git-dir=work.git",
            "remote",
            "add",
            "origin",
            "https://github.com/acme-employer/app.git",
        ]);
        git(&["init", "-q", "--bare", "mine.git"]);
        git(&[
            "--git-dir=mine.git",
            "remote",
            "add",
            "origin",
            "https://github.com/snds/workspace.git",
        ]);
        let w = walls_for(Some(Policy::parse(EXAMPLE).unwrap()));
        let at = |n: &str| d.path().join(n).display().to_string();
        assert_eq!(w.class_of(&at("mine.git")).as_deref(), Some("personal"));
        assert_eq!(w.class_of(&at("work.git")).as_deref(), Some("employer"));
        assert_eq!(w.class_of(&at("missing.git")), None);
    }
}
