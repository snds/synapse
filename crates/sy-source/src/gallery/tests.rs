//! The gallery, offline: each source's answer, merging, every reason a listing stays out, and
//! what a refresh does when a source fails.

use std::sync::Mutex;

use super::*;

/// Answers by the start of the address, and remembers what was asked.
#[derive(Default)]
struct Net {
    says: Vec<(&'static str, Result<String, String>)>,
    asked: Mutex<Vec<String>>,
}

impl Http for Net {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        self.asked.lock().unwrap().push(url.to_owned());
        let hit = self.says.iter().find(|(u, _)| url.starts_with(u));
        let said = hit.map_or_else(|| Err(format!("{url} answered 404")), |(_, r)| r.clone());
        said.map(String::into_bytes)
    }
}

const SEARCH: &str = "https://api.github.com/search/";
const TREES: &str = "https://api.github.com/repos/";
const NPM: &str = "https://registry.npmjs.org/";

fn at(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().to_utc()
}

fn now() -> DateTime<Utc> {
    at("2026-12-28T04:00:00Z")
}

fn repo(name: &str, stars: u64, pushed: &str) -> String {
    format!(
        r#"{{"full_name":"{name}","stargazers_count":{stars},"created_at":"2026-01-01T00:00:00Z",
        "pushed_at":"{pushed}T00:00:00Z","description":"Does things","topics":["agent-skills"],
        "license":{{"spdx_id":"MIT"}}}}"#
    )
}

fn net(repos: &[String], tree: &str) -> Net {
    let says = vec![
        (SEARCH, Ok(format!(r#"{{"items":[{}]}}"#, repos.join(",")))),
        (TREES, Ok(tree.to_owned())),
        (NPM, Ok(r#"{"objects":[]}"#.to_owned())),
        (REGISTRY, Ok(format!(r#"{{"servers":[{SERVER}]}}"#))),
        (MARKETPLACE, Ok(r#"{"plugins":[]}"#.to_owned())),
    ];
    Net {
        says,
        ..Net::default()
    }
}

const SERVER: &str = r#"{"server":{"name":"io.github.acme/old-mcp",
    "repository":{"url":"https://github.com/acme/old-mcp"}}}"#;

const SKILL: &str = r#"{"tree":[{"path":"skills/a/SKILL.md","type":"blob"}]}"#;

fn outs(g: &Gallery) -> Vec<(String, Option<Out>)> {
    let all = g.listings(now());
    all.into_iter().map(|l| (l.id, l.out)).collect()
}

#[test]
fn a_listing_is_suggested_once_its_files_show_something_usable() {
    let n = net(&[repo("Acme/Kit", 50, "2026-12-01")], SKILL);
    let mut g = Gallery::default();
    assert!(g.stale(now()));
    assert!(g.refresh(&n, now()));
    let l = &g.listings(now())[0];
    assert_eq!((l.id.as_str(), l.name.as_str()), ("acme/kit", "Kit"));
    assert_eq!(l.out, None);
    assert_eq!(l.kinds, BTreeSet::from([Kind::Skill]));
    assert_eq!(l.licence.as_deref(), Some("MIT"));

    // Its topic says it's a skill; its files don't, and an example doesn't count.
    let none = r#"{"tree":[{"path":"examples/a/SKILL.md","type":"blob"}]}"#;
    let mut g = Gallery::default();
    g.refresh(&net(&[repo("acme/kit", 50, "2026-12-01")], none), now());
    assert_eq!(outs(&g), [("acme/kit".into(), Some(Out::NothingUsable))]);
}

#[test]
fn old_ones_and_look_alikes_stay_out() {
    let n = net(
        &[
            repo("acme/chart-kit", 40_000, "2026-12-01"),
            repo("other/chartkit", 12, "2026-12-20"),
            repo("acme/old", 900, "2023-01-01"),
            repo("acme/skills", 40_000, "2026-12-01"),
            repo("other/skills", 3, "2026-12-01"),
        ],
        SKILL,
    );
    let mut g = Gallery::default();
    g.refresh(&n, now());
    assert_eq!(
        outs(&g),
        [
            ("acme/chart-kit".into(), None),
            ("acme/skills".into(), None),
            ("acme/old".into(), Some(Out::LeftAlone)),
            (
                "other/chartkit".into(),
                Some(Out::LooksLike("acme/chart-kit".into()))
            ),
            ("other/skills".into(), None),
        ]
    );
}

#[test]
fn a_package_or_server_counts_only_from_the_repository_owner() {
    let pkg = |name: &str, who: &str| {
        serde_json::json!({ "downloads": { "weekly": 9 }, "package": { "name": name,
            "maintainers": [{ "username": who }],
            "links": { "repository": "git+https://github.com/acme/kit.git" } } })
    };
    let v = serde_json::json!({ "objects": [pkg("kit", "someone"), pkg("kit-pro", "Acme"),
        pkg("@acme/kit", "ci-bot")] });
    let got = npm(&v, "agent-skill").unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].kinds, BTreeSet::from([Kind::Skill, Kind::Package]));

    let s = |name: &str| serde_json::json!({ "name": name, "repository": { "url": "https://github.com/acme/kit" } });
    assert!(server(&s("io.github.Acme/kit")).is_some());
    assert!(server(&s("io.github.other/kit")).is_none());
    assert!(server(&s("com.example/kit")).is_none());
}

#[test]
fn a_second_refresh_within_15_minutes_asks_nobody() {
    let n = net(&[], SKILL);
    let mut g = Gallery::default();
    g.refresh(&n, now());
    let asked = n.asked.lock().unwrap().len();
    assert!(!g.refresh(&n, now() + Duration::minutes(14)));
    assert_eq!(n.asked.lock().unwrap().len(), asked);
    assert!(g.refresh(&n, now() + Duration::minutes(15)));
}

#[test]
fn a_failed_source_keeps_its_list_and_waits_as_long_as_it_says() {
    let mut g = Gallery::default();
    g.refresh(&net(&[repo("acme/kit", 50, "2026-12-01")], SKILL), now());
    let mut n = net(&[], SKILL);
    n.says[0].1 = Err(format!("{SEARCH} answered 403{WAIT}2700"));
    n.says[2].1 = Err(format!("{UNREACHED} {NPM} (timed out)"));
    let later = now() + Duration::hours(1);
    g.refresh(&n, later);
    let of = |g: &Gallery, f: From| g.sources[&f].clone();
    let git = of(&g, From::Github);
    let why = git.failed.unwrap();
    assert_eq!(
        (why.why, why.again),
        (Why::Busy, later + Duration::minutes(45))
    );
    assert_eq!(git.updated, Some(now()));
    assert_eq!(outs(&g), [("acme/kit".into(), None)]);
    assert_eq!(of(&g, From::Npm).failed.unwrap().why, Why::Unreached);

    // GitHub isn't due yet and isn't asked. npm is, and waits twice as long.
    n.asked.lock().unwrap().clear();
    let next = later + Duration::minutes(20);
    g.refresh(&n, next);
    let asked = n.asked.lock().unwrap().clone();
    assert!(!asked.iter().any(|u| u.starts_with(SEARCH)));
    let npm = of(&g, From::Npm).failed.unwrap();
    assert_eq!((npm.times, npm.again), (2, next + Duration::minutes(30)));
}

#[test]
fn a_search_finds_the_ones_left_out_too_and_works_without_github() {
    let mut g = Gallery::default();
    let old = [repo("acme/old", 900, "2023-01-01")];
    g.refresh(&net(&old, SKILL), now());
    let (hits, failed) = g.search(
        "OLD & acme",
        &net(&[repo("b/new", 1, "2026-12-01")], ""),
        now(),
    );
    assert!(failed.is_none());
    let hits: Vec<_> = hits.into_iter().map(|l| (l.id, l.out)).collect();
    assert_eq!(
        hits,
        [
            ("acme/old".into(), Some(Out::LeftAlone)),
            ("acme/old-mcp".into(), None),
            ("b/new".into(), Some(Out::Unread)),
        ]
    );
    let (hits, failed) = g.search("old", &Net::default(), now());
    assert_eq!((hits.len(), failed.is_some()), (1, true));
}

#[test]
fn the_closest_name_comes_first_however_it_is_spaced() {
    let list = [
        repo("open-webui/open-webui", 162_000, "2026-12-01"),
        repo("nexu-io/open-design", 113_000, "2026-12-01"),
        repo("thesysdev/openui", 28_000, "2026-12-01"),
        repo("openui/open-ui", 4_500, "2026-12-01"),
        repo("ui5/openui5", 3_300, "2026-12-01"),
    ];
    for typed in ["Open ui", "open-ui", "openui", "Open UI"] {
        let n = net(&list, "");
        let (hits, _) = Gallery::default().search(typed, &n, now());
        let ids: Vec<_> = hits.iter().map(|l| l.id.as_str()).collect();
        let want = [
            "thesysdev/openui",
            "openui/open-ui",
            "ui5/openui5",
            "open-webui/open-webui",
            "nexu-io/open-design",
        ];
        assert_eq!(ids[..5], want, "{typed}");
        // GitHub is asked for it as one word too, once.
        let asked = n.asked.lock().unwrap();
        let joined = asked.iter().filter(|u| u.contains("q=openui%20in%3Aname"));
        assert_eq!(joined.count(), 1, "{typed}: {asked:?}");
    }
    // A saved one is found without GitHub, and "ui" isn't found inside "build".
    let mut g = Gallery::default();
    let saved = [
        repo("thesysdev/openui", 28_000, "2026-12-01"),
        repo("acme/open-build", 9, "2026-12-01"),
    ];
    g.refresh(&net(&saved, SKILL), now());
    let (hits, _) = g.search("open ui", &Net::default(), now());
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "thesysdev/openui");
}

#[test]
fn a_stored_gallery_reads_back() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a/gallery.json");
    assert_eq!(Gallery::load(&path), Gallery::default());
    let mut g = Gallery::default();
    g.refresh(&net(&[repo("acme/kit", 50, "2026-12-01")], SKILL), now());
    g.store(&path).unwrap();
    assert_eq!(Gallery::load(&path), g);
}
