use super::*;
use crate::nightly::Awake;
use std::fs;

/// Stands in for the workspace's tool: notes how it was called, then answers with `answer.json`.
const FAKE: &str = r#"
import json, os, sys, time
from pathlib import Path
base = Path(__file__).resolve().parents[3]
(base / "called.json").write_text(json.dumps({"args": sys.argv[1:], "cwd": os.getcwd(), "env": sorted(os.environ), "path": os.environ["PATH"]}))
print((base / "answer.json").read_text())
sys.exit(1)
"#;

struct Fix {
    _d: tempfile::TempDir,
    at: Places,
    access: PathBuf,
    root: PathBuf,
}

fn fix() -> Fix {
    let d = tempfile::tempdir().unwrap();
    let h = real(d.path());
    let at = Places {
        data: h.join("data"),
        base: h.join("base"),
    };
    let (access, root) = (h.join("access"), h.join("ws"));
    for p in [&at.data, &access, &root] {
        fs::create_dir_all(p).unwrap();
    }
    sy_access::workspaces::set(&access, &root, "personal", "direct-commit").unwrap();
    let f = Fix {
        _d: d,
        at,
        access,
        root,
    };
    put(&f.at.current().join(TOOL), FAKE);
    put(&f.at.current().join(STEPS), r#"{"steps":[]}"#);
    put(&f.root.join(STEPS), r#"{"steps":[]}"#);
    answer(&f, json!({"ok": true, "steps": []}));
    f
}

fn put(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn answer(f: &Fix, v: Value) {
    put(&f.at.base.join("answer.json"), &v.to_string());
}

fn results(f: &Fix, v: Value) {
    put(&f.at.base.join("telemetry/upkeep.json"), &v.to_string());
}

fn called(f: &Fix) -> Option<Value> {
    let p = f.at.base.join("called.json");
    let v = fs::read_to_string(&p).ok()?;
    fs::remove_file(p).unwrap();
    serde_json::from_str(&v).ok()
}

fn t(s: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(&format!("2026-12-{s}:00-08:00")).unwrap()
}

fn look(f: &Fix, when: &str) -> Vec<Result<Ran, String>> {
    let mut up = Awake::new(t(when) - chrono::Duration::minutes(4));
    tick(&f.at, &f.access, &mut up, || t(when))
}

#[test]
fn it_runs_the_approved_copy_once_a_night() {
    let f = fix();
    set(&f.at, &f.root, Some(true), None, t("28T15:00")).unwrap();
    assert!(look(&f, "29T03:29").is_empty());
    let ran = look(&f, "29T03:30");
    assert_eq!(ran[0].as_ref().unwrap().ended, Ended::Finished);
    let c = called(&f).unwrap();
    assert_eq!(
        c["args"],
        json!(["run", "--by", "synapse", "--root", f.root, "--json"])
    );
    assert_eq!(c["cwd"], json!(f.root));
    let env = c["env"].as_array().unwrap();
    assert!(
        !env.contains(&json!("CARGO_PKG_NAME")),
        "a minimal environment"
    );
    assert!(
        c["path"]
            .as_str()
            .unwrap()
            .starts_with(f.at.base.join("bin").to_str().unwrap())
    );
    assert!(look(&f, "29T05:00").is_empty(), "once a night");
}

#[test]
fn a_run_that_stood_down_or_stopped_is_tried_again() {
    let f = fix();
    set(&f.at, &f.root, Some(true), None, t("28T15:00")).unwrap();
    answer(
        &f,
        json!({"ok": true, "stood_down": "another", "steps": []}),
    );
    assert_eq!(
        look(&f, "29T03:30")[0].as_ref().unwrap().ended,
        Ended::StoodDown
    );
    answer(
        &f,
        json!({"steps": [{"step": "preflight", "ok": false, "note": "checkout is on x"}]}),
    );
    assert_eq!(
        look(&f, "29T04:30")[0].as_ref().unwrap().ended,
        Ended::Stopped("checkout is on x".into())
    );
    put(&f.at.base.join("answer.json"), "not json");
    assert!(matches!(
        look(&f, "29T05:30")[0].as_ref().unwrap().ended,
        Ended::Stopped(_)
    ));
}

#[test]
fn a_run_the_service_lost_sight_of_counts() {
    let f = fix();
    set(&f.at, &f.root, Some(true), None, t("28T15:00")).unwrap();
    results(
        &f,
        json!({"schema_version": 2, "workspaces": [{"root": f.root, "ts": 1,
            "finished": {"synapse": t("29T03:30").timestamp()}}]}),
    );
    assert!(look(&f, "29T04:45").is_empty());
    assert!(called(&f).is_none());
}

#[test]
fn the_timer_is_told_while_upkeep_is_ours_and_only_then() {
    let f = fix();
    let owner = owner_file(&f.at);
    put(
        &owner,
        r#"{"schema_version":1,"workspaces":[{"root":"/other","owner":"someone","since":5}]}"#,
    );
    let ours = || {
        read_json(&owner)["workspaces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| is_ours(r))
            .cloned()
    };
    set(&f.at, &f.root, Some(true), None, t("28T15:00")).unwrap();
    look(&f, "28T16:00");
    set(&f.at, &f.root, None, Some("04:00"), t("28T17:00")).unwrap();
    assert_eq!(
        ours().unwrap(),
        json!({"root": f.root, "owner": "synapse", "since": t("28T15:00").timestamp()}),
        "since is written once"
    );
    // Approved tools that can't run it: the timer has it again.
    fs::remove_file(f.at.current().join(STEPS)).unwrap();
    look(&f, "28T18:00");
    assert!(ours().is_none());
    put(&f.at.current().join(STEPS), "{}");
    look(&f, "28T19:00");
    assert!(ours().is_some());
    set(&f.at, &f.root, Some(false), None, t("28T20:00")).unwrap();
    assert!(ours().is_none());
    assert_eq!(read_json(&owner)["workspaces"][0]["root"], "/other");
    release_all(&f.at).unwrap();
    assert!(owner.exists(), "another owner's row stays");
}

#[test]
fn after_remove_hands_upkeep_back_a_last_look_doesnt_claim_it_again() {
    let f = fix();
    set(&f.at, &f.root, Some(true), None, t("28T15:00")).unwrap();
    assert!(owner_file(&f.at).exists());
    leave(&f.at).unwrap();
    assert!(!owner_file(&f.at).exists(), "the timer has it");
    look(&f, "28T16:00");
    assert!(!owner_file(&f.at).exists(), "and keeps it");
}

#[test]
fn a_reviewed_or_unknown_workspace_is_refused() {
    let f = fix();
    set(&f.at, &f.root, Some(true), None, t("28T15:00")).unwrap();
    sy_access::workspaces::set(&f.access, &f.root, "employer", "branch-pr-review").unwrap();
    assert!(look(&f, "29T03:30").is_empty());
    assert!(called(&f).is_none());
    assert!(!owner_file(&f.at).exists());
    assert!(run_now(f.at.clone(), &f.access, &f.root, t("29T03:30"), |_| {}).is_err());
    assert!(
        view(&f.at, &f.access, &f.at.data, &f.root, true)
            .unwrap()
            .refused
            .is_some()
    );
    sy_access::workspaces::remove(&f.access, &f.root).unwrap();
    assert!(refuse(&f.access, &f.root).is_err());
}

#[test]
fn the_network_switches_read_as_the_tool_reads_them() {
    let f = fix();
    let (on, off) = (
        Network {
            github: true,
            trackers: true,
        },
        Network {
            github: false,
            trackers: false,
        },
    );
    assert_eq!(network(&f.at), on, "no file");
    for bad in [
        "{",
        "[]",
        r#"{"network": 1}"#,
        r#"{"network": {"github": "yes"}}"#,
    ] {
        put(&network_file(&f.at), bad);
        assert_eq!(network(&f.at), off, "{bad}");
    }
    put(
        &network_file(&f.at),
        r#"{"network": {"github": false}, "kept": 1}"#,
    );
    let now = network(&f.at);
    assert_eq!((now.github, now.trackers), (false, true));
    set_network(&f.at, on).unwrap();
    assert_eq!(
        read_json(&network_file(&f.at)),
        json!({"schema_version": 1, "kept": 1, "network": {"github": true, "trackers": true}})
    );
}

#[test]
fn both_formats_of_results_are_read() {
    let f = fix();
    let row = json!({"root": f.root, "ts": 7, "notices": [{"text": "A gate failed."}]});
    results(&f, row.clone());
    let old = report(&f.at, &f.root).unwrap();
    results(
        &f,
        json!({"schema_version": 2, "workspaces": [{"root": "/other", "ts": 9}, row]}),
    );
    assert_eq!(report(&f.at, &f.root).unwrap(), old);
    assert_eq!(
        (old.at, old.notices),
        (7, vec!["A gate failed.".to_owned()])
    );
    results(&f, json!({"root": "/other", "ts": 9}));
    assert_eq!(report(&f.at, &f.root), None);
}

#[test]
fn held_steps_are_named_until_the_tools_are_updated() {
    let f = fix();
    put(
        &f.root.join(STEPS),
        r#"{"steps":[{"id":"sweep","does":"Sweeps.","network":"github","safety":"writes-workspace",
            "runs":[{"tool":"sweep.py","args":["--all"]}]}]}"#,
    );
    let ts = chrono::Utc::now().timestamp() + 60;
    let row = |ts: i64| {
        json!({"root": f.root, "ts": ts, "held": ["sweep", "probe"],
        "notices": [{"text": "New or changed upkeep steps wait for your OK: sweep, probe."}, {"text": "A gate failed."}]})
    };
    results(&f, row(ts));
    let v = view(&f.at, &f.access, &f.at.data, &f.root, true).unwrap();
    assert_eq!(v.held.len(), 2);
    assert_eq!(v.held[0].runs, ["sweep.py --all"]);
    assert_eq!(v.held[0].network.as_deref(), Some("github"));
    assert_eq!((v.held[1].does.as_ref(), v.held[1].changed), (None, false));
    assert_eq!(v.last.unwrap().notices, ["A gate failed."]);
    results(&f, row(5)); // the approved tools are newer than this run
    assert!(
        view(&f.at, &f.access, &f.at.data, &f.root, true)
            .unwrap()
            .held
            .is_empty()
    );
}

#[test]
fn only_what_is_new_is_told() {
    let f = fix();
    set(&f.at, &f.root, Some(true), None, t("28T15:00")).unwrap();
    results(
        &f,
        json!({"root": f.root, "ts": 7, "notices": [{"text": "Old."}]}),
    );
    let ran = look(&f, "29T03:30").remove(0).unwrap();
    assert!(event(&ran).is_none(), "the same words as before");
}

#[test]
fn the_backed_up_installers_are_read_from_the_table() {
    let text = r#"APP_RISK = {"plugin": "backed-up", "identity": "walls",
            "launchd": "backed-up"}
OTHER = {"x": "backed-up"}"#;
    assert_eq!(backed_up(text), ["plugin", "launchd"]);
    assert!(backed_up("").is_empty());
}

/// Run by hand against the workspace's real tool: `SY_UPKEEP_BASE` is a
/// `~/.config/snds-workspace` with approved tools in it, and `SY_UPKEEP_ROOT` a throwaway checkout.
#[test]
#[ignore = "needs a throwaway workspace checkout"]
fn the_real_tool_answers_as_expected() {
    let var = |k: &str| PathBuf::from(std::env::var_os(k).unwrap());
    let (base, root) = (var("SY_UPKEEP_BASE"), var("SY_UPKEEP_ROOT"));
    let d = tempfile::tempdir().unwrap();
    let at = Places {
        data: d.path().to_path_buf(),
        base,
    };
    sy_access::workspaces::set(d.path(), &root, "personal", "direct-commit").unwrap();
    set(&at, &root, Some(true), None, t("28T15:00")).unwrap();
    let mut up = Awake::new(t("29T03:29"));
    let ran = tick(&at, d.path(), &mut up, || t("29T03:33"));
    println!("{ran:#?}");
    let v = view(&at, d.path(), d.path(), &root, true).unwrap();
    println!("{}", serde_json::to_string_pretty(&v).unwrap());
    assert_eq!(ran[0].as_ref().unwrap().ended, Ended::Finished);
}

#[test]
fn the_helper_is_off_until_a_person_turns_it_on() {
    let f = fix();
    set(&f.at, &f.root, Some(true), None, t("28T15:00")).unwrap();
    let list = r#"{"steps":[{"id":"connections","runs":[]}]}"#;
    put(&f.at.current().join(STEPS), list);
    put(&f.root.join(STEPS), list);
    put(
        &f.root.join("09-tools/connection-trace.tool.json"),
        r#"{"run":{"jobs":{},"answer":{},"undo":{}}}"#,
    );
    let see = || view(&f.at, &f.access, &f.at.data, &f.root, true).unwrap();
    assert!(!see().helper.unwrap().on);
    assert_eq!(look(&f, "29T03:30")[0].as_ref().unwrap().helped, 0);
    assert_eq!(see().helper.unwrap().problem, None, "it wasn't started");

    // On, it goes after the run, once the approved tools can send. This folder isn't a git checkout, so it says so.
    set_helper(&f.at, &f.root, true, t("29T15:00")).unwrap();
    put(
        &f.at.current().join(TOOL),
        &format!("{FAKE}# \"--since\"\n"),
    );
    let turn = Turn::take(&f.root).unwrap();
    let claude = Some(Path::new("/nonexistent/claude"));
    let ran = run(&f.at, turn, claude, t("30T03:30")).unwrap();
    assert_eq!((ran.ended, ran.helped), (Ended::Finished, 0));
    let h = see().helper.unwrap();
    assert!(h.on && h.problem.unwrap().contains("git"));
    set_helper(&f.at, &f.root, false, t("30T15:00")).unwrap();
    let h = see().helper.unwrap();
    assert!(!h.on && h.problem.is_none());
}

#[test]
fn the_page_leaves_out_what_the_helper_answers() {
    assert!(is_for_helper(
        "Connections: 3 small question(s) for a helper agent. Run connection-trace.py jobs, then answer"
    ));
    assert!(!is_for_helper("Connections: 2 need you, first x"));
}
