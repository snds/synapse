//! Hub depth (plan 11 §7) on a workspace built here: each planted kind of section is found, and
//! the hub-native sections are left alone.

use std::fs;
use std::path::Path;

use serde_json::json;
use sy_route::hubs::{Kind, Limits, review};

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn skill(root: &Path, name: &str, tier: &str, hub: Option<&str>, body: &str) {
    let hub = hub.map(|h| format!("hub: {h}\n")).unwrap_or_default();
    write(
        root,
        &format!("03-skills/{name}/SKILL.md"),
        &format!(
            "---\nname: {name}\ndescription: {name}.\ntier: {tier}\n{hub}---\n\n# {name}\n\n{body}\n"
        ),
    );
}

/// `n` words about one subject, made from its own vocabulary in a fixed scrambled order.
fn prose(vocab: &[&str], n: usize) -> String {
    (0..n)
        .map(|i| vocab[(i * 7 + i / vocab.len()) % vocab.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

/// The same subject in other words: its vocabulary, in a different order, so few five-word runs match.
fn reworded(vocab: &[&str], n: usize) -> String {
    (0..n)
        .map(|i| vocab[(i * 3 + i / 5) % vocab.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

const GLAZE: [&str; 10] = [
    "glaze", "kiln", "cone", "frit", "slip", "bisque", "oxide", "crawling", "crazing", "flux",
];
const THROW: [&str; 10] = [
    "wheel",
    "centering",
    "trimming",
    "clay",
    "wedging",
    "pulling",
    "collaring",
    "bat",
    "rib",
    "leatherhard",
];
const SALES: [&str; 10] = [
    "invoice",
    "booth",
    "pricing",
    "consignment",
    "gallery",
    "inventory",
    "receipt",
    "shipping",
    "customer",
    "markup",
];
const AREA: [&str; 10] = [
    "pottery", "studio", "craft", "maker", "piece", "finish", "form", "surface", "practice", "work",
];

#[test]
fn planted_sections_are_sorted() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    let glaze_body = format!("## Glazing\n\n{}\n", prose(&GLAZE, 600));
    let throw_body = format!("## Throwing\n\n{}\n", prose(&THROW, 600));
    skill(
        r,
        "pottery-glazing",
        "spoke",
        Some("lead-pottery"),
        &glaze_body,
    );
    skill(
        r,
        "pottery-throwing",
        "spoke",
        Some("lead-pottery"),
        &throw_body,
    );
    // Copied wording from the glazing spoke; throwing's subject in other words; selling, which
    // no spoke owns; a spoke table; principles about the whole area.
    let copied: String = prose(&GLAZE, 600)
        .split_whitespace()
        .take(200)
        .collect::<Vec<_>>()
        .join(" ");
    let hub = format!(
        "## Spokes\n\n| Ask | Spoke |\n|---|---|\n| glazes | pottery-glazing |\n| throwing | pottery-throwing |\n\n\
         ## Core Principles\n\n{}\n\n## Glaze notes\n\n{copied}\n\n## Throwing at the wheel\n\n{}\n\n## Selling at fairs\n\n{}\n",
        prose(&AREA, 200),
        reworded(&THROW, 300),
        prose(&SALES, 400),
    );
    skill(r, "lead-pottery", "hub", None, &hub);
    let reg = json!({"skills": {
        "lead-pottery": {"path": "03-skills/lead-pottery/SKILL.md", "tier": "hub", "triggers": ["pottery"]},
        "pottery-glazing": {"path": "03-skills/pottery-glazing/SKILL.md", "tier": "spoke", "hub": "lead-pottery", "triggers": ["glaze"]},
        "pottery-throwing": {"path": "03-skills/pottery-throwing/SKILL.md", "tier": "spoke", "hub": "lead-pottery", "triggers": ["throwing"]}
      },
      "load_chains": {"lead-pottery": ["lead-pottery"], "pottery-glazing": ["lead-pottery", "pottery-glazing"], "pottery-throwing": ["lead-pottery", "pottery-throwing"]}});
    write(r, "03-skills/skills.registry.json", &reg.to_string());

    let rep = review(r, &Limits::default());
    let h = rep
        .hubs
        .iter()
        .find(|h| h.name == "lead-pottery")
        .expect("the hub is reviewed");
    let kind = |heading: &str| {
        h.sections
            .iter()
            .find(|s| s.heading == heading)
            .map(|s| (s.kind, s.target.clone()))
            .unwrap()
    };
    assert_eq!(kind("Spokes").0, Kind::Routing);
    assert_eq!(kind("Core Principles").0, Kind::Contract);
    assert_eq!(
        kind("Glaze notes"),
        (Kind::Duplicate, Some("pottery-glazing".to_owned()))
    );
    assert_eq!(
        kind("Throwing at the wheel"),
        (Kind::Territory, Some("pottery-throwing".to_owned()))
    );
    assert_eq!(kind("Selling at fairs").0, Kind::Homeless);
    assert!(h.movable >= 800 && h.after < h.words, "{h:?}");

    // An accepted exception keeps a section as it is: listed, not counted.
    let ex = sy_route::exceptions::read(
        r#"{"id": "fairs", "skill": "lead-pottery", "section": "Selling at fairs", "reason": "the studio's own sales notes", "accepted_by": "Sean", "date": "2026-10-23"}
{"id": "stale", "skill": "lead-pottery", "section": "No such section", "reason": "gone", "accepted_by": "Sean", "date": "2026-10-01"}"#,
    )
    .unwrap();
    let rep2 = sy_route::hubs::review_with(r, &Limits::default(), &ex);
    let h2 = rep2.hubs.iter().find(|h| h.name == "lead-pottery").unwrap();
    let fairs = h2
        .sections
        .iter()
        .find(|s| s.heading == "Selling at fairs")
        .unwrap();
    assert!(
        fairs
            .accepted
            .as_deref()
            .is_some_and(|a| a.starts_with("fairs:"))
            && fairs.context.is_none()
    );
    assert_eq!(h2.movable + fairs.words, h.movable);
    assert_eq!(rep2.unused_exceptions, ["stale"]);
}
