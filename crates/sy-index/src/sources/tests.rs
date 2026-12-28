use std::collections::BTreeMap;

use sy_model::sources::{ItemKind, ItemRef, Preference, Source, SourceKind, SourcesLock};

use super::*;

fn source(id: &str, kind: SourceKind, rank: u32) -> Source {
    Source {
        id: id.to_owned(),
        kind,
        location: id.to_owned(),
        git_ref: None,
        enabled: true,
        muted: false,
        rank,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    }
}

fn item(path: &str, kind: ItemKind) -> Listed {
    Listed {
        path: path.to_owned(),
        kind,
        name: path.rsplit('/').next().unwrap().to_owned(),
        plugin: None,
        category: None,
    }
}

fn in_plugin(mut i: Listed, plugin: &str, category: Option<&str>) -> Listed {
    i.plugin = Some(plugin.to_owned());
    i.category = category.map(str::to_owned);
    i
}

fn switches(pairs: &[(&str, bool)]) -> Option<BTreeMap<String, bool>> {
    Some(pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect())
}

fn r(source: &str, path: &str) -> ItemRef {
    ItemRef {
        source: source.to_owned(),
        path: path.to_owned(),
        kind: None,
        name: None,
    }
}

fn state(ix: &SourceIndex, s: &str, p: &str) -> (bool, By, bool) {
    let e = ix.get(s, p).unwrap_or_else(|| panic!("{s}/{p} is indexed"));
    (e.on, e.by, e.live)
}

#[test]
fn the_switch_rules_apply_in_order() {
    let mut m = source("market", SourceKind::PluginMarketplace, 1);
    m.items = switches(&[
        ("formatter", true),
        ("linter", false),
        ("plugins/formatter/skills/off", false),
        ("plugins/linter/skills/forced", true),
    ]);
    m.categories = switches(&[("design", true)]);
    let mut repo = source("repo", SourceKind::GitRepo, 2);
    repo.categories = switches(&[("docs", false)]);
    repo.items = switches(&[("skills/kept", true)]);
    let lock = SourcesLock {
        sources: vec![m, repo],
        ..SourcesLock::default()
    };
    let ix = SourceIndex::build(
        &lock,
        [
            (
                "market".to_owned(),
                vec![
                    in_plugin(
                        item("formatter", ItemKind::Plugin),
                        "formatter",
                        Some("dev"),
                    ),
                    in_plugin(
                        item("plugins/formatter/skills/fmt", ItemKind::Skill),
                        "formatter",
                        Some("dev"),
                    ),
                    in_plugin(
                        item("plugins/formatter/skills/off", ItemKind::Skill),
                        "formatter",
                        Some("dev"),
                    ),
                    item("linter", ItemKind::Plugin),
                    in_plugin(
                        item("plugins/linter/skills/forced", ItemKind::Skill),
                        "linter",
                        None,
                    ),
                    item("untouched", ItemKind::Plugin),
                    in_plugin(item("design", ItemKind::Plugin), "design", Some("design")),
                ],
            ),
            (
                "repo".to_owned(),
                vec![
                    item("skills/plain", ItemKind::Skill),
                    in_plugin(item("skills/manual", ItemKind::Skill), "x", Some("docs")),
                    in_plugin(item("skills/kept", ItemKind::Skill), "x", Some("docs")),
                ],
            ),
        ],
    );
    // 3: its own switch.
    assert_eq!(state(&ix, "market", "formatter"), (true, By::Item, true));
    // 4: a part of a plugin that is on.
    assert_eq!(
        state(&ix, "market", "plugins/formatter/skills/fmt"),
        (true, By::Plugin, true)
    );
    // 3 beats 4: a part can be off inside a plugin that is on.
    assert_eq!(
        state(&ix, "market", "plugins/formatter/skills/off"),
        (false, By::Item, false)
    );
    // 2 beats 3: a part can't be on inside a plugin that is off.
    assert_eq!(
        state(&ix, "market", "plugins/linter/skills/forced"),
        (false, By::Plugin, false)
    );
    // 6: a marketplace plugin nobody turned on is off, as in Claude Code.
    assert_eq!(
        state(&ix, "market", "untouched"),
        (false, By::NotTurnedOn, false)
    );
    // 5 beats 6: a category switched on turns its plugins on.
    assert_eq!(state(&ix, "market", "design"), (true, By::Category, true));
    // 7: follows the source.
    assert_eq!(state(&ix, "repo", "skills/plain"), (true, By::Source, true));
    // 5: the category; a plugin with no listed item doesn't count.
    assert_eq!(
        state(&ix, "repo", "skills/manual"),
        (false, By::Category, false)
    );
    // 3 beats 5: a category is a tag, the item's own switch wins.
    assert_eq!(state(&ix, "repo", "skills/kept"), (true, By::Item, true));
}

#[test]
fn a_source_switched_off_turns_everything_in_it_off() {
    let mut s = source("repo", SourceKind::GitRepo, 1);
    s.enabled = false;
    s.items = switches(&[("skills/a", true)]);
    let lock = SourcesLock {
        sources: vec![s],
        ..SourcesLock::default()
    };
    let ix = SourceIndex::build(
        &lock,
        [("repo".to_owned(), vec![item("skills/a", ItemKind::Skill)])],
    );
    assert_eq!(state(&ix, "repo", "skills/a"), (false, By::Source, false));
    assert_eq!(
        ix.counts("repo"),
        Counts {
            items: 1,
            on: 0,
            live: 0
        }
    );
}

#[test]
fn a_muted_sources_items_are_listed_and_switched_but_never_live() {
    // Security review LS3: nothing from a muted source reaches an agent.
    let mut s = source("new", SourceKind::GitRepo, 1);
    s.muted = true;
    s.items = switches(&[("skills/b", false)]);
    let lock = SourcesLock {
        sources: vec![s],
        ..SourcesLock::default()
    };
    let ix = SourceIndex::build(
        &lock,
        [(
            "new".to_owned(),
            vec![
                item("skills/a", ItemKind::Skill),
                item("skills/b", ItemKind::Skill),
            ],
        )],
    );
    let a = ix.get("new", "skills/a").unwrap();
    assert!(a.on && a.muted && !a.live);
    assert!(!ix.get("new", "skills/b").unwrap().on);
    assert!(ix.live(None).is_empty());
    assert_eq!(
        ix.counts("new"),
        Counts {
            items: 2,
            on: 1,
            live: 0
        }
    );
    assert_eq!(ix.first_live(&[r("new", "skills/a")]), None);
}

fn three_sources() -> SourcesLock {
    let vault = source("vault", SourceKind::Workspace, 1);
    let mut a = source("repo-a", SourceKind::GitRepo, 2);
    // Skills from repo-b come before repo-a's; every other kind keeps the source order.
    a.rank_by_kind = Some([("skill".to_owned(), 3)].into());
    let mut b = source("repo-b", SourceKind::GitRepo, 3);
    b.rank_by_kind = Some([("skill".to_owned(), 2)].into());
    SourcesLock {
        sources: vec![b, a, vault],
        ..SourcesLock::default()
    }
}

fn three_listings() -> Vec<(String, Vec<Listed>)> {
    vec![
        (
            "repo-a".to_owned(),
            vec![
                item("skills/figma-use", ItemKind::Skill),
                item("rules/style.md", ItemKind::Rule),
            ],
        ),
        (
            "repo-b".to_owned(),
            vec![
                item("skills/figma-use", ItemKind::Skill),
                item("rules/style.md", ItemKind::Rule),
            ],
        ),
        (
            "vault".to_owned(),
            vec![
                item("03-skills/figma-use", ItemKind::Skill),
                item("rules/style.md", ItemKind::Rule),
            ],
        ),
    ]
}

fn sources_of(v: Vec<&Entry>) -> Vec<String> {
    v.iter().map(|e| e.source.clone()).collect()
}

#[test]
fn the_order_is_per_kind() {
    let ix = SourceIndex::build(&three_sources(), three_listings());
    assert_eq!(
        sources_of(ix.in_order(ItemKind::Skill)),
        ["vault", "repo-b", "repo-a"]
    );
    assert_eq!(
        sources_of(ix.in_order(ItemKind::Rule)),
        ["vault", "repo-a", "repo-b"]
    );
    assert_eq!(ix.get("repo-b", "skills/figma-use").unwrap().rank, 2);
    assert_eq!(ix.get("repo-b", "rules/style.md").unwrap().rank, 3);
    let orders: Vec<u32> = ix.entries().iter().map(|e| e.order).collect();
    assert_eq!(orders, (1..=6).collect::<Vec<_>>());
}

#[test]
fn a_preference_moves_its_items_together_and_every_group_agrees() {
    let mut lock = three_sources();
    // The person prefers repo-a's skill, then the vault's.
    lock.prefer = vec![Preference {
        items: vec![
            r("repo-a", "skills/figma-use"),
            r("vault", "03-skills/figma-use"),
        ],
        note: None,
    }];
    let ix = SourceIndex::build(&lock, three_listings());
    assert_eq!(
        sources_of(ix.in_order(ItemKind::Skill)),
        ["repo-a", "vault", "repo-b"]
    );
    let all = [
        r("vault", "03-skills/figma-use"),
        r("repo-a", "skills/figma-use"),
        r("repo-b", "skills/figma-use"),
    ];
    assert_eq!(sources_of(ix.rank(&all)), ["repo-a", "vault", "repo-b"]);
    // Any part of the cluster ranks the same way the whole does.
    assert_eq!(
        sources_of(ix.rank(&[all[2].clone(), all[0].clone()])),
        ["vault", "repo-b"]
    );
    assert_eq!(
        sources_of(ix.rank(&[all[2].clone(), all[1].clone()])),
        ["repo-a", "repo-b"]
    );
    assert_eq!(
        ix.get("repo-a", "skills/figma-use").unwrap().preferred,
        Some(1)
    );
    assert_eq!(
        ix.get("repo-b", "skills/figma-use").unwrap().preferred,
        None
    );
    assert_eq!(
        ix.first_live(&all).map(|e| e.source.as_str()),
        Some("repo-a")
    );
}

#[test]
fn the_first_live_item_skips_ones_that_are_off_or_muted() {
    let mut lock = three_sources();
    lock.sources[2].items = switches(&[("03-skills/figma-use", false)]); // the vault
    lock.sources[0].muted = true; // repo-b
    let ix = SourceIndex::build(&lock, three_listings());
    let all = [
        r("vault", "03-skills/figma-use"),
        r("repo-a", "skills/figma-use"),
        r("repo-b", "skills/figma-use"),
    ];
    assert_eq!(
        ix.first_live(&all).map(|e| e.source.as_str()),
        Some("repo-a")
    );
    assert_eq!(
        sources_of(ix.live(Some(ItemKind::Skill))),
        ["repo-a"],
        "the vault's is off and repo-b is muted"
    );
}

#[test]
fn nothing_that_fails_to_line_up_is_dropped_silently() {
    let mut lock = three_sources();
    lock.sources[1].items = switches(&[("skills/renamed", false)]); // repo-a
    lock.sources[1].categories = switches(&[("ghost", false)]);
    lock.prefer = vec![Preference {
        items: vec![
            r("repo-a", "skills/gone"),
            r("vault", "03-skills/figma-use"),
        ],
        note: None,
    }];
    let mut listings = three_listings();
    listings.push(("stranger".to_owned(), vec![item("x", ItemKind::Skill)]));
    let ix = SourceIndex::build(&lock, listings);
    let notes = ix.notes.join("\n");
    for want in [
        "left out: a listing for stranger",
        "repo-a: the switch for skills/renamed matches no listed item",
        "repo-a: the switch for category ghost matches no item",
        "a preference names repo-a/skills/gone",
    ] {
        assert!(notes.contains(want), "{want}\n{notes}");
    }
    assert!(ix.get("stranger", "x").is_none());
}

#[test]
fn a_lifecycle_state_turns_an_item_off_whatever_its_switch_says() {
    let mut up = source("up", SourceKind::GitRepo, 1);
    up.items = switches(&[("skills/parked", true)]);
    let entry =
        |path: &str, state: Option<sy_model::sources::State>| sy_model::sources::LockEntry {
            item: r("up", path),
            kind: ItemKind::Skill,
            commit: Some("0123456789abcdef0123456789abcdef01234567".to_owned()),
            version: None,
            hash: format!("sha256:{}", "0".repeat(64)),
            licence: "MIT".to_owned(),
            adopted: "2026-12-01".to_owned(),
            mode: sy_model::sources::Mode::Link,
            path: None,
            combined_from: None,
            change: None,
            state,
            since: state.map(|_| "2026-12-21".to_owned()),
            archived_to: None,
            detached: None,
            held: None,
            copy_hash: None,
        };
    use sy_model::sources::State;
    let lock = SourcesLock {
        sources: vec![up],
        entries: vec![
            entry("skills/parked", Some(State::Parked)),
            entry("skills/archived", Some(State::Archived)),
            entry("skills/gone", Some(State::Deleted)),
            entry("skills/active", None),
        ],
        ..SourcesLock::default()
    };
    let listing = [
        "skills/parked",
        "skills/archived",
        "skills/gone",
        "skills/active",
    ]
    .map(|p| item(p, ItemKind::Skill))
    .to_vec();
    let ix = SourceIndex::build(&lock, [("up".to_owned(), listing)]);
    // Its own switch says on, and parking still wins (rule 0).
    assert_eq!(
        state(&ix, "up", "skills/parked"),
        (false, By::Parked, false)
    );
    assert_eq!(
        state(&ix, "up", "skills/archived"),
        (false, By::Archived, false)
    );
    assert_eq!(state(&ix, "up", "skills/gone"), (false, By::Deleted, false));
    assert_eq!(state(&ix, "up", "skills/active"), (true, By::Source, true));
}
