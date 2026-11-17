//! Summaries (Stage L item L3.3): one generated file per folder, each summary with its source's
//! hash; regenerated only when that hash moves; a stale one is caught; every write a proposal.

use std::fs;
use std::path::Path;
use std::time::Duration;

use sy_direct::summaries::{
    self, FILE, SELF, SummaryFile, SummaryState, agent, file_of, folder_hash, folders,
};
use sy_index::{Dialects, Index, IndexItem, ItemQuery};

const NOW: &str = "2026-11-16T10:00:00Z";
const LATER: &str = "2026-11-17T09:00:00Z";

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// A small layered workspace: two skills, a framework, two knowledge notes and a baton.
fn workspace() -> tempfile::TempDir {
    let ws = tempfile::tempdir().unwrap();
    let r = ws.path();
    write(
        r,
        "03-skills/figma-use/SKILL.md",
        "---\nname: figma-use\ndescription: Use Figma through its plugin API.\n---\n# Figma\n\nLoad pages and fonts first.\n\n## Order\n## Gotchas\n",
    );
    write(r, "03-skills/figma-use/reference/api.md", "# API\n");
    write(
        r,
        "03-skills/qa/SKILL.md",
        "---\nname: qa\ndescription: Check work.\n---\n# QA\n",
    );
    write(
        r,
        "01-frameworks/06-qa.md",
        "# QA framework\n\nEvery output passes four gates before it ships.\n",
    );
    write(
        r,
        "08-knowledge/tokens.md",
        "# Tokens\n\nDesign tokens are named values.\n",
    );
    write(r, "08-knowledge/color.md", "# Color\n\nContrast first.\n");
    write(
        r,
        "08-knowledge/README.md",
        "# Knowledge\n\nWhat we learned from real work.\n",
    );
    write(r, "06-context/CRITICAL_FACTS.md", "# Facts\n");
    write(r, "07-projects/app/SESSION-STATE.md", "# Baton\n");
    ws
}

/// The one index as the live parser keeps it: files read, then the items synced.
fn index(root: &Path) -> (Vec<IndexItem>, Vec<String>) {
    let (dialect, _) = Dialects::builtin().detect(root);
    let mut ix = Index::open_in_memory(root, dialect).unwrap();
    ix.refresh().unwrap();
    ix.sync_items(None).unwrap();
    (
        ix.items(&ItemQuery::default()).unwrap(),
        ix.paths().unwrap(),
    )
}

fn apply(root: &Path, p: &sy_write::Proposal) -> sy_write::Applied {
    sy_write::apply(root, p, Duration::ZERO).unwrap()
}

fn read(root: &Path, folder: &str) -> SummaryFile {
    serde_json::from_str(&fs::read_to_string(root.join(file_of(folder))).unwrap()).unwrap()
}

fn entry<'a>(f: &'a SummaryFile, item: &str) -> &'a summaries::SummaryEntry {
    f.summaries.iter().find(|e| e.item == item).unwrap()
}

/// Writes the workspace's first set of summaries.
fn first_set(root: &Path) {
    let (items, files) = index(root);
    let p = summaries::propose(root, &items, &files, None, NOW)
        .unwrap()
        .unwrap();
    apply(root, &p);
}

#[test]
fn every_folder_holding_an_item_gets_one_file_with_a_hash_per_summary() {
    let ws = workspace();
    let r = ws.path();
    let (items, files) = index(r);

    let before = summaries::survey(r, &items, &files);
    assert!(before.count(SummaryState::Missing) > 0);
    assert!(!before.fails(), "missing summaries are counted, not failed");

    let p = summaries::propose(r, &items, &files, None, NOW)
        .unwrap()
        .unwrap();
    let mut paths: Vec<&str> = p.changes.iter().map(|c| c.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "01-frameworks/_summaries.json",
            "03-skills/_summaries.json",
            "08-knowledge/_summaries.json"
        ],
        "one file per folder; a skill is summarised beside it, never inside it"
    );
    apply(r, &p);

    let skills = read(r, "03-skills");
    assert_eq!(skills.folder, "03-skills");
    let items_named: Vec<&str> = skills.summaries.iter().map(|e| e.item.as_str()).collect();
    assert_eq!(items_named, [SELF, "figma-use", "qa"]);
    let figma = entry(&skills, "figma-use");
    assert_eq!(figma.l0, "Use Figma through its plugin API.");
    assert!(
        figma.l1.contains("Load pages and fonts first."),
        "{}",
        figma.l1
    );
    assert!(
        figma.l1.contains("Sections: Order; Gotchas."),
        "{}",
        figma.l1
    );
    assert_eq!(figma.written.as_deref(), Some(NOW));
    let figma_item = items
        .iter()
        .find(|i| i.path == "03-skills/figma-use")
        .unwrap();
    assert_eq!(Some(&figma.source_hash), figma_item.hash.as_ref());
    let folder = entry(&skills, SELF);
    assert_eq!(folder.l0, "03-skills: 2 skills.");
    assert_eq!(
        folder.source_hash,
        folder_hash(&folders(&items).folders["03-skills"])
    );

    // A folder with a README reads its words; a file with no description reads its paragraph.
    let knowledge = read(r, "08-knowledge");
    assert_eq!(
        entry(&knowledge, SELF).l0,
        "What we learned from real work."
    );
    assert_eq!(
        entry(&knowledge, "tokens.md").l0,
        "Design tokens are named values."
    );

    // Every entry keeps the schema's rules, and the files read back as fresh.
    for f in [&skills, &knowledge, &read(r, "01-frameworks")] {
        for e in &f.summaries {
            assert_eq!(e.problem(), None, "{e:?}");
        }
    }
    let (items, files) = index(r);
    let after = summaries::survey(r, &items, &files);
    assert_eq!(after.count(SummaryState::Fresh), 3 + 6, "{after:#?}");
    assert!(after.folders.iter().all(|f| f.is_fresh()), "{after:#?}");
    assert!(!after.fails());
    assert_eq!(
        summaries::propose(r, &items, &files, None, LATER)
            .unwrap()
            .map(|p| p.title),
        None,
        "nothing changed, so nothing is written again"
    );
}

#[test]
fn only_a_summary_whose_source_hash_moved_is_written_again() {
    let ws = workspace();
    let r = ws.path();
    first_set(r);
    // A person's (or an agent's) better words for both notes.
    let mut f = read(r, "08-knowledge");
    for e in &mut f.summaries {
        if e.item != SELF {
            e.l0 = format!("Hand-written words for {}.", e.item);
        }
    }
    fs::write(r.join(file_of("08-knowledge")), summaries::to_text(&f)).unwrap();

    // One note changes.
    write(
        r,
        "08-knowledge/color.md",
        "# Color\n\nContrast first, then hue.\n",
    );
    let (items, files) = index(r);
    let s = summaries::survey(r, &items, &files);
    assert!(
        s.fails(),
        "a summary whose hash no longer matches fails the check"
    );
    let k = s
        .folders
        .iter()
        .find(|f| f.folder == "08-knowledge")
        .unwrap();
    let state = |item: &str| k.rows.iter().find(|row| row.item == item).unwrap().state;
    assert_eq!(state("color.md"), SummaryState::Stale);
    assert_eq!(
        state(SELF),
        SummaryState::Stale,
        "the folder's listing changed too"
    );
    assert_eq!(state("tokens.md"), SummaryState::Fresh);
    let row = k.rows.iter().find(|row| row.item == "color.md").unwrap();
    assert_ne!(row.recorded_hash, row.current_hash);
    assert!(
        s.folders
            .iter()
            .filter(|f| f.folder != "08-knowledge")
            .all(|f| f.is_fresh())
    );

    let p = summaries::propose(r, &items, &files, None, LATER)
        .unwrap()
        .unwrap();
    assert_eq!(p.changes.len(), 1, "only the folder that changed");
    apply(r, &p);
    let f = read(r, "08-knowledge");
    let tokens = entry(&f, "tokens.md");
    assert_eq!(
        tokens.l0, "Hand-written words for tokens.md.",
        "a fresh entry is kept word for word"
    );
    assert_eq!(tokens.written.as_deref(), Some(NOW));
    let color = entry(&f, "color.md");
    assert_eq!(
        color.l0, "Contrast first, then hue.",
        "the stale one is drafted again"
    );
    assert_eq!(color.written.as_deref(), Some(LATER));

    let (items, files) = index(r);
    assert!(!summaries::survey(r, &items, &files).fails());
}

#[test]
fn a_summary_of_a_gone_item_is_an_orphan_and_an_empty_folders_file_is_removed() {
    let ws = workspace();
    let r = ws.path();
    first_set(r);
    fs::remove_file(r.join("08-knowledge/color.md")).unwrap();
    fs::remove_file(r.join("01-frameworks/06-qa.md")).unwrap();
    let (items, files) = index(r);
    let s = summaries::survey(r, &items, &files);
    assert!(s.fails());
    let k = s
        .folders
        .iter()
        .find(|f| f.folder == "08-knowledge")
        .unwrap();
    let color = k.rows.iter().find(|row| row.item == "color.md").unwrap();
    assert_eq!((color.state, color.kind), (SummaryState::Orphan, None));
    let fw = s
        .folders
        .iter()
        .find(|f| f.folder == "01-frameworks")
        .unwrap();
    assert_eq!(fw.orphan, 2, "the folder and its one item: {fw:#?}");

    let p = summaries::propose(r, &items, &files, None, LATER)
        .unwrap()
        .unwrap();
    let removal = p
        .changes
        .iter()
        .find(|c| c.path == "01-frameworks/_summaries.json")
        .unwrap();
    assert!(removal.removes);
    let applied = apply(r, &p);
    assert!(!r.join("01-frameworks").join(FILE).exists());
    assert!(
        read(r, "08-knowledge")
            .summaries
            .iter()
            .all(|e| e.item != "color.md")
    );

    // Exact undo puts both files back, byte for byte.
    let before: Vec<(String, Vec<u8>)> = applied
        .written
        .iter()
        .map(|c| (c.path.clone(), c.before.clone()))
        .collect();
    sy_write::undo(r, &applied).unwrap();
    for (path, bytes) in before {
        assert_eq!(fs::read(r.join(&path)).unwrap(), bytes, "{path}");
    }
}

#[test]
fn proposing_for_some_folders_leaves_the_others_alone() {
    let ws = workspace();
    let r = ws.path();
    let (items, files) = index(r);
    let p = summaries::propose(r, &items, &files, Some(&["03-skills".to_owned()]), NOW)
        .unwrap()
        .unwrap();
    assert_eq!(p.changes.len(), 1);
    assert_eq!(p.changes[0].path, "03-skills/_summaries.json");
    assert_eq!(p.title, "Refresh the summaries in 03-skills");
}

#[test]
fn a_file_that_breaks_the_rules_reads_as_missing_with_its_problems() {
    let ws = workspace();
    let r = ws.path();
    first_set(r);
    let mut f = read(r, "08-knowledge");
    f.summaries[1].l0 = "Two\nlines".into();
    fs::write(r.join(file_of("08-knowledge")), summaries::to_text(&f)).unwrap();
    let (items, _) = index(r);
    let k = summaries::folder(r, &items, "08-knowledge").unwrap();
    assert_eq!(k.problems.len(), 1, "{k:#?}");
    assert!(k.problems[0].contains("one line"));
    assert_eq!(k.missing, 1);

    fs::write(r.join(file_of("08-knowledge")), "{ not json").unwrap();
    let k = summaries::folder(r, &items, "08-knowledge").unwrap();
    assert!(k.exists);
    assert!(k.problems[0].contains("doesn't read"), "{:?}", k.problems);
    assert_eq!(k.missing, 4, "the folder, its README and two notes");
    assert!(summaries::folder(r, &items, "nowhere").is_none());
}

#[test]
fn an_agents_answer_becomes_a_proposal_with_synapses_hashes() {
    let ws = workspace();
    let r = ws.path();
    first_set(r);
    let (items, _) = index(r);
    let ask = agent::ask(&items, "08-knowledge", Some(&["color.md".to_owned()])).unwrap();
    assert_eq!(ask.items.len(), 1);
    assert!(
        ask.prompt
            .contains("`color.md`: the knowledge at `08-knowledge/color.md`")
    );
    assert!(ask.prompt.contains("at most 200 characters"));
    assert!(agent::ask(&items, "08-knowledge", Some(&["nope.md".to_owned()])).is_err());

    let answer = r#"Done. ```json
{"summaries":[{"item":"color.md","l0":"How we pick colours: contrast first.","l1":"Covers contrast ratios and when to check them.","source_hash":"sha256:0000000000000000000000000000000000000000000000000000000000000000"}]}
```"#;
    let taken = agent::take(r, &items, &ask, answer, LATER).unwrap();
    assert_eq!(taken.used, ["color.md"]);
    let p = taken.proposal.unwrap();
    assert!(p.why.contains("your agent"));
    apply(r, &p);
    let f = read(r, "08-knowledge");
    let color = entry(&f, "color.md");
    assert_eq!(color.l0, "How we pick colours: contrast first.");
    assert_eq!(
        color.source_hash, ask.items[0].hash,
        "the hash is Synapse's, not the agent's"
    );
    assert_eq!(
        entry(&f, "tokens.md").written.as_deref(),
        Some(NOW),
        "others untouched"
    );

    // The item changes while the agent works: its new summary reads as stale at once.
    let ask = agent::ask(&items, "08-knowledge", Some(&["color.md".to_owned()])).unwrap();
    write(
        r,
        "08-knowledge/color.md",
        "# Color\n\nChanged meanwhile.\n",
    );
    let answer = r#"{"summaries":[{"item":"color.md","l0":"Colours.","l1":"Colours, again."}]}"#;
    let p = agent::take(r, &items, &ask, answer, LATER)
        .unwrap()
        .proposal
        .unwrap();
    apply(r, &p);
    let (items, files) = index(r);
    let s = summaries::survey(r, &items, &files);
    let k = s
        .folders
        .iter()
        .find(|f| f.folder == "08-knowledge")
        .unwrap();
    let color = k.rows.iter().find(|row| row.item == "color.md").unwrap();
    assert_eq!(color.state, SummaryState::Stale);
}

#[test]
fn a_batchs_items_name_the_folders_to_look_at() {
    let ws = workspace();
    let r = ws.path();
    let (dialect, _) = Dialects::builtin().detect(r);
    let mut ix = Index::open_in_memory(r, dialect).unwrap();
    ix.refresh().unwrap();
    ix.sync_items(None).unwrap();
    write(r, "08-knowledge/new.md", "# New\n");
    write(
        r,
        "03-skills/qa/SKILL.md",
        "---\nname: qa\ndescription: Check.\n---\n",
    );
    let (_, delta) = ix
        .update_delta(&["08-knowledge/new.md", "03-skills/qa/SKILL.md"])
        .unwrap();
    let change = ix.sync_items(Some(&delta)).unwrap();
    let touched: Vec<String> = summaries::touched(&change).into_iter().collect();
    assert_eq!(touched, ["03-skills", "08-knowledge"]);
}
