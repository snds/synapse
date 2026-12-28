//! Origin fields: written without overwriting, read back, and always removable exactly, so a
//! stamped copy still matches its pin.

use std::collections::BTreeMap;

use super::*;

const COMMIT_ID: &str = "0123456789abcdef0123456789abcdef01234567";

fn origin() -> Origin {
    Origin::new(
        "anthropics/skills",
        "skills/pdf",
        Some(COMMIT_ID),
        "Apache-2.0",
    )
    .unwrap()
}

fn one(k: &str, t: &str) -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([(k.to_owned(), t.as_bytes().to_vec())])
}

fn text(f: &BTreeMap<String, Vec<u8>>, k: &str) -> String {
    String::from_utf8(f[k].clone()).unwrap()
}

/// The stamped files still hash to the upstream hash through one of their unstamped forms.
fn round_trips(
    before: &BTreeMap<String, Vec<u8>>,
    after: &BTreeMap<String, Vec<u8>>,
    licence: &str,
) {
    let want = hash_of(before);
    assert!(
        unstamped(after, licence).iter().any(|v| hash_of(v) == want),
        "no unstamped form matches the upstream bytes"
    );
}

#[test]
fn repositories_are_urls_never_local_paths() {
    assert_eq!(
        repository_of("anthropics/skills").as_deref(),
        Some("https://github.com/anthropics/skills")
    );
    assert_eq!(
        repository_of("https://gitlab.com/a/b.git").as_deref(),
        Some("https://gitlab.com/a/b.git")
    );
    assert_eq!(
        repository_of("git@github.com:a/b.git").as_deref(),
        Some("git@github.com:a/b.git")
    );
    assert_eq!(repository_of("/Users/me/skills"), None);
    assert_eq!(repository_of("../team/skills"), None);
    assert_eq!(repository_of("C:\\Users\\me\\skills"), None);
    assert!(Origin::new("/Users/me/skills", "x", None, "MIT").is_none());
    assert_eq!(license_value("NOASSERTION"), None);
}

#[test]
fn a_skill_gets_metadata_fields_and_a_top_level_license() {
    let before = one(
        "SKILL.md",
        "---\nname: pdf\ndescription: Read PDFs.\n---\nBody.\n",
    );
    let mut after = before.clone();
    assert_eq!(
        stamp(ItemKind::Skill, &mut after, &origin()),
        Some("front matter")
    );
    assert_eq!(
        text(&after, "SKILL.md"),
        format!(
            "---\nname: pdf\ndescription: Read PDFs.\nlicense: \"Apache-2.0\"\nmetadata:\n  source-repository: \"https://github.com/anthropics/skills\"\n  source-path: \"skills/pdf\"\n  source-commit: \"{COMMIT_ID}\"\n---\nBody.\n"
        )
    );
    round_trips(&before, &after, "Apache-2.0");
    let back = read(&after).unwrap();
    assert_eq!(back, origin());
}

#[test]
fn an_existing_metadata_map_and_license_are_kept() {
    let before = one(
        "SKILL.md",
        "---\r\nname: pdf\r\nlicense: Proprietary\r\nmetadata:\r\n    author: someone\r\n    source-path: theirs\r\n---\r\nBody.\r\n",
    );
    let mut after = before.clone();
    stamp(ItemKind::Skill, &mut after, &origin()).unwrap();
    let t = text(&after, "SKILL.md");
    assert!(t.contains("license: Proprietary\r\n"));
    assert!(!t.contains("Apache"), "the upstream licence wins: {t}");
    assert!(t.contains("metadata:\r\n    source-repository: \"https://github.com/anthropics/skills\"\r\n    source-commit:"), "{t}");
    assert!(t.contains("    source-path: theirs\r\n"));
    assert_eq!(t.matches("source-path").count(), 1);
    round_trips(&before, &after, "Apache-2.0");
}

#[test]
fn nothing_missing_means_nothing_written() {
    let full = "---\nname: pdf\nlicense: MIT\nmetadata:\n  source-repository: r\n  source-path: p\n  source-commit: c\n---\n";
    let mut f = one("SKILL.md", full);
    assert_eq!(stamp(ItemKind::Skill, &mut f, &origin()), None);
    assert_eq!(text(&f, "SKILL.md"), full);
}

#[test]
fn a_rule_file_gets_top_level_fields_and_a_bare_file_gets_none() {
    let before = one("", "---\ndescription: Be plain.\n---\nBe plain.\n");
    let mut after = before.clone();
    stamp(ItemKind::Rule, &mut after, &origin()).unwrap();
    let t = text(&after, "");
    assert!(t.contains("\nsource-repository: \"https://github.com/anthropics/skills\"\n"));
    round_trips(&before, &after, "Apache-2.0");

    let mut bare = one("", "Be plain.\n");
    assert_eq!(stamp(ItemKind::Rule, &mut bare, &origin()), None);
    assert_eq!(bare.len(), 1);
}

#[test]
fn a_folder_without_front_matter_gets_a_sidecar() {
    let mut before = BTreeMap::new();
    before.insert("readme.txt".to_owned(), b"hi\n".to_vec());
    before.insert("data.json".to_owned(), b"{}\n".to_vec());
    let mut after = before.clone();
    assert_eq!(
        stamp(ItemKind::Knowledge, &mut after, &origin()),
        Some("sidecar")
    );
    let side: serde_json::Value = serde_json::from_slice(&after[SIDECAR]).unwrap();
    assert_eq!(side["source-path"], "skills/pdf");
    assert_eq!(side["license"], "Apache-2.0");
    round_trips(&before, &after, "Apache-2.0");
    assert_eq!(read(&after).unwrap().commit.as_deref(), Some(COMMIT_ID));
}

#[test]
fn a_plugin_gets_the_standard_plugin_json_fields_as_trailing_pairs() {
    let mut before = BTreeMap::new();
    before.insert(
        PLUGIN_JSON.to_owned(),
        b"{\n  \"name\": \"pdf\",\n  \"version\": \"1.2.0\"\n}\n".to_vec(),
    );
    before.insert("skills/pdf/SKILL.md".to_owned(), b"x\n".to_vec());
    let mut after = before.clone();
    assert_eq!(
        stamp(ItemKind::Plugin, &mut after, &origin()),
        Some("plugin.json")
    );
    assert_eq!(
        text(&after, PLUGIN_JSON),
        "{\n  \"name\": \"pdf\",\n  \"version\": \"1.2.0\",\n  \"repository\": \"https://github.com/anthropics/skills\",\n  \"homepage\": \"https://github.com/anthropics/skills\",\n  \"license\": \"Apache-2.0\"\n}\n"
    );
    round_trips(&before, &after, "Apache-2.0");
    assert_eq!(
        read(&after).unwrap().repository.as_deref(),
        Some("https://github.com/anthropics/skills")
    );

    // A plugin that names its own repository keeps it.
    let mut own = BTreeMap::from([(
        PLUGIN_JSON.to_owned(),
        b"{\"name\": \"pdf\", \"repository\": \"https://example.com/x\", \"license\": \"MIT\"}"
            .to_vec(),
    )]);
    let was = own.clone();
    stamp(ItemKind::Plugin, &mut own, &origin()).unwrap();
    let t = text(&own, PLUGIN_JSON);
    assert_eq!(t.matches("repository").count(), 1);
    assert!(t.contains("\"homepage\""));
    round_trips(&was, &own, "Apache-2.0");
}

#[test]
fn a_stamped_copy_on_disk_matches_its_pin_even_with_a_permanent_id() {
    use crate::sources::{HashCheck, ItemRef, LockEntry, Mode};
    let d = tempfile::tempdir().unwrap();
    let before = BTreeMap::from([
        (
            "SKILL.md".to_owned(),
            b"---\nname: pdf\nmetadata:\n  author: x\n---\nBody.\n".to_vec(),
        ),
        ("scripts/run.py".to_owned(), b"print(1)\n".to_vec()),
    ]);
    let pin = hash_of(&before);
    let mut after = before.clone();
    stamp(ItemKind::Skill, &mut after, &origin()).unwrap();
    // Create's permanent ID goes under metadata too, after the origin was written.
    let skill = text(&after, "SKILL.md").replace("metadata:\n", "metadata:\n  id: n-abcdefgh\n");
    after.insert("SKILL.md".to_owned(), skill.into_bytes());
    for (k, v) in &after {
        let p = d.path().join("skills/pdf").join(k);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, v).unwrap();
    }
    let entry = LockEntry {
        item: ItemRef {
            source: "anthropics".into(),
            path: "skills/pdf".into(),
            kind: None,
            name: None,
        },
        kind: ItemKind::Skill,
        commit: Some(COMMIT_ID.into()),
        version: None,
        hash: pin,
        licence: "Apache-2.0".into(),
        adopted: "2026-12-21".into(),
        mode: Mode::Copy,
        path: Some("skills/pdf".into()),
        combined_from: None,
        change: None,
        state: None,
        since: None,
        archived_to: None,
        detached: None,
        held: None,
        copy_hash: None,
    };
    assert_eq!(entry.check(d.path()).unwrap(), HashCheck::Matches);
    // A real hand edit still shows.
    std::fs::write(d.path().join("skills/pdf/scripts/run.py"), "print(2)\n").unwrap();
    assert!(matches!(
        entry.check(d.path()).unwrap(),
        HashCheck::Differs { .. }
    ));
}
