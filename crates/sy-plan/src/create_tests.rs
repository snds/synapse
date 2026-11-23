use std::path::Path;

use super::*;

fn t2() -> Vec<Spec> {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/t2/profiles.json"),
    )
    .unwrap();
    specs(&text).unwrap()
}

fn spoke(level: &str, seniority: Option<&str>) -> SkillSpec {
    SkillSpec {
        name: "ux-synthesis".to_owned(),
        kind: "spoke".to_owned(),
        hub: Some("lead-ux".to_owned()),
        level: level.to_owned(),
        seniority: seniority.map(str::to_owned),
        desc: "Turns notes into themes.".to_owned(),
        triggers: "affinity mapping, research synthesis".to_owned(),
        title: None,
    }
}

#[test]
fn a_skill_is_written_at_its_level() {
    let hobby = skill_file(&spoke("hobbyist", None));
    assert!(hobby.starts_with("---\nname: ux-synthesis\ndescription: \"Turns notes into themes. Use for affinity mapping or research synthesis.\"\nmetadata:\n  tier: spoke\n  hub: lead-ux\n  level: hobbyist\n  triggers: \"affinity mapping, research synthesis\"\n---\n"), "{hobby}");
    assert!(
        hobby.contains("## Foundations to learn")
            && hobby.contains("[lead-ux](../lead-ux/SKILL.md)")
    );
    let expert = skill_file(&spoke("expert", Some("staff")));
    assert!(
        expert.contains("## Judgment calls and edge cases")
            && expert.contains("## Setting the bar")
            && expert.contains("staff-level")
    );
    assert!(!expert.contains("Foundations to learn"));
    // Learned defaults: a description within the spec, and triggers always.
    let mut long = spoke("intermediate", None);
    long.desc = "word ".repeat(400);
    long.triggers = String::new();
    let f = skill_file(&long);
    let desc = f
        .lines()
        .find_map(|l| l.strip_prefix("description: "))
        .unwrap();
    assert!(
        desc.chars().count() <= 1026,
        "{} characters",
        desc.chars().count()
    );
    assert!(f.contains("  triggers: \"ux synthesis\""));
}

#[test]
fn the_profile_is_wsxs_yaml_subset() {
    let s = &t2()[0];
    let y = profile_yaml(s);
    assert!(y.starts_with("context: personal-solo\ncontexts:\n  personal:\n    interests: [game-design, 3d-rendering]\n"), "{y}");
    assert!(y.contains("identity:\n  handle: priya\n  name: Priya Nair\n"));
    assert!(y.contains("schema_version: \"0.2\"\n"));
}

#[test]
fn a_bad_spec_is_refused() {
    let mut s = t2()[0].clone();
    s.skills[1].hub = Some("nowhere".to_owned());
    assert!(build(&s, "2026-10-18").unwrap_err().contains("hub nowhere"));
    let mut s = t2()[0].clone();
    s.skills[0].name = "close-out".to_owned();
    assert!(
        build(&s, "2026-10-18")
            .unwrap_err()
            .contains("pattern skills")
    );
}

#[test]
fn every_t2_profile_makes_a_clean_workspace_that_routes() {
    for spec in t2() {
        let plan = build(&spec, "2026-10-18").unwrap();
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join(&spec.id);
        crate::write(&plan, None, &dest).unwrap();
        assert_eq!(
            crate::dialect::detect(&dest).dialect,
            "snds-workspace",
            "{}",
            spec.id
        );
        let inv = crate::inventory::inventory(&dest, None).unwrap();
        assert_eq!(
            inv.unknown,
            Vec::<String>::new(),
            "{}: every file typed",
            spec.id
        );
        let mut ix = sy_index::Index::open_in_memory(
            &dest,
            crate::dialect::layout("snds-workspace").unwrap(),
        )
        .unwrap();
        ix.refresh().unwrap();
        let report = sy_check::run(&ix).unwrap();
        assert!(
            report.migrated,
            "{}: workspace.json declares model v1",
            spec.id
        );
        // Not one issue, at any severity, but the outlines Create makes: one per domain skill.
        let outlines = report
            .issues
            .iter()
            .filter(|i| i.check == "skills.outline")
            .count();
        let others: Vec<String> = report
            .issues
            .iter()
            .filter(|i| i.check != "skills.outline")
            .map(|i| {
                format!(
                    "{:?} {} {}: {}",
                    i.severity,
                    i.check,
                    i.nodes.first().cloned().unwrap_or_default(),
                    i.summary
                )
            })
            .collect();
        assert!(others.is_empty(), "{}: {others:#?}", spec.id);
        assert_eq!(
            outlines,
            spec.skills.len(),
            "{}: each of the person's skills is an outline until it's written",
            spec.id
        );
        // Deterministic: the same profile, the same bytes.
        assert_eq!(build(&spec, "2026-10-18").unwrap(), plan, "{}", spec.id);
        let router = sy_route::Router::load(&dest);
        for s in &spec.skills {
            let first = s.triggers.split(',').next().unwrap().trim();
            let ls = router.load_set(first);
            assert!(
                ls.load.contains(&s.name),
                "{}: {first:?} loads {:?}",
                spec.id,
                ls.load
            );
            if let Some(h) = &s.hub {
                let at = |n: &str| ls.load.iter().position(|x| x == n);
                assert!(
                    at(h) < at(&s.name),
                    "{}: the hub before its spoke: {:?}",
                    spec.id,
                    ls.load
                );
            }
        }
        for p in &spec.projects {
            assert!(
                dest.join(format!("07-projects/{p}/SESSION-STATE.md"))
                    .is_file()
            );
        }
        let ignore = std::fs::read_to_string(dest.join(".gitignore")).unwrap();
        if dest.join("06-context/personal.md").exists()
            && spec.set.get("context").map(String::as_str) != Some("work")
        {
            assert!(
                ignore.contains("06-context/personal.md"),
                "{}: walled",
                spec.id
            );
        }
    }
}

#[test]
fn a_new_workspace_can_be_a_git_repository_with_its_first_commit() {
    let spec = &t2()[0];
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("ws");
    crate::write(&build(spec, "2026-10-18").unwrap(), None, &dest).unwrap();
    // A name and email to commit as, for this repository only.
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&dest)
            .status()
            .unwrap()
    };
    git(&["init", "-q", "-b", "main"]);
    for (k, v) in [
        ("user.name", "Test Person"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&["config", k, v]);
    }
    let commit = git_init(&dest).unwrap();
    assert_eq!(commit.len(), 40);
    let tracked = std::process::Command::new("git")
        .args(["ls-files"])
        .current_dir(&dest)
        .output()
        .unwrap();
    let tracked = String::from_utf8_lossy(&tracked.stdout).into_owned();
    assert!(tracked.contains("AGENTS.md") && tracked.contains(".agents/context-pack.md"));
    assert!(
        !tracked.contains("06-context/personal.md"),
        "the walled personal file stays out of git"
    );
}

// The work-workspace test of 2026-11-23 (F1, F3, F5, F7, F8, F9).

#[test]
fn f1_f9_a_project_readme_carries_what_the_project_schema_requires_and_its_details() {
    let plain = crate::create::project_readme("01-ledger-migration", &Default::default());
    assert!(
        plain.starts_with(
            "---\ntype: project\ntitle: \"Ledger Migration\"\nstatus: \"active\"\n---\n"
        ),
        "{plain}"
    );
    let d = crate::create::ProjectDetails {
        repo: Some("https://example.com/ledger.git".into()),
        conduct: Some("employer-review".into()),
        persona: Some("work".into()),
        ..Default::default()
    };
    let full = crate::create::project_readme("ledger", &d);
    for line in [
        "repo: \"https://example.com/ledger.git\"",
        "conduct: \"employer-review\"",
        "persona: \"work\"",
    ] {
        assert!(full.contains(line), "{full}");
    }
}

#[test]
fn f3_titles_keep_acronyms_in_capitals_and_a_spec_can_name_its_own() {
    assert_eq!(crate::create::title("pm-gap-analysis"), "PM Gap Analysis");
    assert_eq!(crate::create::title("ux-design"), "UX Design");
    assert_eq!(crate::create::title("qa-review"), "QA Review");
    let mut s = spoke("advanced", None);
    s.title = Some("Research Ops".into());
    assert!(crate::create::skill_file(&s).contains("\n# Research Ops\n"));
}

#[test]
fn f5_f7_the_created_layout_types_harnesses_and_roles_and_drops_the_reference_machinery() {
    let reference: serde_json::Value = serde_json::from_str(include_str!(
        "../../../docs/model/dialects/snds-workspace.layout.json"
    ))
    .unwrap();
    let l = crate::create::create_layout(&reference);
    let rules = l["layout"].as_array().unwrap();
    let has = |m: &str| rules.iter().any(|r| r["match"] == m);
    assert!(has("harnesses/**/*.json") && has("[0-9][0-9]-roles/**/*.json"));
    assert!(
        !rules
            .iter()
            .any(|r| r["match"].as_str().unwrap().starts_with("00-bootstrap")),
        "no bootstrap rules"
    );
    let mut manifest = l.clone();
    manifest["name"] = "a workspace".into();
    let layout = sy_model::layout::Layout::from_json(&manifest.to_string()).unwrap();
    for (p, sub) in [
        ("harnesses/research.finding.json", "harness"),
        ("02-harnesses/a.json", "harness"),
        ("02-roles/lead.json", "role"),
    ] {
        assert_eq!(
            layout.classify(p),
            sy_model::layout::Class::Typed {
                node_type: sy_model::node::NodeType::Data,
                subtype: Some(sub)
            },
            "{p}"
        );
    }
}
