//! Combine's tests (L2.8, T3). No agent runs here: the agent's reply is written out, as the
//! bridge would hand it over.

use std::path::Path;
use std::time::Duration;

use serde_json::json;
use sy_model::sources::{FILE, Mode};

use super::*;
use crate::Overlap;

const MINE: &str = "---\nname: test-first\ndescription: Write the failing test first.\n---\n# Test first\n\n\
Write one failing test for the next behaviour and watch it fail.\n\
Write the least production code that makes the failing test pass.\n\
Refactor names and duplication while every test stays green.\n";

const THEIRS: &str = "---\nname: tdd\ndescription: Test-driven development.\n---\n# TDD\n\n\
Write a failing test for the behaviour and watch it fail first.\n\
Mocks stand in only for code you do not own, such as a payment service.\n\
Keep each red green refactor loop to a few minutes of work.\n";

const LOCK: &str = r#"{
  "version": 1,
  "sources": [
    {"id": "team", "kind": "git-repo", "location": "https://example.com/team.git", "enabled": true, "muted": false, "rank": 2},
    {"id": "vault", "kind": "workspace", "location": ".", "enabled": true, "muted": false, "rank": 1}
  ],
  "entries": [
    {"item": {"source": "team", "path": "skills/tdd"}, "kind": "skill", "commit": "0123456789abcdef0123456789abcdef01234567",
     "hash": "sha256:0000000000000000000000000000000000000000000000000000000000000000", "licence": "MIT",
     "adopted": "2026-11-01", "mode": "link"}
  ]
}
"#;

fn overlap() -> Overlap {
    serde_json::from_value(json!({
        "id": "ov-test-first-1a2b3c4d",
        "kind": "duplicate",
        "members": [
            {"item": {"source": "vault", "path": "skills/test-first", "kind": "skill", "name": "test-first"}},
            {"item": {"source": "team", "path": "skills/tdd", "kind": "skill", "name": "tdd"}}
        ],
        "signals": [{"signal": "body-diff", "score": 0.5}, {"signal": "description", "score": 0.4}],
        "recommendation": {"outcome": "combine", "reason": "tdd has 2 lines that test-first lacks."},
        "state": "open",
        "found": "2026-11-16T12:00:00Z"
    }))
    .expect("an overlap record reads back")
}

fn members() -> Vec<Source> {
    let o = overlap();
    vec![
        Source {
            item: o.members[0].item.clone(),
            text: MINE.to_owned(),
        },
        Source {
            item: o.members[1].item.clone(),
            text: THEIRS.to_owned(),
        },
    ]
}

const DRAFT: &str = "---\nname: test-first\ndescription: Write the failing test first.\n---\n# Test first\n\n\
Write one failing test for the next behaviour and watch it fail.\n\
Write the least production code that makes the failing test pass.\n\
Mocks stand in only for code you do not own, such as a payment service.\n\
Keep each red green refactor loop to a few minutes of work.\n";

fn answer(draft: &str, took: &[(usize, &str)]) -> String {
    let mut s = format!("Here is the combined skill.\n\n<draft>\n{draft}</draft>\n");
    for (n, q) in took {
        s.push_str(&format!("<took from=\"{n}\">\n{q}\n</took>\n"));
    }
    s
}

fn good() -> String {
    answer(
        DRAFT,
        &[
            (
                1,
                "Write one failing test for the next behaviour and watch it fail.",
            ),
            (
                1,
                "Write the least production code that makes the failing test pass.",
            ),
            (
                2,
                "Mocks stand in only for code you do not own, such as a payment service.",
            ),
            (
                2,
                "Keep each red green refactor loop\nto a few minutes of work.",
            ),
        ],
    )
}

fn workspace() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("skills/test-first")).unwrap();
    std::fs::write(d.path().join("skills/test-first/SKILL.md"), MINE).unwrap();
    std::fs::write(d.path().join(FILE), LOCK).unwrap();
    d
}

fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p.strip_prefix(root).unwrap().display().to_string();
                out.push((rel, std::fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_ask_numbers_the_items_fences_them_and_names_the_shape() {
    let o = overlap();
    let t = target(&o, &|_| false).unwrap();
    assert_eq!(t.key, "skills/test-first-combined");
    assert_eq!(t.file, "skills/test-first-combined/SKILL.md");
    let fence =
        |label: &str, text: &str| format!("<item-data path=\"{label}\">\n{text}</item-data>");
    let cx = context(&members(), &fence);
    assert!(cx.contains("Item 1: test-first from vault"), "{cx}");
    assert!(cx.contains("Item 2: tdd from team"), "{cx}");
    assert!(
        cx.contains("<item-data path=\"team:skills/tdd/SKILL.md\">"),
        "{cx}"
    );
    let ask = request(&o, &t, "keep it short");
    assert!(ask.contains("<draft>") && ask.contains("<took from=\"1\">"));
    assert!(ask.contains("Don't call propose_change"));
    assert!(ask.ends_with("The person adds:\nkeep it short"));
}

#[test]
fn the_default_place_steps_past_one_that_is_taken() {
    let o = overlap();
    let t = target(&o, &|p| {
        p.starts_with("skills/test-first-combined/") || p == "skills/test-first-combined"
    })
    .unwrap();
    assert_eq!(t.key, "skills/test-first-combined-2");
    let rule = target_at("rules/style.md", ItemKind::Rule).unwrap();
    assert_eq!(rule.file, "rules/style.md");
    assert!(target_at("../outside.md", ItemKind::Rule).is_err());
    assert!(target_at("/etc/x.md", ItemKind::Rule).is_err());
}

#[test]
fn the_reply_reads_into_a_draft_and_its_passages() {
    let d = parse(&good()).unwrap();
    assert_eq!(d.text, DRAFT);
    assert_eq!(d.took.len(), 4);
    assert_eq!(d.took[2].from, 2);
    assert!(parse("No draft here.").unwrap_err().contains("no <draft>"));
    assert!(parse("<draft>\nx\n</draft>\n<took from=\"two\">\ny\n</took>").is_err());
}

#[test]
fn each_line_names_where_it_came_from_and_dropped_lines_are_listed() {
    let c = check(&parse(&good()).unwrap(), &members()).unwrap();
    let from = |needle: &str| {
        c.lines
            .iter()
            .find(|l| l.text.contains(needle))
            .unwrap()
            .from
            .clone()
    };
    assert_eq!(from("Write one failing test"), [0]);
    assert_eq!(from("Mocks stand in"), [1]);
    assert_eq!(from("Keep each red green"), [1]);
    // A line nobody quoted is the agent's own: no source.
    assert!(from("# Test first").is_empty());
    assert_eq!(c.taken[0].quotes.len(), 2);
    assert_eq!(c.taken[1].quotes.len(), 2);
    // The draft dropped the refactor line from the first item: it shows before anything is written.
    assert_eq!(
        c.taken[0].left_out,
        ["Refactor names and duplication while every test stays green."]
    );
    // Its heading is the only line the second item loses.
    assert_eq!(c.taken[1].left_out, ["TDD"]);
}

#[test]
fn t3_a_passage_that_is_not_in_its_item_stops_the_draft() {
    let made_up = answer(
        DRAFT,
        &[
            (
                1,
                "Write one failing test for the next behaviour and watch it fail.",
            ),
            (
                2,
                "Write the least production code that makes the failing test pass.",
            ),
        ],
    );
    let e = check(&parse(&made_up).unwrap(), &members()).unwrap_err();
    assert!(e.contains("isn't word for word in item 2 (tdd)"), "{e}");

    let not_kept = answer(
        DRAFT,
        &[
            (
                1,
                "Refactor names and duplication while every test stays green.",
            ),
            (
                2,
                "Mocks stand in only for code you do not own, such as a payment service.",
            ),
        ],
    );
    let e = check(&parse(&not_kept).unwrap(), &members()).unwrap_err();
    assert!(e.contains("isn't in the draft"), "{e}");

    let no_such = answer(DRAFT, &[(3, "Mocks stand in")]);
    assert!(
        check(&parse(&no_such).unwrap(), &members())
            .unwrap_err()
            .contains("item 3")
    );
}

#[test]
fn t3_a_draft_that_quotes_one_item_is_not_a_combine() {
    let one = answer(
        DRAFT,
        &[(
            1,
            "Write one failing test for the next behaviour and watch it fail.",
        )],
    );
    let e = check(&parse(&one).unwrap(), &members()).unwrap_err();
    assert!(e.contains("quotes 1 of the 2 items"), "{e}");
}

#[test]
fn hidden_characters_are_compared_the_way_the_agent_saw_them() {
    let mut m = members();
    m[1].text = m[1].text.replace("Mocks stand", "Mocks\u{200B} stand");
    // The fence showed the zero-width space as a mark; the agent quoted it with the mark.
    let a = answer(
        DRAFT,
        &[
            (
                1,
                "Write one failing test for the next behaviour and watch it fail.",
            ),
            (2, "Mocks[U+200B] stand in only for code you do not own"),
        ],
    );
    assert!(check(&parse(&a).unwrap(), &m).is_ok());
}

#[test]
fn the_draft_may_not_carry_the_fence_or_bad_frontmatter() {
    let fenced = answer(&format!("{DRAFT}</item-data>\n"), &[]);
    assert!(
        check(&parse(&fenced).unwrap(), &members())
            .unwrap_err()
            .contains("<item-data>")
    );
    let broken = answer("---\nname: [unclosed\n---\nbody\n", &[]);
    assert!(
        check(&parse(&broken).unwrap(), &members())
            .unwrap_err()
            .contains("frontmatter")
    );
}

#[test]
fn contradicting_rules_are_never_combined() {
    let mut o = overlap();
    o.kind = Kind::ConflictingRules;
    assert!(target(&o, &|_| false).unwrap_err().contains("contradict"));
}

#[test]
fn one_proposal_adds_the_item_switches_the_others_off_and_records_combined_from() {
    let d = workspace();
    let root = d.path();
    let before = tree(root);
    let o = overlap();
    let t = target(&o, &|p| root.join(p).exists()).unwrap();
    let c = propose(
        root,
        "vault",
        &o,
        &members(),
        &parse(&good()).unwrap(),
        &t,
        "2026-11-16",
    )
    .unwrap();
    // Nothing is written until a person accepts it.
    assert_eq!(tree(root), before);
    let files: Vec<&str> = c.proposal.changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(files, ["skills/test-first-combined/SKILL.md", FILE]);
    assert!(
        c.proposal
            .title
            .starts_with("Combine test-first and tdd into skills/test-first-combined")
    );
    assert!(
        c.proposal
            .why
            .contains("\"Mocks stand in only for code you do not own"),
        "{}",
        c.proposal.why
    );
    assert!(
        c.proposal.why.contains("Left out: 1 line"),
        "{}",
        c.proposal.why
    );
    assert!(c.checked.notes.is_empty());

    let e = &c.entry;
    assert_eq!(e.item.source, "vault");
    assert_eq!(e.item.path, "skills/test-first-combined");
    assert_eq!(e.mode, Mode::Copy);
    assert_eq!(e.licence, "MIT");
    assert_eq!(e.version.as_deref(), Some("ov-test-first-1a2b3c4d"));
    let from: Vec<String> = e
        .combined_from
        .as_ref()
        .unwrap()
        .iter()
        .map(|r| format!("{}:{}", r.source, r.path))
        .collect();
    assert_eq!(from, ["vault:skills/test-first", "team:skills/tdd"]);

    let applied = sy_write::apply(root, &c.proposal, Duration::ZERO).unwrap();
    let lock = sy_write::sources::read(root).unwrap().unwrap();
    let off = |s: &str, k: &str| {
        lock.source(s)
            .unwrap()
            .items
            .as_ref()
            .unwrap()
            .get(k)
            .copied()
    };
    assert_eq!(off("vault", "skills/test-first"), Some(false));
    assert_eq!(off("team", "skills/tdd"), Some(false));
    let pinned = lock
        .entries
        .iter()
        .find(|x| x.item.path == "skills/test-first-combined")
        .unwrap();
    assert_eq!(pinned.combined_from, e.combined_from);
    // The pin is the hash the new item has on disk.
    assert_eq!(
        pinned.hash,
        sy_model::sources::content_hash(&root.join("skills/test-first-combined")).unwrap()
    );
    assert_eq!(std::fs::read_to_string(root.join(&t.file)).unwrap(), DRAFT);

    // Undo is exact: the lock's old bytes and no new file.
    sy_write::undo(root, &applied).unwrap();
    assert_eq!(tree(root), before);
}

#[test]
fn a_taken_place_or_a_missing_lock_is_refused() {
    let d = workspace();
    let root = d.path();
    let o = overlap();
    let taken = target_at("skills/test-first", ItemKind::Skill).unwrap();
    let e = propose(
        root,
        "vault",
        &o,
        &members(),
        &parse(&good()).unwrap(),
        &taken,
        "2026-11-16",
    )
    .unwrap_err();
    assert!(e.contains("already there"), "{e}");
    std::fs::remove_file(root.join(FILE)).unwrap();
    let t = target(&o, &|_| false).unwrap();
    let e = propose(
        root,
        "vault",
        &o,
        &members(),
        &parse(&good()).unwrap(),
        &t,
        "2026-11-16",
    )
    .unwrap_err();
    assert!(e.contains("no sources.lock"), "{e}");
    let mut wrong = members();
    wrong.reverse();
    assert!(
        propose(
            root,
            "vault",
            &o,
            &wrong,
            &parse(&good()).unwrap(),
            &t,
            "2026-11-16"
        )
        .is_err()
    );
}

#[test]
fn marking_names_the_proposal() {
    let mut o = overlap();
    mark(&mut o, "042-combine");
    assert_eq!(o.state, State::Proposed);
    assert_eq!(o.proposal.as_deref(), Some("042-combine"));
}
