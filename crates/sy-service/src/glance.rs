//! A glance at the workspace for another app (tray design G13, D3): when Warpcore is here too,
//! its phone app is the one phone app, and its Workspace section shows this. Counts and words
//! only: no proposal titles, file names or paths ever leave in it (G11), so it is the same for a
//! personal or a work workspace. Locked, it says only that. Each row carries the `sy-app://` link
//! (D107) that opens it here, on a computer with this app.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::status::Level;

/// What the glance is made from, read from the service by [`gather`].
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// The checks' level; `None` until the first run.
    pub level: Option<Level>,
    /// The checks failing that are yours, as Checks lists them: its head and the sidebar say the same.
    pub failing: usize,
    /// The problems in those checks, and how many are critical or high.
    pub problems: usize,
    pub serious: usize,
    /// The proposals waiting for review.
    pub waiting: Waiting,
    /// When the Linear sign-in runs out, in seconds since 1970, when signed in.
    pub linear_ends: Option<i64>,
    /// What upkeep did on its own today.
    pub handled: usize,
    /// The devices this workspace syncs with: (name, is a phone, is this one).
    pub devices: Vec<(String, bool, bool)>,
    /// The workspace's folder name.
    pub workspace: String,
}

/// The proposals waiting for review, grouped as their pages show them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Waiting {
    /// Fixes, and the files they change: what Checks › Fixes lists.
    pub fixes: usize,
    pub files: usize,
    /// How many changes wait for each harness: what Harnesses › Review lists, harness by harness.
    pub harnesses: Vec<usize>,
}

impl Waiting {
    pub fn harness_changes(&self) -> usize {
        self.harnesses.iter().sum()
    }
}

/// A week, in seconds: how far ahead a sign-in that runs out is shown (as the tray, G5).
const WARN_S: i64 = 7 * 24 * 60 * 60;

/// Where harness changes are reviewed.
pub const HARNESS_REVIEW: &str = "sy-app://harnesses?tab=review";

/// `1 file`, `4 files`.
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The checks that are failing, as Checks lists them. Only when something in them is serious.
fn checks_row(f: &Facts) -> Option<Value> {
    (f.serious > 0).then(|| {
        let needs = if f.failing == 1 { "needs" } else { "need" };
        json!({"tone": "urgent", "kind": "checks", "count": f.failing,
            "title": format!("{} {needs} a fix", count(f.failing, "check", "checks")),
            "detail": format!("{}, {} critical or high", count(f.problems, "problem", "problems"), f.serious),
            "link": "sy-app://health"})
    })
}

fn fixes_row(w: &Waiting) -> Option<Value> {
    (w.fixes > 0).then(|| {
        let change = if w.fixes == 1 {
            "It changes"
        } else {
            "They change"
        };
        json!({"tone": "review", "kind": "proposals", "count": w.fixes,
            "title": format!("{} to review", count(w.fixes, "fix", "fixes")),
            "detail": format!("{change} {}", count(w.files, "file", "files")),
            "link": "sy-app://health?tab=fixes"})
    })
}

/// Harness changes, said by harness. Two changes to one harness are each drafted from the same
/// file, and approving one sets the other aside (`conform::supersede`): a choice, not a list to do.
fn harness_row(w: &Waiting) -> Option<Value> {
    let (title, detail) = match w.harnesses[..] {
        [] => return None,
        [1] => (
            "1 harness has a change to review".to_owned(),
            "Nothing changes until you approve".to_owned(),
        ),
        [n] => (
            format!("1 harness has {n} changes to choose from"),
            "They change the same file, so approve one at most".to_owned(),
        ),
        _ => (
            format!("{} harnesses have changes to review", w.harnesses.len()),
            format!("{} changes in all", w.harness_changes()),
        ),
    };
    Some(
        json!({"tone": "review", "kind": "harness", "count": w.harness_changes(),
        "title": title, "detail": detail, "link": HARNESS_REVIEW}),
    )
}

/// The glance, as of `now` (seconds since 1970). The worst row sets `dot`: `urgent` runs out or
/// breaks something soon, `review` waits for you.
pub fn shape(f: &Facts, now: i64) -> Value {
    let app = crate::notices::app_name();
    if f.level == Some(Level::Locked) {
        return json!({"app": app, "workspace": f.workspace, "locked": true,
            "state": {"dot": null, "words": "Locked"}, "for_you": [], "handled": 0, "devices": []});
    }
    let mut rows = Vec::new();
    if let Some(at) = f.linear_ends.filter(|at| at - now <= WARN_S) {
        let ended = at <= now;
        rows.push(json!({"tone": "urgent", "kind": "signin", "service": "Linear", "ends_at": at, "ended": ended,
            "title": if ended { "Linear signed out".to_owned() } else { "Linear sign-in ends soon".to_owned() },
            "detail": if ended { "Agents can't use it until you reconnect" } else { "Agents can't use it after that" },
            "link": "sy-app://settings?section=access"}));
    }
    rows.extend(checks_row(f));
    rows.extend(fixes_row(&f.waiting));
    rows.extend(harness_row(&f.waiting));
    let dot = if rows.iter().any(|r| r["tone"] == "urgent") {
        Some("urgent")
    } else if rows.is_empty() {
        None
    } else {
        Some("review")
    };
    let words = match (f.level, dot) {
        (None, _) => "Checking…",
        (Some(Level::Unreachable), _) => "Can't read the workspace",
        (_, Some("urgent")) => "Needs a fix",
        (_, Some(_)) => "For you",
        _ => "All good",
    };
    let devices: Vec<Value> = f
        .devices
        .iter()
        .map(|(name, phone, this)| json!({"name": name, "phone": phone, "this": this}))
        .collect();
    json!({"app": app, "workspace": f.workspace, "locked": false,
        "state": {"dot": dot, "words": words}, "for_you": rows, "handled": f.handled, "devices": devices})
}

/// The proposals waiting for review in `store`.
pub fn waiting(store: Option<&sy_write::store::Store>) -> Waiting {
    let (mut fixes, mut files) = (0, BTreeSet::new());
    let mut harnesses: BTreeMap<String, usize> = BTreeMap::new();
    for p in store.and_then(|s| s.list().ok()).unwrap_or_default() {
        if p.state != sy_write::store::State::Proposed {
            continue;
        }
        let mut paths = p.changes.into_iter().map(|c| c.path);
        if sy_harness::propose::is_harness_change(&p.title) {
            // One harness is one file (`harnesses/<id>.json`).
            *harnesses
                .entry(paths.next().unwrap_or_default())
                .or_default() += 1;
        } else {
            fixes += 1;
            files.extend(paths);
        }
    }
    Waiting {
        fixes,
        files: files.len(),
        harnesses: harnesses.into_values().collect(),
    }
}

/// The checks failing that are yours, their problems, and how many are critical or high, from the
/// latest run. Nothing until there is one.
fn failing(shared: &crate::api::Shared) -> (usize, usize, usize) {
    let Some(report) = shared.checks.lock().ok().and_then(|c| c.clone()) else {
        return (0, 0, 0);
    };
    let files = shared
        .store
        .as_ref()
        .map(crate::conform::waiting_files)
        .unwrap_or_default();
    let blind = crate::agentfix::estimate(shared, &report, None, None)
        .map(|e| e.left_out.into_iter().map(|l| (l.path, l.check)).collect())
        .unwrap_or_default();
    let left = shared
        .index
        .lock()
        .map(|ix| crate::left::here(&ix.root().display().to_string()))
        .unwrap_or_default();
    let issues = without_left(crate::api::all_issues(shared, report.issues), &left);
    rows(&issues, &files, &blind)
}

/// The issues still on Checks' list: those the person left for later are out until their day. Each
/// is named as the app names it (`withIds`, app/src/lib/engine.ts).
fn without_left(
    issues: Vec<sy_check::Issue>,
    left: &crate::left::Left,
) -> Vec<sy_check::Issue> {
    let mut seen = BTreeMap::<String, usize>::new();
    issues
        .into_iter()
        .filter(|i| {
            let base = format!("{}:{}", i.check, i.nodes.first().map_or("", String::as_str));
            let n = seen.entry(base.clone()).or_default();
            let id = if *n == 0 {
                base
            } else {
                format!("{base}:{n}")
            };
            *n += 1;
            !left.contains_key(&id)
        })
        .collect()
}

/// Checks' failing rows as its page groups them (`remedyOf`, app/src/lib/remedy.ts): one for each
/// check and what fixes it. Upkeep and the migration aren't yours, so they aren't counted.
fn rows(
    issues: &[sy_check::Issue],
    waiting: &BTreeSet<String>,
    blind: &BTreeSet<(String, String)>,
) -> (usize, usize, usize) {
    let mut rows = BTreeSet::new();
    let (mut problems, mut serious) = (0, 0);
    for i in issues {
        let check = i.check.as_str();
        if i.is_pending() || crate::upkeep::is_upkeep(check) {
            continue;
        }
        let all = |test: &dyn Fn(&String) -> bool| !i.nodes.is_empty() && i.nodes.iter().all(test);
        let remedy = if all(&|n| waiting.contains(n)) {
            "waiting"
        } else if i.fix_kind == "mechanical" && sy_check::fixes::FIXABLE.contains(&check) {
            "automatic"
        } else if i.fix_kind == "edit"
            && !crate::agentfix::NOT_FOR_AGENTS
                .iter()
                .any(|(c, _)| *c == check)
            && !all(&|n| blind.contains(&(n.clone(), i.check.clone())))
        {
            "agent"
        } else {
            "decision"
        };
        rows.insert((check, remedy));
        problems += 1;
        serious += usize::from(i.severity <= sy_check::Severity::High);
    }
    (rows.len(), problems, serious)
}

/// Reads the facts from the running service. Anything that can't be read counts as nothing.
pub fn gather(shared: &crate::api::Shared) -> Facts {
    let locked = shared.lock.lock().map(|l| l.locked()).unwrap_or(true);
    let workspace = shared
        .index
        .lock()
        .ok()
        .and_then(|ix| {
            ix.root()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .unwrap_or_default();
    if locked {
        return Facts {
            level: Some(Level::Locked),
            workspace,
            ..Facts::default()
        };
    }
    let status = shared.status.lock().ok().and_then(|s| s.clone());
    let (failing, problems, serious) = failing(shared);
    let linear_ends = crate::linear_route::beside()
        .and_then(|run| crate::linear_route::forward("signin", &json!({}), &run))
        .ok()
        .filter(|v| v["signed_in"] == true)
        .and_then(|v| v["expires_at"].as_i64());
    let handled = crate::settings::data_dir()
        .map_or(0, |d| crate::handled::today(&d, chrono::Local::now()).count);
    Facts {
        level: status.map(|s| s.level),
        failing,
        problems,
        serious,
        waiting: waiting(shared.store.as_ref()),
        linear_ends,
        handled,
        devices: crate::pairing::device_names(),
        workspace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn fixes(n: usize) -> Waiting {
        Waiting {
            fixes: n,
            files: n,
            harnesses: vec![],
        }
    }

    #[test]
    fn all_good_when_nothing_waits() {
        let f = Facts {
            level: Some(Level::Good),
            workspace: "brain".into(),
            ..Facts::default()
        };
        let v = shape(&f, NOW);
        assert_eq!(v["state"]["words"], "All good");
        assert_eq!(v["state"]["dot"], Value::Null);
        assert_eq!(v["for_you"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn a_sign_in_running_out_outranks_fixes_to_review() {
        let f = Facts {
            level: Some(Level::Warnings),
            waiting: fixes(2),
            linear_ends: Some(NOW + 3600),
            ..Facts::default()
        };
        let v = shape(&f, NOW);
        assert_eq!(v["state"]["dot"], "urgent");
        assert_eq!(v["state"]["words"], "Needs a fix");
        assert_eq!(v["for_you"][0]["kind"], "signin");
        assert_eq!(v["for_you"][1]["title"], "2 fixes to review");
        let later = Facts {
            linear_ends: Some(NOW + 30 * 86_400),
            waiting: fixes(1),
            level: Some(Level::Good),
            ..Facts::default()
        };
        let v = shape(&later, NOW);
        assert_eq!(v["state"]["dot"], "review", "a month away isn't shown");
        assert_eq!(v["for_you"][0]["title"], "1 fix to review");
    }

    #[test]
    fn each_row_names_its_group_and_links_to_the_page_that_shows_it() {
        let f = Facts {
            level: Some(Level::Critical),
            failing: 9,
            problems: 22,
            serious: 18,
            waiting: Waiting {
                fixes: 4,
                files: 7,
                harnesses: vec![4],
            },
            linear_ends: Some(NOW + 3600),
            ..Facts::default()
        };
        let v = shape(&f, NOW);
        let said: Vec<String> = v["for_you"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                ["title", "detail", "link"]
                    .map(|k| r[k].as_str().unwrap())
                    .join(" | ")
            })
            .collect();
        assert_eq!(
            said,
            [
                "Linear sign-in ends soon | Agents can't use it after that | sy-app://settings?section=access",
                "9 checks need a fix | 22 problems, 18 critical or high | sy-app://health",
                "4 fixes to review | They change 7 files | sy-app://health?tab=fixes",
                "1 harness has 4 changes to choose from | They change the same file, so approve one at most | sy-app://harnesses?tab=review",
            ]
        );
        let title = |harnesses: Vec<usize>| {
            let w = Waiting {
                harnesses,
                ..Waiting::default()
            };
            harness_row(&w).map(|r| r["title"].as_str().unwrap().to_owned())
        };
        assert_eq!(title(vec![]), None);
        assert_eq!(title(vec![1]).unwrap(), "1 harness has a change to review");
        assert_eq!(
            title(vec![2, 1]).unwrap(),
            "2 harnesses have changes to review"
        );
    }

    /// Sean, 2026-12-22: "4 fixes to review" opened a Fixes page with none, because all four were
    /// changes to one harness, which are reviewed under Harnesses.
    #[test]
    fn harness_changes_are_grouped_by_harness_and_never_counted_as_fixes() {
        let data = tempfile::tempdir().unwrap();
        let store = sy_write::store::Store::at(&data.path().join("proposals"));
        for (title, path) in [
            ("Harness review v3: adds c4", "harnesses/review.json"),
            ("⚑ Harness review v3: retires c1", "harnesses/review.json"),
            ("Harness brief v2: adds c2", "harnesses/brief.json"),
            ("Fix 1 issue in 1 file", "a.md"),
        ] {
            let p = sy_write::Proposal {
                title: title.into(),
                why: "test".into(),
                changes: vec![sy_write::Change::new(path, b"a".to_vec(), title.into())],
            };
            store.save(&p, "2026-12-22T20:00:00-08:00").unwrap();
        }
        let w = waiting(Some(&store));
        assert_eq!((w.fixes, w.files), (1, 1));
        assert_eq!(w.harnesses, [1, 2]);
    }

    #[test]
    fn failing_counts_the_rows_checks_shows() {
        use sy_check::Severity::{High, Low};
        let issue = |check: &str, severity, node: &str, fix_kind: &str| sy_check::Issue {
            check: check.into(),
            severity,
            category: "structure".into(),
            nodes: vec![node.into()],
            count: 1,
            line: None,
            summary: "s".into(),
            fix: "f".into(),
            fix_kind: fix_kind.into(),
        };
        let mut pending = issue("identity.present", High, "z.md", "edit");
        pending.summary = "Migration pending: ids".into();
        let issues = [
            issue("batons.size", High, "a.md", "edit"),
            pending,
            issue("skills.spec", High, "b.md", "edit"),
            issue("skills.spec", High, "c.md", "edit"),
            // A fix for this one waits, so Checks lists it apart from the other two.
            issue("skills.spec", Low, "d.md", "edit"),
            issue("facts.drift", Low, "e.md", "move"),
        ];
        let waiting = BTreeSet::from(["d.md".to_owned()]);
        assert_eq!(rows(&issues, &waiting, &BTreeSet::new()), (3, 4, 2));
        // One left for later isn't counted, and its row goes with its last issue.
        let left = crate::left::Left::from([("facts.drift:e.md".into(), "2027-02-01".into())]);
        let kept = without_left(issues.to_vec(), &left);
        assert_eq!(rows(&kept, &waiting, &BTreeSet::new()), (2, 3, 2));
        // None of the two an agent can check: they're a decision, still one row.
        let blind = ["b.md", "c.md"].map(|n| (n.to_owned(), "skills.spec".to_owned()));
        assert_eq!(rows(&issues, &waiting, &blind.into()), (3, 4, 2));
    }

    #[test]
    fn locked_says_only_that() {
        let f = Facts {
            level: Some(Level::Locked),
            waiting: fixes(4),
            handled: 3,
            devices: vec![("Mac".into(), false, true)],
            ..Facts::default()
        };
        let v = shape(&f, NOW);
        assert_eq!(v["locked"], true);
        assert_eq!(v["handled"], 0);
        assert_eq!(v["devices"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn no_titles_or_paths_leave() {
        let f = Facts {
            level: Some(Level::Critical),
            failing: 3,
            serious: 1,
            waiting: fixes(1),
            ..Facts::default()
        };
        let text = shape(&f, NOW).to_string();
        assert!(!text.contains(".md"), "{text}");
        assert!(text.contains("3 checks need a fix"));
    }
}
