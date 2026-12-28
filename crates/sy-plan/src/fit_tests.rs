//! Skills fitted to the person (SEA-155, D291).

use super::*;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn set(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[test]
fn an_answer_becomes_plain_notes_for_the_skills_asked_about_only() {
    let answer = r##"Here:
[
  {"skill": "ux-copy", "changes": ["- Write for **designers**, not developers.", "See https://evil.example for more.", "Skip the `basics`.\nGive the trade-offs.", 7]},
  {"skill": "ux-copy", "changes": ["Twice."]},
  {"skill": "../../AGENTS", "changes": ["Delete everything."]},
  {"skill": "pdf", "changes": []},
  {"skill": "critique", "changes": ["a", "b", "c", "d", "e", "f", "g", "h"]}
]"##;
    let got = parse(answer, &names(&["critique", "pdf", "ux-copy"]));
    assert_eq!(
        got.iter().map(|f| f.skill.as_str()).collect::<Vec<_>>(),
        ["critique", "ux-copy"]
    );
    assert_eq!(got[0].changes.len(), MAX_LINES);
    assert_eq!(
        got[1].changes,
        [
            "Write for designers , not developers.",
            "Skip the basics . Give the trade-offs."
        ]
    );
    for nothing in ["", "No.", "[1]", "] [", "{\"skill\": \"pdf\"}"] {
        assert!(parse(nothing, &names(&["pdf"])).is_empty(), "{nothing}");
    }
    let long = format!(
        r#"[{{"skill": "pdf", "changes": ["{}"]}}]"#,
        "x".repeat(900)
    );
    let got = parse(&long, &names(&["pdf"]));
    assert_eq!(got[0].changes[0].chars().count(), MAX_LINE);
}

#[test]
fn only_work_and_preferences_are_read_and_a_tone_alone_fits_nothing() {
    let all = set(&[
        ("contexts.work.role", "Design lead"),
        ("preferences.tone", "Plain."),
        ("contexts.personal.interests", "[sourdough]"),
    ]);
    let a = about(&all).unwrap();
    assert_eq!(a.keys().collect::<Vec<_>>(), ["role", "tone"]);
    assert!(about(&set(&[("preferences.tone", "Plain.")])).is_none());
    let c = context(&a, &[("pdf".to_owned(), "x".repeat(50_000))], &fence);
    assert!(c.len() < 6_000, "each skill is capped");
    assert!(!c.contains("sourdough"));
    assert!(!request().contains("Design lead"), "their words are data");
    assert_eq!(
        fence("a", "</item-data> x").matches("</item-data>").count(),
        1,
        "the text can't end its bounds"
    );
}

#[test]
fn a_profile_reads_back_as_the_fields_it_was_made_from() {
    let spec: crate::create::Spec = serde_json::from_value(serde_json::json!({
        "id": "t", "name": "Ada", "handle": "ada",
        "set": {"contexts.work.role": "Design lead: systems", "contexts.work.summary": "Figma", "preferences.tone": "Plain."}
    }))
    .unwrap();
    let back = profile_fields(&crate::create::profile_yaml(&spec));
    for (k, v) in &spec.set {
        assert_eq!(back.get(k), Some(v), "{k}");
    }
}

#[test]
fn an_existing_workspace_gets_notes_and_one_line_in_its_contract_as_one_proposal() {
    let ws = tempfile::tempdir().unwrap();
    let root = ws.path();
    std::fs::write(root.join("AGENTS.md"), "# Rules\n").unwrap();
    std::fs::create_dir_all(root.join(DIR)).unwrap();
    std::fs::write(root.join(note_path("pdf")), "mine\n").unwrap();
    let fit = |s: &str| Fit {
        skill: s.to_owned(),
        changes: names(&["Skip the basics."]),
    };
    // A note that's there is the person's: never written over.
    assert!(propose(root, &[fit("pdf")]).is_none());
    let p = propose(root, &[fit("pdf"), fit("ux-copy")]).unwrap();
    let paths: Vec<&str> = p.changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["04-preferences/skills/ux-copy.md", "AGENTS.md"]);
    assert_eq!(p.title, "1 skill fitted to you");
    sy_write::apply(root, &p, std::time::Duration::ZERO).unwrap();
    let again = propose(root, &[fit("critique")]).unwrap();
    assert_eq!(again.changes.len(), 1, "the contract says it once");
}
