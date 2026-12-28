//! Workspaces: the class of a folder, and what it changes in a decision (D278, D282).

use crate::engine::{Decision, Outcome, Request, Target, decide, decide_in};
use crate::policy::{Policy, WallKind};
use crate::workspaces::{DIRECT, REVIEW, class_of, file, load, remove, set, with_folder};

const POLICY: &str = include_str!("../../../docs/stage-4/policy.example.toml");
const MINE: &str = "https://github.com/snds/app.git";
const WORK: &str = "https://github.com/acme-employer/app.git";
const OTHER: &str = "https://gitlab.com/someone/app.git";

fn request(target: Target, remotes: &[&str]) -> Request {
    Request {
        target,
        remotes: remotes.iter().map(|s| (*s).to_owned()).collect(),
        device: "work-mbp".into(),
        surface: Some("terminal".into()),
        as_identity: None,
    }
}

fn service(name: &str, remotes: &[&str], workspace: Option<&str>) -> Decision {
    let p = Policy::parse(POLICY).unwrap();
    decide_in(
        &p,
        &request(Target::Service(name.into()), remotes),
        workspace,
    )
}

fn repo(url: &str, workspace: Option<&str>) -> Decision {
    let p = Policy::parse(POLICY).unwrap();
    decide_in(&p, &request(Target::Repo(url.into()), &[url]), workspace)
}

fn wall(d: &Decision) -> Option<WallKind> {
    match &d.outcome {
        Outcome::Refuse { wall, .. } => *wall,
        Outcome::Release { .. } => None,
    }
}

#[test]
fn a_folder_with_no_remote_uses_its_workspaces_account() {
    // Outside a workspace nothing says which Linear, as before.
    assert_eq!(service("linear", &[], None).released(), None);
    assert_eq!(
        service("linear", &[], Some("personal")).released(),
        Some("linear-personal")
    );
    assert_eq!(
        service("jira", &[], Some("employer")).released(),
        Some("jira-employer")
    );
    // The other class's service has no account here, and never gets one.
    let d = service("linear", &[], Some("employer"));
    assert_eq!(d.released(), None);
    assert_eq!(service("jira", &[], Some("personal")).released(), None);
    // `gh` with no repo.
    let p = Policy::parse(POLICY).unwrap();
    let gh = |w| {
        decide_in(&p, &request(Target::Default, &[]), w)
            .released()
            .map(str::to_owned)
    };
    assert_eq!(gh(Some("employer")).as_deref(), Some("gh-employer"));
    assert_eq!(gh(Some("personal")).as_deref(), Some("gh-personal"));
    assert_eq!(gh(None).as_deref(), Some("gh-personal"));
}

#[test]
fn a_remote_still_wins_over_a_personal_workspace() {
    let d = repo(WORK, Some("personal"));
    assert_eq!(d.released(), Some("gh-employer"));
    assert!(
        d.steps
            .iter()
            .any(|s| s.step == "workspace" && s.detail.contains("employer holds")),
        "{:?}",
        d.steps
    );
    // Personal Linear stays out of an employer repo, wherever it sits.
    assert_eq!(
        service("linear", &[WORK], Some("personal")).released(),
        None
    );
}

#[test]
fn an_employer_workspace_never_uses_a_personal_account() {
    let d = repo(MINE, Some("employer"));
    assert_eq!(wall(&d), Some(WallKind::CrossClass));
    assert_eq!(
        service("linear", &[MINE], Some("employer")).released(),
        None
    );
    // A repo no rule names is the workspace's class.
    assert_eq!(
        service("jira", &[OTHER], Some("employer")).released(),
        Some("jira-employer")
    );
}

#[test]
fn two_walled_classes_refuse_both() {
    let d = repo(WORK, Some("client"));
    assert_eq!(wall(&d), Some(WallKind::CrossClass));
}

#[test]
fn a_device_without_the_class_still_refuses() {
    let p = Policy::parse(POLICY).unwrap();
    let mut r = request(Target::Service("jira".into()), &[]);
    r.device = "personal-mbp".into();
    assert_eq!(
        wall(&decide_in(&p, &r, Some("employer"))),
        Some(WallKind::OffDevice)
    );
}

#[test]
fn a_workspace_never_releases_across_a_wall_and_personal_never_widens_a_repo() {
    let p = Policy::parse(POLICY).unwrap();
    for target in [
        Target::Default,
        Target::Service("linear".into()),
        Target::Service("jira".into()),
        Target::Repo(MINE.into()),
        Target::Repo(WORK.into()),
        Target::Repo(OTHER.into()),
    ] {
        for remotes in [
            &[][..],
            &[MINE],
            &[WORK],
            &[OTHER],
            &[MINE, WORK],
            &[OTHER, WORK],
        ] {
            let r = request(target.clone(), remotes);
            for w in ["personal", "employer", "client"] {
                let d = decide_in(&p, &r, Some(w));
                let Some(id) = d.released() else { continue };
                let class = &p.identity(id).unwrap().class;
                if w != "personal" {
                    assert_eq!(class, w, "{r:?}");
                }
                if remotes.contains(&WORK) {
                    assert_eq!(class, "employer", "{r:?}");
                }
            }
            assert_eq!(decide_in(&p, &r, None), decide(&p, &r));
        }
    }
}

#[test]
fn the_nearest_workspace_gives_a_folder_its_class() {
    let d = tempfile::tempdir().unwrap();
    let access = d.path().join("access");
    let at = |n: &str| {
        let f = d.path().join(n);
        std::fs::create_dir_all(&f).unwrap();
        f
    };
    let (work, inner, beside) = (at("work"), at("work/hobby/deep"), at("work-notes"));
    assert_eq!(class_of(&access, &work).unwrap(), None);
    set(&access, &work, "employer", REVIEW).unwrap();
    set(&access, &d.path().join("work/hobby"), "personal", DIRECT).unwrap();
    let class = |f: &std::path::Path| class_of(&access, f).unwrap();
    assert_eq!(class(&work).as_deref(), Some("employer"));
    assert_eq!(class(&inner).as_deref(), Some("personal"));
    assert_eq!(
        class(&beside),
        None,
        "a name that starts the same isn't inside"
    );
    // Setting it again replaces the record.
    set(&access, &work, "personal", DIRECT).unwrap();
    assert_eq!(load(&access).unwrap().len(), 2);
    assert_eq!(class(&work).as_deref(), Some("personal"));
    remove(&access, &work).unwrap();
    assert_eq!(class(&work), None);
    assert!(work.is_dir());
    assert!(set(&access, &work, "Not A Class", DIRECT).is_err());
    assert!(set(&access, &work, "personal", "whatever").is_err());
    #[cfg(unix)]
    {
        // Through a link, it's the same workspace.
        set(&access, &work, "employer", REVIEW).unwrap();
        std::os::unix::fs::symlink(&work, d.path().join("link")).unwrap();
        assert_eq!(class(&d.path().join("link")).as_deref(), Some("employer"));
    }
}

#[test]
fn a_folder_is_named_only_in_a_workspace_and_a_broken_record_is_never_no_workspace() {
    let d = tempfile::tempdir().unwrap();
    let access = d.path().join("access");
    let work = d.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let ask = || with_folder(serde_json::json!({}), &access, &work);
    assert_eq!(ask(), serde_json::json!({}));
    set(&access, &work, "employer", REVIEW).unwrap();
    assert_eq!(ask()["folder"], work.display().to_string());
    std::fs::write(file(&access), "{").unwrap();
    assert!(class_of(&access, &work).is_err());
    assert_eq!(ask()["folder"], work.display().to_string());
}
