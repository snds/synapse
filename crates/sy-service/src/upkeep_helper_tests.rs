use super::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;

/// Stands in for the workspace's tool: notes each call, answers from files, and commits.
const TOOL_PY: &str = r#"
import json, subprocess, sys
from pathlib import Path
here = Path(__file__).resolve().parents[1]
base = here.parent
with (base / "calls.jsonl").open("a") as f:
    f.write(json.dumps(sys.argv[1:]) + "\n")
def save(row):
    with (here / "06-context/connection-log.jsonl").open("a") as f:
        f.write(json.dumps(row) + "\n")
    subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "x"], cwd=here, check=True)
do = sys.argv[1]
if do == "jobs":
    print((base / "jobs.json").read_text())
elif do == "answer":
    rows = json.loads(Path(sys.argv[2]).read_text())["answers"]
    if not rows[0]["phrases"]:
        save({"on": "2026-12-30", "id": rows[0]["id"], "did": "answer refused"})
        print(json.dumps({"answers": [], "fixed": 0, "committed": True}))
        sys.exit()
    for a in rows:
        save({"on": "2026-12-30", "id": a["id"], "did": "fixed", "by": "helper", "phrases": a["phrases"]})
    print(json.dumps({"answers": [], "fixed": len(rows), "committed": True}))
else:
    save({"on": "2026-12-31", "id": "ask-misses:03-skills/slow-sql/SKILL.md#db is slow", "did": "undone"})
    print(json.dumps({"undone": [sys.argv[2]], "why": None, "committed": True}))
"#;
/// Stands in for the approved push: replays on origin, or refuses while `refuse` is there.
const PUSH_PY: &str = r#"
import fcntl, json, subprocess, sys
from pathlib import Path
a = sys.argv[1:]
assert a[0] == "push" and a[3:5] == ["--by", "synapse"] and a[-1] == "--json", a
since, root = a[a.index("--since") + 1], a[a.index("--root") + 1]
base = Path(root).parent
with (base / "pushes").open("a") as f:
    f.write(since + "\n")
with open(Path(root) / ".git/upkeep.lock", "a") as f:
    fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
if (base / "refuse").exists():
    print(json.dumps({"ok": False, "pushed": False, "note": "a clash"}))
    sys.exit(1)
me = ["-c", "user.name=t", "-c", "user.email=t@t"]
for c in (["fetch", "-q", "origin"], [*me, "rebase", "-q", "origin/main"], ["push", "-q", "origin", "HEAD:main"]):
    subprocess.run(["git", *c], cwd=root, check=True)
print(json.dumps({"ok": True, "pushed": True, "note": "sent"}))
"#;
const ID: &str = "ask-misses:03-skills/slow-sql/SKILL.md#db is slow";
const BARE: &str = r#"{"type":"system","subtype":"init","tools":[],"mcp_servers":[]}"#;

struct Fix {
    d: tempfile::TempDir,
    at: Places,
    root: PathBuf,
}

fn now() -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339("2026-12-30T03:40:00-08:00").unwrap()
}

fn put(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn sh(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn fix() -> Fix {
    let d = tempfile::tempdir().unwrap();
    let h = fs::canonicalize(d.path()).unwrap();
    let at = Places {
        data: h.join("data"),
        base: h.join("base"),
    };
    let root = h.join("ws");
    let list = r#"{"steps":[{"id":"connections","runs":[{"tool":"connection-trace.py"}]}]}"#;
    let steps = "02-shared-references/upkeep-steps.json";
    put(&root.join(steps), list);
    put(&at.current().join(steps), list);
    put(&at.current().join(upkeep_run::TOOL), PUSH_PY);
    put(&root.join(TOOL), TOOL_PY);
    put(
        &root.join(TOOL).with_extension("tool.json"),
        r#"{"run":{"jobs":{},"answer":{},"undo":{}}}"#,
    );
    put(&root.join(LOG), "");
    let jobs = json!({"asks": "x", "jobs": [{"id": ID, "skill": "slow-sql"}]});
    put(&h.join("jobs.json"), &jobs.to_string());
    sh(&h, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    sh(&root, &["init", "-q", "-b", "main"]);
    sh(&root, &["add", "-A"]);
    sh(&root, &["commit", "-qm", "start"]);
    sh(&root, &["remote", "add", "origin", "../origin.git"]);
    sh(&root, &["push", "-q", "origin", "main"]);
    Fix { d, at, root }
}

impl Fix {
    fn home(&self) -> PathBuf {
        fs::canonicalize(self.d.path()).unwrap()
    }

    /// A Claude Code that notes what it got, then prints these lines.
    fn claude(&self, lines: &[String]) -> PathBuf {
        let h = self.home();
        put(&h.join("says"), &(lines.join("\n") + "\n"));
        let p = h.join("claude");
        let h = h.display();
        put(
            &p,
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > {h}/args\nls -A > {h}/folder\ncat > {h}/sent\ncat {h}/says\n"
            ),
        );
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.home().join(name)).unwrap_or_default()
    }

    fn unsent(&self) -> String {
        sh(&self.root, &["fetch", "-q", "origin"]);
        sh(&self.root, &["rev-list", "--count", "origin/main..HEAD"])
    }
}

fn reply(text: &str) -> Vec<String> {
    let result = json!({"type": "result", "is_error": false, "result": text});
    vec![BARE.into(), result.to_string()]
}

fn good() -> Vec<String> {
    let a = json!({"note": "hi", "answers": [{"id": ID, "phrases": ["slow query"]}]});
    reply(&format!("```json\n{a}\n```"))
}

#[test]
fn it_asks_with_nothing_but_the_questions_and_sends_what_lands() {
    let f = fix();
    let claude = f.claude(&good());
    assert_eq!(run(&f.at, &f.root, Some(&claude), now()), Ok(Some(1)));
    let sent: Value = serde_json::from_str(&f.read("sent")).unwrap();
    assert_eq!(
        sent,
        serde_json::from_str::<Value>(&f.read("jobs.json")).unwrap()
    );
    assert_eq!(f.read("folder"), "", "an empty folder");
    let args = f.read("args");
    assert!(args.contains("--tools\n\n"), "no tools: {args}");
    for a in ["--strict-mcp-config", "--restricted", "--safe-mode"] {
        assert!(args.contains(a), "{a}");
    }
    let saved = read_json(&f.at.data.join("connection-answers.json"));
    assert_eq!(saved.as_object().unwrap().len(), 1, "only the answers");
    assert_eq!(f.unsent(), "0");
    let v = view(&f.at, &f.root, true, None).unwrap();
    assert_eq!(v.added[0].skill, "slow-sql");
    assert_eq!(v.added[0].phrases, ["slow query"]);

    undo(&f.at, &f.root, "slow-sql", now()).unwrap();
    assert_eq!(view(&f.at, &f.root, true, None).unwrap().added, []);
    assert_eq!(f.unsent(), "0");
    assert!(
        undo(&f.at, &f.root, "slow-sql", now()).is_err(),
        "nothing left there"
    );
    assert!(undo(&f.at, &f.root, "--root", now()).is_err());
}

#[test]
fn a_helper_that_has_a_tool_is_stopped() {
    let f = fix();
    for init in [
        r#"{"type":"system","subtype":"init","tools":["Bash"],"mcp_servers":[]}"#,
        r#"{"type":"system","subtype":"init","tools":[],"mcp_servers":[{"name":"x"}]}"#,
        r#"{"type":"system","subtype":"init"}"#,
        "{}",
    ] {
        let mut says = good();
        says[0] = init.into();
        let claude = f.claude(&says);
        assert_eq!(run(&f.at, &f.root, Some(&claude), now()), Err(Fail::Armed));
    }
    assert!(!f.read("calls.jsonl").contains("answer"));
}

#[test]
fn it_starts_nothing_without_a_question_or_an_approved_step() {
    let f = fix();
    let claude = f.claude(&good());
    put(&f.home().join("jobs.json"), r#"{"jobs":[]}"#);
    assert_eq!(run(&f.at, &f.root, Some(&claude), now()), Ok(Some(0)));
    assert!(!f.home().join("args").exists());

    fs::remove_file(f.home().join("calls.jsonl")).unwrap();
    put(
        &f.at
            .current()
            .join("02-shared-references/upkeep-steps.json"),
        r#"{"steps":[]}"#,
    );
    assert!(run(&f.at, &f.root, Some(&claude), now()).is_err());
    assert!(run(&f.at, &f.root, None, now()).is_err());
    assert_eq!(
        f.read("calls.jsonl"),
        "",
        "the tool isn't run unapproved either"
    );
}

#[test]
fn it_waits_while_other_changes_or_another_run_are_there() {
    let f = fix();
    let claude = f.claude(&good());
    let held = lock(&f.at, &f.root).unwrap();
    assert!(run(&f.at, &f.root, Some(&claude), now()).is_err());
    drop(held);
    sh(&f.root, &["commit", "-q", "--allow-empty", "-m", "theirs"]);
    assert_eq!(run(&f.at, &f.root, Some(&claude), now()), Ok(None));
    // With GitHub off nothing is sent, so nothing is waited for.
    crate::upkeep_run::set_network(
        &f.at,
        crate::upkeep_run::Network {
            github: false,
            trackers: false,
        },
    )
    .unwrap();
    assert_eq!(run(&f.at, &f.root, Some(&claude), now()), Ok(Some(1)));
    assert_eq!(f.unsent(), "2");
}

#[test]
fn it_sends_even_when_github_moved_on_or_every_answer_was_refused() {
    let f = fix();
    let other = f.home().join("other");
    sh(&f.home(), &["clone", "-q", "origin.git", "other"]);
    sh(&other, &["commit", "-q", "--allow-empty", "-m", "newer"]);
    sh(&other, &["push", "-q", "origin", "main"]);
    let none = json!({"answers": [{"id": ID, "phrases": []}]});
    let claude = f.claude(&reply(&none.to_string()));
    let before = sh(&f.root, &["rev-parse", "HEAD"]);
    assert_eq!(run(&f.at, &f.root, Some(&claude), now()), Ok(Some(0)));
    assert_eq!(f.read("pushes").trim(), before);
    assert_eq!(f.unsent(), "0");
    assert_eq!(unsent(&f.at, &f.root), None);
}

#[test]
fn what_couldnt_be_sent_is_sent_again_from_the_same_commit() {
    let f = fix();
    let claude = f.claude(&good());
    let before = sh(&f.root, &["rev-parse", "HEAD"]);
    put(&f.home().join("refuse"), "");
    let why = Fail::Other("Saved here, but not on GitHub yet: a clash".into());
    assert_eq!(run(&f.at, &f.root, Some(&claude), now()), Err(why.clone()));
    // Nothing more is added meanwhile, but a person can still take it back.
    fs::remove_file(f.home().join("sent")).unwrap();
    assert_eq!(run(&f.at, &f.root, Some(&claude), now()), Err(why));
    assert!(!f.home().join("sent").exists());
    assert!(undo(&f.at, &f.root, "slow-sql", now()).is_err());
    assert_eq!(f.unsent(), "2");
    fs::remove_file(f.home().join("refuse")).unwrap();
    send(&f.at, &f.root, now()).unwrap();
    assert_eq!(f.unsent(), "0");
    let asked = f.read("pushes");
    assert!(asked.lines().count() == 4 && asked.lines().all(|l| l == before));
    send(&f.at, &f.root, now()).unwrap();
    assert_eq!(f.read("pushes"), asked, "nothing waits any more");
}

#[test]
fn it_waits_for_tools_that_can_send() {
    let f = fix();
    let claude = f.claude(&good());
    put(&f.at.current().join(upkeep_run::TOOL), "");
    assert!(view(&f.at, &f.root, true, None).unwrap().outdated);
    assert_eq!(
        run(&f.at, &f.root, Some(&claude), now()),
        Err(Fail::Other(OLD.into()))
    );
    assert_eq!(f.read("calls.jsonl"), "");
}

#[test]
fn an_answer_that_cant_be_read_changes_nothing() {
    let f = fix();
    let failed = json!({"type": "result", "is_error": true, "result": "Not signed in"});
    for (says, why) in [
        (reply("I can't help"), "Claude's answer couldn't be read."),
        (vec![BARE.into(), failed.to_string()], "Not signed in"),
        (vec![], "Claude gave no answer."),
    ] {
        let claude = f.claude(&says);
        assert_eq!(
            run(&f.at, &f.root, Some(&claude), now()),
            Err(Fail::Other(why.into()))
        );
    }
    let slow = f.home().join("claude");
    put(&slow, "#!/bin/sh\nexec sleep 30\n");
    let got = ask(&slow, "x", Duration::from_millis(300));
    assert_eq!(got, Err(Fail::Other("Claude took too long.".into())));
    assert_eq!(f.unsent(), "0");
}

/// Run by hand against the workspace's real tool, as `upkeep_run`'s own test is, with one question
/// open. `SY_HELPER_SAYS` is what the stand-in for Claude answers.
#[test]
#[ignore = "needs a throwaway workspace checkout with a question open"]
fn the_real_tool_takes_an_answer_and_gives_it_back() {
    let var = |k: &str| std::env::var(k).unwrap();
    let f = fix();
    let at = Places {
        data: f.home().join("real"),
        base: var("SY_UPKEEP_BASE").into(),
    };
    let root = PathBuf::from(var("SY_UPKEEP_ROOT"));
    let claude = f.claude(&reply(&var("SY_HELPER_SAYS")));
    let before = sh(&root, &["rev-parse", "HEAD^{tree}"]);
    assert_eq!(run(&at, &root, Some(&claude), now()), Ok(Some(1)));
    let v = view(&at, &root, true, None).unwrap();
    println!("{v:#?}");
    assert_eq!(
        sh(&root, &["rev-list", "--count", "origin/main..HEAD"]),
        "0"
    );
    undo(&at, &root, &v.added[0].skill, now()).unwrap();
    println!("{}", sh(&root, &["diff", "--stat", &before, "HEAD^{tree}"]));
    assert_eq!(sh(&root, &["status", "--porcelain"]), "");
}
