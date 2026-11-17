//! What every connector shares: new sources start muted (security review LS3), fetches never
//! write the workspace, and one broken source never stops the others (plan 18 T8).

mod common;

use common::*;
use sy_model::sources::{SourceKind, SourcesLock, migrate::from_claude_plugins};

fn lock_with_workspace() -> SourcesLock {
    let (lock, _) = from_claude_plugins(None, &Default::default(), "2026-11-16");
    lock
}

#[test]
fn a_new_source_starts_muted_and_ranks_last() {
    let lock = lock_with_workspace();
    let (lock, s) = sy_source::connect(
        &lock,
        SourceKind::GitRepo,
        "obra/superpowers",
        None,
        "2026-11-16",
    )
    .unwrap();
    assert!(s.muted, "LS3: nothing from a new source reaches an agent");
    assert!(s.enabled);
    assert_eq!(s.id, "obra-superpowers");
    assert_eq!(s.rank, 2);
    assert_eq!(s.connected.as_deref(), Some("2026-11-16"));
    let (lock, s2) = sy_source::connect(
        &lock,
        SourceKind::PluginMarketplace,
        "https://github.com/obra/superpowers.git",
        None,
        "2026-11-16",
    )
    .unwrap();
    assert!(s2.muted);
    assert_eq!(s2.id, "obra-superpowers-2", "ids stay unique");
    assert_eq!(s2.rank, 3);
    // The lock still reads, so writing it is an ordinary proposal.
    sy_model::sources::parse(&lock.to_text()).unwrap();
    // Connecting the same place twice is refused.
    let err = sy_source::connect(
        &lock,
        SourceKind::GitRepo,
        "obra/superpowers",
        None,
        "2026-11-16",
    )
    .unwrap_err();
    assert!(err.contains("already connected"), "{err}");
    // Ids come from the folder's name or the address's owner and repo.
    let (_, s3) = sy_source::connect(
        &lock,
        SourceKind::PluginMarketplace,
        "/Users/someone/code/team-plugins/",
        None,
        "2026-11-16",
    )
    .unwrap();
    assert_eq!(s3.id, "team-plugins");
    let (_, s4) = sy_source::connect(
        &lock,
        SourceKind::McpRegistry,
        "https://registry.modelcontextprotocol.io",
        None,
        "2026-11-16",
    )
    .unwrap();
    assert_eq!(s4.id, "registry-modelcontextprotocol-io");
}

#[test]
fn connecting_is_a_proposal_like_any_other_write() {
    let t = tempfile::tempdir().unwrap();
    let lock = lock_with_workspace();
    let (lock, _) = sy_source::connect(
        &lock,
        SourceKind::SkillIndex,
        "~/.agents",
        None,
        "2026-11-16",
    )
    .unwrap();
    let p = sy_write::sources::propose(t.path(), &lock, "Connect skills.sh", "test")
        .unwrap()
        .expect("a change");
    assert_eq!(p.changes.len(), 1);
    assert_eq!(p.changes[0].path, "sources.lock");
    assert!(
        !t.path().join("sources.lock").exists(),
        "nothing written yet"
    );
}

#[test]
fn bad_locations_are_refused() {
    let lock = lock_with_workspace();
    for bad in ["", "  ", "-c core.sshCommand=evil"] {
        assert!(
            sy_source::connect(&lock, SourceKind::GitRepo, bad, None, "2026-11-16").is_err(),
            "{bad:?}"
        );
    }
}

#[test]
fn one_broken_source_never_stops_the_others() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let mut lock = SourcesLock::default();
    let mut good = source(
        "skills",
        SourceKind::GitRepo,
        fixture("skills-repo").to_str().unwrap(),
    );
    good.rank = 1;
    lock.sources.push(good);
    lock.sources.push(source(
        "old-lock",
        SourceKind::SkillIndex,
        fixture("skills-sh-v9").to_str().unwrap(),
    ));
    lock.sources.push(source(
        "apm",
        SourceKind::PackageManifest,
        fixture("apm").to_str().unwrap(),
    ));
    let all = sy_source::list_all(&lock, &cx);
    let ids: Vec<&str> = all.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["apm", "old-lock", "skills"]);
    assert!(all[0].1.is_ok());
    assert_eq!(all[1].1.as_ref().unwrap_err().format, "skills-sh");
    assert_eq!(all[2].1.as_ref().unwrap().items.len(), 3);
}

#[test]
fn the_holding_area_reads_a_snapshot_outside_the_workspace() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    // Inside the workspace (its root, here) is refused: a holding area is a snapshot (L6.9).
    let s = source("hold", SourceKind::HoldingArea, ".");
    assert!(sy_source::list(&s, &cx).is_err());
    let snap = t.path().join("snap");
    std::fs::create_dir_all(snap.join("03-skills/a")).unwrap();
    std::fs::write(snap.join("03-skills/a/SKILL.md"), "---\nname: a\n---\nA.\n").unwrap();
    std::fs::write(
        t.path().join("snap.snapshot.json"),
        r#"{"source":"x","commit":"abc1234","taken":"2026-11-16T00:00:00Z","files":1,"markdown_files":1,"local_only":true,"note":""}"#,
    )
    .unwrap();
    let s = source("hold", SourceKind::HoldingArea, snap.to_str().unwrap());
    let l = sy_source::list(&s, &cx).unwrap();
    assert_eq!(l.format, "holding-area");
    assert_eq!(l.commit.as_deref(), Some("abc1234"));
    assert_eq!(paths(&l), ["03-skills/a"]);
}

#[test]
fn a_fetch_folder_must_exist() {
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let s = source(
        "skills",
        SourceKind::GitRepo,
        fixture("skills-repo").to_str().unwrap(),
    );
    let l = sy_source::list(&s, &cx).unwrap();
    let err = sy_source::fetch(&s, &l.items[0], &cx, &t.path().join("nope")).unwrap_err();
    assert!(err.message.contains("can't fetch into"), "{err}");
}

#[test]
fn guesses_the_kind_of_a_pasted_location() {
    use SourceKind::*;
    let t = tempfile::tempdir().unwrap();
    let cx = context(t.path());
    let up = t.path().join("up");
    repo("skills-repo", &up);
    let f = |n: &str| fixture(n).to_str().unwrap().to_owned();
    for (loc, want) in [
        (
            "https://registry.modelcontextprotocol.io".to_owned(),
            McpRegistry,
        ),
        (f("apm"), PackageManifest),
        (format!("{}/apm.yml", f("apm")), PackageManifest),
        (f("skills-sh"), SkillIndex),
        (f("marketplace"), PluginMarketplace),
        (up.to_str().unwrap().to_owned(), PluginMarketplace),
        (format!("{}/skills", f("skills-repo")), GitRepo),
    ] {
        assert_eq!(sy_source::detect(&loc, &cx).unwrap(), want, "{loc}");
    }
    assert!(sy_source::detect(&format!("{}/README.md", f("skills-repo")), &cx).is_err());
}
