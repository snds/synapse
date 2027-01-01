//! Log watching (L5.3) against fixture logs in each app's real layout and line format. No test
//! reads this machine's own logs: every root is a temporary folder.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use super::*;

/// The text planted in every prompt, reply, summary and stray field. It must never reach the hub.
const CANARY: &str = "CANARY-7f3a91";

const CLAUDE: &str = include_str!("../fixtures/logwatch/claude-code.jsonl");
const CODEX: &str = include_str!("../fixtures/logwatch/codex.jsonl");
const CURSOR: &str = include_str!("../fixtures/logwatch/cursor-workspace.json");

const CC_ID: &str = "3f8b2a10-5c4d-4e6f-8a9b-0c1d2e3f4a5b";
const CODEX_ID: &str = "0199a1b2-c3d4-7e5f-8a6b-9c0d1e2f3a4b";
const CURSOR_ID: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90";

struct World {
    _tmp: tempfile::TempDir,
    repo: PathBuf,
    roots: Roots,
    store: Store,
}

impl World {
    fn new() -> World {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("project");
        std::fs::create_dir_all(&repo).unwrap();
        let repo = PathBuf::from(crate::for_git(&std::fs::canonicalize(&repo).unwrap()));
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "a\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "seed"]);
        let roots = Roots {
            claude_code: Some(tmp.path().join("home/.claude/projects")),
            codex: Some(tmp.path().join("home/.codex/sessions")),
            cursor: Some(tmp.path().join("config/Cursor/User/workspaceStorage")),
        };
        let store = Store::at(tmp.path().join("hub"));
        World {
            _tmp: tmp,
            repo,
            roots,
            store,
        }
    }

    fn fill(&self, text: &str, id: &str) -> String {
        let cwd = self.repo.display().to_string();
        // `/work/ws` on the Mac, and `/c:/work/ws` on Windows.
        let uri = format!("/{}", cwd.replace('\\', "/").trim_start_matches('/'));
        text.replace("{{ID}}", id)
            .replace("{{CWD}}", &cwd.replace('\\', "\\\\"))
            .replace("{{CWD_URI}}", &uri)
    }

    fn claude_log(&self, id: &str) -> PathBuf {
        let dir = self.roots.claude_code.as_ref().unwrap().join(
            self.repo
                .display()
                .to_string()
                .replace(['/', '\\', ':', '.'], "-"),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(format!("{id}.jsonl"));
        std::fs::write(&f, self.fill(CLAUDE, id)).unwrap();
        f
    }

    fn codex_log(&self, id: &str) -> PathBuf {
        let dir = self.roots.codex.as_ref().unwrap().join("2026/11/16");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(format!("rollout-2026-11-16T09-57-00-{id}.jsonl"));
        std::fs::write(&f, self.fill(CODEX, id)).unwrap();
        f
    }

    fn cursor_workspace(&self, id: &str) -> PathBuf {
        let dir = self.roots.cursor.as_ref().unwrap().join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("workspace.json"), self.fill(CURSOR, id)).unwrap();
        // Cursor's chat database. The watcher reads its time, never its bytes.
        let mut db = b"SQLite format 3\0".to_vec();
        db.extend_from_slice(format!("{CANARY} composer prompt text").as_bytes());
        std::fs::write(dir.join("state.vscdb"), db).unwrap();
        dir.join("state.vscdb")
    }

    fn all(&self) {
        self.claude_log(CC_ID);
        self.codex_log(CODEX_ID);
        self.cursor_workspace(CURSOR_ID);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn age(file: &Path, secs: u64) {
    let f = std::fs::File::options().write(true).open(file).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(secs))
        .unwrap();
}

fn actions(l: &Look) -> Vec<(String, String)> {
    l.outcomes
        .iter()
        .map(|o| (o.id.clone(), o.action.clone()))
        .collect()
}

/// Every file under `dir`, read whole.
fn every_file(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            every_file(&p, out);
        } else {
            out.push((p.clone(), std::fs::read(&p).unwrap()));
        }
    }
}

fn contains(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[test]
fn a_canary_prompt_line_never_appears_in_the_hubs_state() {
    // LS8 (plan 18 T5): identity, paths and timings only; never prompts or transcripts.
    let w = World::new();
    w.all();
    // Hostile logs: the canary where a path or an id should be. Each is dropped whole.
    let dir = w.roots.claude_code.as_ref().unwrap().join("hostile");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("5a5a5a5a-0000-4000-8000-000000000001.jsonl"),
        format!("{{\"type\":\"user\",\"cwd\":\"{CANARY} not a path\",\"timestamp\":\"2026-11-16T10:00:00Z\"}}\n"),
    )
    .unwrap();
    let day = w.roots.codex.as_ref().unwrap().join("2026/11/16");
    std::fs::write(
        day.join("rollout-2026-11-16T10-00-00-x.jsonl"),
        format!(
            "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{CANARY} as an id\",\"cwd\":\"{}\"}}}}\n",
            w.repo.display().to_string().replace('\\', "\\\\")
        ),
    )
    .unwrap();

    let look = look(&w.store, &w.roots).unwrap();
    assert_eq!(
        actions(&look),
        vec![
            (format!("cc-{CC_ID}"), "begun".to_owned()),
            (format!("cursor-{CURSOR_ID}"), "begun".to_owned()),
            (format!("cx-{CODEX_ID}"), "begun".to_owned()),
        ]
    );

    // The sessions are there, as a hook would have made them…
    let r = w.store.read().unwrap();
    assert_eq!(r.sessions.len(), 3);
    for s in &r.sessions {
        assert_eq!(Path::new(&s.worktree), w.repo);
        assert_eq!(s.branch.as_deref(), Some("main"));
        assert_eq!(s.model, None);
    }

    // …and the canary is nowhere: not in the SQLite file, the settings, the ledger, the registry
    // as the app reads it, or what the look reported.
    let mut files = Vec::new();
    every_file(w.store.dir(), &mut files);
    assert!(files.iter().any(|(p, _)| p.ends_with("hub.sqlite")));
    for (p, bytes) in &files {
        assert!(!contains(bytes, CANARY), "{} holds the canary", p.display());
    }
    let ledger = crate::ledger::read(&w.store).unwrap();
    assert!(!ledger.is_empty());
    let text = serde_json::to_string(&ledger).unwrap()
        + &serde_json::to_string(&r).unwrap()
        + &serde_json::to_string(&look).unwrap()
        + &format!("{:?}", seen(&w.roots, &Settings::default(), now()));
    assert!(!text.contains(CANARY));
    let log = Command::new("git")
        .arg("--git-dir")
        .arg(crate::ledger::dir(&w.store))
        .args(["log", "--all", "-p"])
        .output()
        .unwrap();
    assert!(!contains(&log.stdout, CANARY));
}

#[test]
fn each_apps_log_gives_identity_path_and_timings() {
    let w = World::new();
    w.all();
    let at = now();
    let s = seen(&w.roots, &Settings::default(), at);
    let by = |id: &str| s.iter().find(|x| x.id == id).unwrap().clone();

    let cc = by(&format!("cc-{CC_ID}"));
    assert_eq!(cc.surface, "claude-code");
    assert_eq!(cc.dir, w.repo);
    assert_eq!(cc.started, parse_iso("2026-11-16T09:58:00Z"));
    assert!(at - cc.last <= 5);

    let cx = by(&format!("cx-{CODEX_ID}"));
    assert_eq!(cx.surface, "codex");
    assert_eq!(cx.dir, w.repo);
    assert_eq!(cx.started, parse_iso("2026-11-16T09:57:00Z"));

    let cu = by(&format!("cursor-{CURSOR_ID}"));
    assert_eq!(cu.surface, "cursor");
    assert_eq!(cu.dir, w.repo);
    assert_eq!(cu.started, None);
    assert_eq!(s.len(), 3);
}

#[test]
fn a_log_not_written_lately_is_not_a_live_session() {
    let w = World::new();
    let cc = w.claude_log(CC_ID);
    let cx = w.codex_log(CODEX_ID);
    let cu = w.cursor_workspace(CURSOR_ID);
    for f in [&cc, &cx, &cu] {
        age(f, FRESH_S + 60);
    }
    assert!(seen(&w.roots, &Settings::default(), now()).is_empty());
    assert!(look(&w.store, &w.roots).unwrap().outcomes.is_empty());
    // Nothing was made on disk for it.
    assert!(!w.store.db().exists());
}

#[test]
fn an_app_switched_off_is_not_read_and_a_damaged_setting_turns_all_off() {
    let w = World::new();
    w.all();
    let s = switch(&w.store, "codex", false).unwrap();
    assert!(!s.on("codex") && s.on("cursor"));
    assert!(switch(&w.store, "notepad", false).is_err());

    let l = look(&w.store, &w.roots).unwrap();
    assert_eq!(l.off, vec!["codex".to_owned()]);
    let ids: Vec<String> = l.outcomes.iter().map(|o| o.id.clone()).collect();
    assert_eq!(
        ids,
        vec![format!("cc-{CC_ID}"), format!("cursor-{CURSOR_ID}")]
    );
    assert!(
        w.store
            .read()
            .unwrap()
            .session(&format!("cx-{CODEX_ID}"))
            .is_none()
    );

    // On again: it's read.
    switch(&w.store, "codex", true).unwrap();
    assert!(
        look(&w.store, &w.roots)
            .unwrap()
            .outcomes
            .iter()
            .any(|o| o.id == format!("cx-{CODEX_ID}") && o.action == "begun")
    );

    // A file that doesn't read never widens what is read.
    std::fs::write(w.store.dir().join(SETTINGS), "{not json").unwrap();
    assert_eq!(settings(&w.store).off.len(), SURFACES.len());
    assert!(seen(&w.roots, &settings(&w.store), now()).is_empty());
}

#[test]
fn a_session_is_renewed_by_a_newer_log_and_an_ended_one_stays_ended() {
    let w = World::new();
    let log = w.claude_log(CC_ID);
    let id = format!("cc-{CC_ID}");
    assert_eq!(
        actions(&look(&w.store, &w.roots).unwrap()),
        vec![(id.clone(), "begun".to_owned())]
    );
    // Nothing new: unchanged.
    assert_eq!(
        actions(&look(&w.store, &w.roots).unwrap()),
        vec![(id.clone(), "unchanged".to_owned())]
    );
    // Written after the last heartbeat: renewed.
    std::thread::sleep(Duration::from_millis(1100));
    age(&log, 0);
    assert_eq!(
        actions(&look(&w.store, &w.roots).unwrap()),
        vec![(id.clone(), "renewed".to_owned())]
    );

    // Its hook ended it. The log, last written before that, doesn't bring it back.
    registry::end(&w.store, &id).unwrap();
    age(&log, 5);
    assert_eq!(
        actions(&look(&w.store, &w.roots).unwrap()),
        vec![(id.clone(), "unchanged".to_owned())]
    );
    assert!(
        w.store
            .read()
            .unwrap()
            .session(&id)
            .unwrap()
            .ended
            .is_some()
    );

    // Written after it ended (resumed): begun again.
    std::thread::sleep(Duration::from_millis(1100));
    age(&log, 0);
    assert_eq!(
        actions(&look(&w.store, &w.roots).unwrap()),
        vec![(id.clone(), "begun".to_owned())]
    );
    assert!(
        w.store
            .read()
            .unwrap()
            .session(&id)
            .unwrap()
            .ended
            .is_none()
    );
}

#[test]
fn a_hook_and_the_log_make_one_session() {
    let w = World::new();
    // The Claude Code hook registers `cc-<session_id>` (`sy sessions hook`).
    registry::begin(
        &w.store,
        &Begin {
            id: Some(format!("cc-{CC_ID}")),
            dir: w.repo.clone(),
            surface: "claude-code".to_owned(),
            agent: "claude".to_owned(),
            ..Begin::default()
        },
    )
    .unwrap();
    w.claude_log(CC_ID);
    look(&w.store, &w.roots).unwrap();
    assert_eq!(w.store.read().unwrap().sessions.len(), 1);
}

#[test]
fn a_folder_outside_git_is_skipped_and_links_are_not_followed() {
    let w = World::new();
    let plain = w._tmp.path().join("not-a-repo");
    std::fs::create_dir_all(&plain).unwrap();
    let plain = std::fs::canonicalize(plain).unwrap();
    let dir = w.roots.claude_code.as_ref().unwrap().join("p");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(format!("{CC_ID}.jsonl")),
        CLAUDE.replace("{{ID}}", CC_ID).replace(
            "{{CWD}}",
            &plain.display().to_string().replace('\\', "\\\\"),
        ),
    )
    .unwrap();
    let l = look(&w.store, &w.roots).unwrap();
    assert_eq!(l.outcomes.len(), 1);
    assert_eq!(l.outcomes[0].action, "skipped");
    assert!(!l.outcomes[0].why.as_deref().unwrap().contains(CANARY));

    #[cfg(unix)]
    {
        let w = World::new();
        let real = w._tmp.path().join("elsewhere.jsonl");
        std::fs::write(&real, w.fill(CLAUDE, CC_ID)).unwrap();
        let dir = w.roots.claude_code.as_ref().unwrap().join("p");
        std::fs::create_dir_all(&dir).unwrap();
        std::os::unix::fs::symlink(&real, dir.join(format!("{CC_ID}.jsonl"))).unwrap();
        assert!(seen(&w.roots, &Settings::default(), now()).is_empty());
    }
}

#[test]
fn only_the_head_of_a_long_log_is_read() {
    let w = World::new();
    let dir = w.roots.claude_code.as_ref().unwrap().join("p");
    std::fs::create_dir_all(&dir).unwrap();
    // The folder comes only after the head: the log is left out rather than read further.
    let mut text = String::new();
    for _ in 0..HEAD_LINES {
        text.push_str("{\"type\":\"summary\",\"summary\":\"x\"}\n");
    }
    text.push_str(&w.fill(CLAUDE, CC_ID));
    std::fs::write(dir.join(format!("{CC_ID}.jsonl")), text).unwrap();
    assert!(seen(&w.roots, &Settings::default(), now()).is_empty());
}

#[test]
fn times_and_file_uris_parse() {
    assert_eq!(parse_iso("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(
        parse_iso("2026-11-16T09:58:00.250Z"),
        parse_iso("2026-11-16T09:58:00Z")
    );
    assert_eq!(
        parse_iso("2026-11-16T10:58:00+01:00"),
        parse_iso("2026-11-16T09:58:00Z")
    );
    assert_eq!(parse_iso("2026-11-16T09:58:00Z"), Some(1_794_823_080));
    assert_eq!(parse_iso("yesterday"), None);
    assert_eq!(
        file_uri("file:///Users/me/My%20Project"),
        Some("/Users/me/My Project".to_owned())
    );
    assert_eq!(
        file_uri("file:///c%3A/Users/me/p"),
        Some("c:/Users/me/p".to_owned())
    );
    assert_eq!(file_uri("vscode-remote://ssh/x"), None);
    assert!(is_id(CC_ID) && !is_id("a b") && !is_id(""));
}
