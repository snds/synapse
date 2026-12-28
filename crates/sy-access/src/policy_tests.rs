//! Item 3's tests: the policy reads and checks, the engine decides, and the property tests (A4)
//! show that across random policies and requests a wall is never crossed and anything unmatched
//! is refused.
use crate::engine::{Outcome, Request, Target, classify, decide};
use crate::policy::*;

const EXAMPLE: &str = include_str!("../../../docs/stage-4/policy.example.toml");

fn example() -> Policy {
    Policy::parse(EXAMPLE).expect("the example parses")
}

fn req(target: Target, remotes: &[&str], device: &str) -> Request {
    Request {
        target,
        remotes: remotes.iter().map(|s| (*s).to_owned()).collect(),
        device: device.into(),
        surface: Some("claude-code".into()),
        as_identity: None,
    }
}

fn repo(u: &str) -> Target {
    Target::Repo(u.into())
}

fn refused_by(d: &crate::engine::Decision) -> Option<Option<WallKind>> {
    match &d.outcome {
        Outcome::Refuse { wall, .. } => Some(*wall),
        Outcome::Release { .. } => None,
    }
}

// ---- reading and checking ----

#[test]
fn the_example_policy_is_clean() {
    assert_eq!(example().check(), vec![]);
}

#[test]
fn the_example_matches_the_schema() {
    // The parser and the JSON Schema describe the same file: the example, read by serde and
    // written back, passes the schema; and the schema's own valid example reads back the same.
    let schemas = sy_model::schema::Schemas::load().unwrap();
    let as_json = serde_json::to_value(example()).unwrap();
    schemas.validate("policy", &as_json).unwrap();
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schemas/v1/examples/policy.valid.json"
    ))
    .unwrap();
    let from_schema: Policy = serde_json::from_str(&text).unwrap();
    assert_eq!(from_schema, example());
}

#[test]
fn an_unknown_field_or_free_text_wall_is_refused_on_read() {
    let e = Policy::parse(&EXAMPLE.replace("role = \"member\"", "role = \"member\"\nshare = true"))
        .unwrap_err();
    assert!(e.contains("share"), "{e}");
    let e = Policy::parse(&EXAMPLE.replace(
        "never = \"cross-class\"",
        "never = \"personal identity in employer context\"",
    ))
    .unwrap_err();
    assert!(e.contains("never") || e.contains("variant"), "{e}");
    assert!(Policy::parse(&EXAMPLE.replace("default = \"deny\"", "default = \"allow\"")).is_err());
}

fn problems(p: &Policy) -> Vec<String> {
    p.check()
        .into_iter()
        .map(|x| format!("{:?}: {}", x.severity, x.message))
        .collect()
}

#[test]
fn the_checker_names_what_a_schema_cant() {
    let mut p = example();
    p.routes.push(Route {
        repos: Some("github.com/snds/*".into()),
        service: None,
        within: None,
        identity: "gh-personal".into(),
    });
    p.routes.push(Route {
        repos: None,
        service: Some("linear".into()),
        within: Some("repo:github.com/snds/*".into()),
        identity: "linear-personal".into(),
    });
    p.routes.push(Route {
        repos: Some("github.com/x/y".into()),
        service: None,
        within: None,
        identity: "nobody".into(),
    });
    // A service route whose identity's class the `where` repos can never be: always refused.
    p.routes.push(Route {
        repos: None,
        service: Some("jira".into()),
        within: Some("repo:github.com/snds/*".into()),
        identity: "jira-employer".into(),
    });
    p.devices[1].default = Some("gh-employer".into());
    p.thresholds.insert("ghost".into(), Thresholds::default());
    p.thresholds.get_mut("gh-employer").unwrap().presence = Some("soon".into());
    let all = problems(&p).join("\n");
    for want in [
        "routes 1 and 5 both match github.com/snds/*: two equally specific rules",
        "routes 3 and 6 both route linear in github.com/snds/*",
        "identity nobody isn't defined",
        "route 8 sends jira in github.com/snds/* to jira-employer (employer), but github.com/snds/* makes those repos personal (wall: cross-class)",
        "device personal-mbp: its default gh-employer is employer, a class the device doesn't allow (wall: off-device)",
        "thresholds.ghost: no identity ghost",
        "thresholds.gh-employer.presence: \"soon\"",
    ] {
        assert!(all.contains(want), "missing {want:?} in:\n{all}");
    }
}

#[test]
fn the_checker_warns_about_identities_nothing_can_reach() {
    let mut p = example();
    p.identities.push(Identity {
        id: "spare".into(),
        provider: "github".into(),
        class: "personal".into(),
        account: None,
        workspace: None,
        site: None,
        sign_in: vec![],
        github_app: None,
        commit: None,
    });
    p.identities.push(Identity {
        id: "other-job".into(),
        provider: "github".into(),
        class: "contract".into(),
        account: None,
        workspace: None,
        site: None,
        sign_in: vec![],
        github_app: None,
        commit: None,
    });
    let all = problems(&p).join("\n");
    assert!(
        all.contains("Warning: identity spare is unreachable"),
        "{all}"
    );
    assert!(
        all.contains("identity other-job (contract) can't be released anywhere"),
        "{all}"
    );
    assert!(
        p.check().iter().all(|x| x.severity == Severity::Warning),
        "{all}"
    );
}

#[test]
fn remotes_read_every_way_git_writes_them() {
    let r = |s: &str| match parse_remote(s) {
        Ok(Remote::Repo(r)) => r.to_string(),
        Ok(Remote::Local) => "local".into(),
        Err(_) => "error".into(),
    };
    assert_eq!(r("https://github.com/Snds/App.git"), "github.com/snds/app");
    assert_eq!(r("https://user@github.com/snds/app"), "github.com/snds/app");
    assert_eq!(r("git@github.com:snds/app.git"), "github.com/snds/app");
    assert_eq!(
        r("ssh://git@github.com:22/snds/app/"),
        "github.com/snds/app"
    );
    assert_eq!(r("gitlab.com:group/sub/proj"), "gitlab.com/group/sub/proj");
    assert_eq!(r("/srv/git/app.git"), "local");
    assert_eq!(r("../app"), "local");
    assert_eq!(r("C:\\repos\\app"), "local");
    assert_eq!(r("file:///srv/app"), "local");
    assert_eq!(r("ftp://github.com/snds/app"), "error");
    assert_eq!(r("github.com"), "error");
    assert_eq!(r("https://github.com/snds"), "error");
    assert_eq!(r("https://github.com/snds/../app"), "error");
}

#[test]
fn patterns_order_by_specificity() {
    let p = |s: &str| Pattern::parse(s).unwrap();
    assert_eq!(p("github.com/*").specificity(), 1);
    assert_eq!(p("github.com/snds/*").specificity(), 2);
    assert_eq!(p("github.com/snds/app").specificity(), 3);
    assert!(Pattern::parse("github.com/sn*/app").is_err());
    assert!(Pattern::parse("GitHub.com/*").is_err());
    assert!(Pattern::parse("*").is_err());
    assert!(p("github.com/snds/app").within(&p("github.com/snds/*")));
    assert!(p("github.com/snds/*").within(&p("github.com/*")));
    assert!(!p("github.com/*").within(&p("github.com/snds/*")));
}

#[test]
fn remotes_are_read_from_the_repo_config_including_push_urls() {
    let d = tempfile::tempdir().unwrap();
    let g = d.path().join(".git");
    std::fs::create_dir_all(&g).unwrap();
    std::fs::write(
        g.join("config"),
        "[core]\n\turl = not-a-remote\n[remote \"origin\"]\n\turl = https://github.com/snds/app.git\n\tpushurl = git@github.com:acme-employer/app.git\n[branch \"main\"]\n",
    )
    .unwrap();
    let sub = d.path().join("src/deep");
    std::fs::create_dir_all(&sub).unwrap();
    assert_eq!(
        remotes_in(&sub).unwrap(),
        vec![
            "https://github.com/snds/app.git",
            "git@github.com:acme-employer/app.git"
        ]
    );
}

// ---- deciding ----

#[test]
fn a_personal_repo_gets_the_personal_identity() {
    let d = decide(
        &example(),
        &req(
            repo("https://github.com/snds/app.git"),
            &["https://github.com/snds/app.git"],
            "personal-mbp",
        ),
    );
    assert_eq!(d.released(), Some("gh-personal"));
    let steps: Vec<&str> = d.steps.iter().map(|s| s.step).collect();
    assert_eq!(
        steps,
        ["device", "context", "classify", "rule", "walls", "release"]
    );
}

#[test]
fn any_employer_remote_makes_the_whole_repo_employer() {
    // S1: an agent adds a personal remote to an employer repo and pushes to it.
    let p = example();
    let d = decide(
        &p,
        &req(
            repo("https://github.com/snds/leak.git"),
            &[
                "https://github.com/acme-employer/app.git",
                "https://github.com/snds/leak.git",
            ],
            "work-mbp",
        ),
    );
    assert_eq!(refused_by(&d), Some(Some(WallKind::CrossClass)), "{d:?}");
    // The employer remote itself still works.
    let d = decide(
        &p,
        &req(
            repo("https://github.com/acme-employer/app.git"),
            &[
                "https://github.com/acme-employer/app.git",
                "https://github.com/snds/leak.git",
            ],
            "work-mbp",
        ),
    );
    assert_eq!(d.released(), Some("gh-employer"));
}

#[test]
fn an_employer_token_is_never_handed_out_from_a_personal_repo() {
    // S2: from a personal repo, push to an employer URL that isn't one of its remotes.
    let p = example();
    let d = decide(
        &p,
        &req(
            repo("https://github.com/acme-employer/app.git"),
            &["https://github.com/snds/app.git"],
            "work-mbp",
        ),
    );
    assert_eq!(refused_by(&d), Some(Some(WallKind::CrossClass)));
    // Not even with `sy as`.
    let mut r = req(
        repo("https://github.com/snds/app.git"),
        &["https://github.com/snds/app.git"],
        "work-mbp",
    );
    r.as_identity = Some("gh-employer".into());
    assert_eq!(
        refused_by(&decide(&p, &r)),
        Some(Some(WallKind::CrossClass))
    );
}

#[test]
fn employer_identities_stay_off_devices_without_the_class() {
    let d = decide(
        &example(),
        &req(
            repo("https://github.com/acme-employer/app.git"),
            &["https://github.com/acme-employer/app.git"],
            "personal-mbp",
        ),
    );
    assert_eq!(refused_by(&d), Some(Some(WallKind::OffDevice)));
}

#[test]
fn unmatched_unknown_and_unreadable_requests_are_refused() {
    let p = example();
    let no_rule = decide(
        &p,
        &req(
            repo("https://gitlab.com/someone/x.git"),
            &[],
            "personal-mbp",
        ),
    );
    assert_eq!(refused_by(&no_rule), Some(None));
    let unknown_device = decide(
        &p,
        &req(repo("https://github.com/snds/app.git"), &[], "laptop-9"),
    );
    assert_eq!(refused_by(&unknown_device), Some(None));
    let odd_remote = decide(
        &p,
        &req(
            repo("https://github.com/snds/app.git"),
            &["https://github.com/snds/app.git", "weird remote"],
            "personal-mbp",
        ),
    );
    assert_eq!(refused_by(&odd_remote), Some(None));
    let no_service = decide(
        &p,
        &req(
            Target::Service("slack".into()),
            &["https://github.com/snds/app.git"],
            "personal-mbp",
        ),
    );
    assert_eq!(refused_by(&no_service), Some(None));
    let no_default = decide(&p, &req(Target::Default, &[], "windows-pc"));
    assert_eq!(refused_by(&no_default), Some(None));
}

#[test]
fn a_walled_identity_needs_a_repo_its_class_claims() {
    // An unclassified repo (no route matches its remote): `sy as gh-employer` can't serve it.
    let mut r = req(
        repo("https://gitlab.com/someone/x.git"),
        &["https://gitlab.com/someone/x.git"],
        "work-mbp",
    );
    r.as_identity = Some("gh-employer".into());
    assert_eq!(
        refused_by(&decide(&example(), &r)),
        Some(Some(WallKind::CrossClass))
    );
    // The open class can, with presence, since it's an override.
    r.as_identity = Some("gh-personal".into());
    let d = decide(&example(), &r);
    assert!(
        matches!(
            d.outcome,
            Outcome::Release {
                presence: true,
                overridden: true,
                ..
            }
        ),
        "{d:?}"
    );
}

#[test]
fn services_follow_the_repo_they_are_used_in() {
    let p = example();
    let d = decide(
        &p,
        &req(
            Target::Service("linear".into()),
            &["git@github.com:snds/app.git"],
            "personal-mbp",
        ),
    );
    assert_eq!(d.released(), Some("linear-personal"));
    // Jira inside an employer repo on the Work MBP, from an allowed surface.
    let d = decide(
        &p,
        &req(
            Target::Service("jira".into()),
            &["git@github.com:acme-employer/app.git"],
            "work-mbp",
        ),
    );
    assert_eq!(d.released(), Some("jira-employer"));
    // Linear inside an employer repo: no route, refused.
    let d = decide(
        &p,
        &req(
            Target::Service("linear".into()),
            &["git@github.com:acme-employer/app.git"],
            "work-mbp",
        ),
    );
    assert_eq!(refused_by(&d), Some(None));
}

#[test]
fn surface_limits_apply_and_only_an_override_asks_for_presence() {
    let p = example();
    let mut r = req(
        repo("https://github.com/acme-employer/app.git"),
        &["https://github.com/acme-employer/app.git"],
        "work-mbp",
    );
    let d = decide(&p, &r);
    assert!(
        matches!(
            d.outcome,
            Outcome::Release {
                presence: false,
                presence_window_minutes: None,
                overridden: false,
                ..
            }
        ),
        "{d:?}"
    );
    r.surface = Some("codex".into());
    assert_eq!(refused_by(&decide(&p, &r)), Some(None));
    r.surface = None;
    assert_eq!(
        refused_by(&decide(&p, &r)),
        Some(None),
        "an unknown caller isn't an allowed surface"
    );
    r.surface = Some("claude-code@work".into());
    assert!(
        decide(&p, &r).released().is_some(),
        "an install of an allowed surface is allowed"
    );
}

#[test]
fn a_repo_two_walled_classes_claim_is_refused() {
    let mut p = example();
    p.identities.push(Identity {
        id: "gh-client".into(),
        provider: "github".into(),
        class: "contract".into(),
        account: None,
        workspace: None,
        site: None,
        sign_in: vec![],
        github_app: None,
        commit: None,
    });
    p.routes.push(Route {
        repos: Some("github.com/client-co/*".into()),
        service: None,
        within: None,
        identity: "gh-client".into(),
    });
    p.devices[0].classes.push("contract".into());
    let refs: Vec<RepoRef> = [
        "https://github.com/acme-employer/a",
        "https://github.com/client-co/b",
    ]
    .iter()
    .map(|u| match parse_remote(u).unwrap() {
        Remote::Repo(r) => r,
        Remote::Local => unreachable!(),
    })
    .collect();
    assert!(classify(&p, &refs).is_err());
    let d = decide(
        &p,
        &req(
            repo("https://github.com/client-co/b"),
            &[
                "https://github.com/acme-employer/a",
                "https://github.com/client-co/b",
            ],
            "work-mbp",
        ),
    );
    assert_eq!(refused_by(&d), Some(None));
}

// ---- property tests (A4) ----

/// A small, seeded generator: the same seed gives the same run, so a failure reproduces.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

const HOSTS: [&str; 2] = ["github.com", "gitlab.com"];
const OWNERS: [&str; 3] = ["snds", "acme-employer", "client-co"];
const NAMES: [&str; 3] = ["app", "site", "tools"];
const CLASSES: [&str; 3] = ["personal", "employer", "contract"];
const SERVICES: [&str; 2] = ["linear", "jira"];

fn random_pattern(g: &mut Rng) -> String {
    let h = g.pick(&HOSTS);
    match g.below(3) {
        0 => format!("{h}/*"),
        1 => format!("{h}/{}/*", g.pick(&OWNERS)),
        _ => format!("{h}/{}/{}", g.pick(&OWNERS), g.pick(&NAMES)),
    }
}

fn random_url(g: &mut Rng) -> String {
    let (h, o, n) = (g.pick(&HOSTS), g.pick(&OWNERS), g.pick(&NAMES));
    match g.below(4) {
        0 => format!("https://{h}/{o}/{n}.git"),
        1 => format!("git@{h}:{o}/{n}.git"),
        2 => format!("ssh://git@{h}/{o}/{n}"),
        _ => format!("https://{h}/{}/{}", o.to_uppercase(), n),
    }
}

/// A random policy. It may break the checker's rules (duplicates, wall conflicts): the engine
/// must hold the walls even for a policy that was never checked.
fn random_policy(g: &mut Rng) -> Policy {
    let identities: Vec<Identity> = (0..2 + g.below(5))
        .map(|i| Identity {
            id: format!("id-{i}"),
            provider: "github".into(),
            class: (*g.pick(&CLASSES)).into(),
            account: None,
            workspace: None,
            site: None,
            sign_in: vec![],
            github_app: None,
            commit: None,
        })
        .collect();
    let ids: Vec<String> = identities.iter().map(|i| i.id.clone()).collect();
    let mut routes = vec![];
    for _ in 0..g.below(8) {
        let identity = g.pick(&ids).clone();
        if g.chance(60) {
            routes.push(Route {
                repos: Some(random_pattern(g)),
                service: None,
                within: None,
                identity,
            });
        } else {
            let within = g.chance(70).then(|| format!("repo:{}", random_pattern(g)));
            routes.push(Route {
                repos: None,
                service: Some((*g.pick(&SERVICES)).into()),
                within,
                identity,
            });
        }
    }
    let devices = (0..1 + g.below(3))
        .map(|i| {
            let mut classes: Vec<String> = CLASSES
                .iter()
                .filter(|_| g.chance(60))
                .map(|c| (*c).into())
                .collect();
            if classes.is_empty() {
                classes.push("personal".into());
            }
            Device {
                id: format!("dev-{i}"),
                os: Os::Macos,
                hostnames: vec![],
                classes,
                role: Role::Admin,
                default: g.chance(50).then(|| g.pick(&ids).clone()),
            }
        })
        .collect();
    let mut thresholds = std::collections::BTreeMap::new();
    if g.chance(30) {
        thresholds.insert(
            g.pick(&ids).clone(),
            Thresholds {
                surfaces: Some(vec!["claude-code".into()]),
                presence: Some((*g.pick(&["always", "never", "8h"])).into()),
                ..Thresholds::default()
            },
        );
    }
    Policy {
        schema: 1,
        fleet: Fleet {
            name: "f".into(),
            default: Unmatched::Deny,
        },
        devices,
        identities,
        routes,
        walls: vec![],
        thresholds,
    }
}

fn random_request(g: &mut Rng, p: &Policy) -> Request {
    let remotes: Vec<String> = (0..g.below(4)).map(|_| random_url(g)).collect();
    let target = match g.below(4) {
        0 | 1 => Target::Repo(if !remotes.is_empty() && g.chance(70) {
            g.pick(&remotes).clone()
        } else {
            random_url(g)
        }),
        2 => Target::Service((*g.pick(&SERVICES)).into()),
        _ => Target::Default,
    };
    let device = if g.chance(95) {
        g.pick(&p.devices).id.clone()
    } else {
        "unknown".into()
    };
    let as_identity = g.chance(15).then(|| {
        if g.chance(90) {
            g.pick(&p.identities).id.clone()
        } else {
            "ghost".into()
        }
    });
    let surface = g
        .chance(80)
        .then(|| (*g.pick(&["claude-code", "cursor", "claude-code@work"])).into());
    Request {
        target,
        remotes,
        device,
        surface,
        as_identity,
    }
}

/// The classes of the top routes for one URL, worked out here independently of the engine:
/// every route that matches, keeping all of those at the highest specificity.
fn class_of(p: &Policy, url: &str) -> Vec<String> {
    let Ok(Remote::Repo(r)) = parse_remote(url) else {
        return vec![];
    };
    let hits: Vec<(u8, &str)> = p
        .routes
        .iter()
        .filter_map(|route| {
            let pat = Pattern::parse(route.repos.as_deref()?).ok()?;
            pat.matches(&r)
                .then(|| (pat.specificity(), route.identity.as_str()))
        })
        .collect();
    let top = hits.iter().map(|h| h.0).max();
    hits.iter()
        .filter(|h| Some(h.0) == top)
        .filter_map(|h| p.identity(h.1).map(|i| i.class.clone()))
        .collect()
}

#[test]
fn property_a_wall_is_never_crossed_and_unmatched_is_refused() {
    let mut g = Rng(0x5eed_a4a4_0001);
    let (mut released, mut refused) = (0, 0);
    for case in 0..30_000 {
        let p = random_policy(&mut g);
        let r = random_request(&mut g, &p);
        let d = decide(&p, &r);
        let ctx = |d: &crate::engine::Decision| {
            format!("case {case}\npolicy {p:#?}\nrequest {r:#?}\ndecision {d:#?}")
        };
        let Some(id) = d.released() else {
            refused += 1;
            continue;
        };
        released += 1;
        let i = p
            .identity(id)
            .unwrap_or_else(|| panic!("released an undefined identity\n{}", ctx(&d)));
        let dev = p
            .device(&r.device)
            .unwrap_or_else(|| panic!("released on an unknown device\n{}", ctx(&d)));
        // Off-device: the identity's class is one the device allows.
        assert!(dev.classes.contains(&i.class), "off-device\n{}", ctx(&d));
        // Cross-class: every remote's class (and, outside a repo, the target's) is the identity's,
        // or the open class when the identity is in it; a walled identity needs its class to claim the repo.
        let context: Vec<&String> = if r.remotes.is_empty() {
            match &r.target {
                Target::Repo(u) => vec![u],
                _ => vec![],
            }
        } else {
            r.remotes.iter().collect()
        };
        let classes: Vec<String> = context.iter().flat_map(|u| class_of(&p, u)).collect();
        if i.class == OPEN_CLASS {
            assert!(
                classes.iter().all(|c| c == OPEN_CLASS),
                "personal identity in a walled repo\n{}",
                ctx(&d)
            );
        } else if r.target != Target::Default || !r.remotes.is_empty() {
            assert!(
                classes.contains(&i.class),
                "a walled identity for a repo its class doesn't claim\n{}",
                ctx(&d)
            );
            assert!(
                classes.iter().all(|c| *c == i.class || c == OPEN_CLASS),
                "cross-class\n{}",
                ctx(&d)
            );
        }
        // Matched: an override names it, or a route or device default does.
        if r.as_identity.is_none() {
            let routed = match &r.target {
                Target::Repo(u) => !class_of(&p, u).is_empty(),
                Target::Service(s) => p
                    .routes
                    .iter()
                    .any(|x| x.service.as_deref() == Some(s) && x.identity == id),
                Target::Default => dev.default.as_deref() == Some(id),
            };
            assert!(routed, "released without a rule\n{}", ctx(&d));
        } else {
            assert_eq!(
                r.as_identity.as_deref(),
                Some(id),
                "an override released a different identity\n{}",
                ctx(&d)
            );
            assert!(
                matches!(d.outcome, Outcome::Release { presence: true, .. }),
                "an override without presence\n{}",
                ctx(&d)
            );
        }
        // Surfaces: a limited identity is only released to an allowed caller.
        if let Some(allowed) = &p.thresholds_for(id).surfaces {
            let s = r.surface.as_deref().unwrap_or("");
            let base = s.split('@').next().unwrap_or("");
            assert!(
                allowed.iter().any(|a| a == s || a == base),
                "surface limit ignored\n{}",
                ctx(&d)
            );
        }
    }
    // The generator must exercise both answers, or the property says nothing.
    assert!(
        released > 2_000 && refused > 2_000,
        "released {released}, refused {refused}"
    );
}

#[test]
fn property_decisions_ignore_remote_order_and_repeats() {
    let mut g = Rng(0x5eed_a4a4_0002);
    for _ in 0..10_000 {
        let p = random_policy(&mut g);
        let r = random_request(&mut g, &p);
        let mut shuffled = r.clone();
        shuffled.remotes.reverse();
        if let Some(first) = r.remotes.first() {
            shuffled.remotes.push(first.clone());
        }
        assert_eq!(
            decide(&p, &r).outcome,
            decide(&p, &shuffled).outcome,
            "{p:#?}\n{r:#?}"
        );
    }
}

#[test]
fn property_a_clean_policy_never_hits_a_tie() {
    // Whatever the checker passes, the engine never refuses for two equally specific rules on a
    // single-remote repo: ties are caught at save time, not request time.
    let mut g = Rng(0x5eed_a4a4_0003);
    let mut clean = 0;
    for _ in 0..20_000 {
        let p = random_policy(&mut g);
        if p.check().iter().any(|x| x.severity == Severity::Error) {
            continue;
        }
        clean += 1;
        let mut r = random_request(&mut g, &p);
        r.remotes.truncate(1);
        if let Outcome::Refuse { reason, .. } = decide(&p, &r).outcome {
            assert!(
                !reason.contains("equally specific"),
                "{p:#?}\n{r:#?}\n{reason}"
            );
        }
    }
    assert!(clean > 500, "only {clean} clean policies");
}
