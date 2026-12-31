//! The hand-offs against fake `op` and `bw` programs and a fake Lockdown. No real manager or
//! vault is ever touched. The kit's words are a canary: after each run, it must be only in what
//! the fake read from its input (its "vault"), never in its arguments, its environment, an error
//! or any other file.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use serde_json::{Value, json};

use super::lockdown::{Approval, DeviceAsk, Fake, Hello, NotYet, Offer};
use super::*;

/// 24 words that are the canary: distinctive, so a leak can't hide.
fn canary_words() -> Vec<String> {
    (0..24).map(|i| format!("canary{i:02}x7f3a")).collect()
}

const CANARY_LINK: &str = "https://relay.example/restore#1.canary-link-7f3a.ws";

fn answer() -> Value {
    json!({
        "words": canary_words(),
        "link": CANARY_LINK,
        "relay": "https://relay.example",
        "relay_workspace": "ws",
        "fleet": "fleet-1a2b3c4d",
    })
}

fn kit() -> KitSecret {
    KitSecret::from_answer(answer()).unwrap()
}

fn label() -> Label {
    Label::new("Synapse", "snds/workspace")
}

/// A fake manager program: records its arguments, its environment and its input in `dir`, then
/// answers as `script` says.
#[cfg(unix)]
fn fake(dir: &Path, name: &str, script: &str) -> PathBuf {
    let path = dir.join(name);
    let body = format!(
        "#!/bin/sh\n\
         echo \"$@\" >> '{d}/{name}.args'\n\
         env >> '{d}/{name}.env'\n\
         {script}\n",
        d = dir.display()
    );
    // Another program writes the file. Written here, a test starting its own program at that moment
    // would hand it our open file, and Linux won't run a file that's open for writing.
    let wrote = std::process::Command::new("sh")
        .args(["-c", "printf %s \"$2\" > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(&path)
        .arg(body)
        .status()
        .unwrap();
    assert!(wrote.success());
    path
}

fn tools(op: Option<PathBuf>, bw: Option<PathBuf>) -> Tools {
    Tools {
        op,
        bw,
        lockdown: Box::new(NotYet),
        wait: Duration::from_secs(10),
        check: Duration::from_secs(10),
    }
}

/// Every file in `dir` except the fake's vault, read whole.
fn everything_but(dir: &Path, vault: &str) -> Vec<(PathBuf, Vec<u8>)> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n != vault))
        .map(|p| {
            let b = std::fs::read(&p).unwrap();
            (p, b)
        })
        .collect()
}

fn holds(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn assert_no_canary(dir: &Path, vault: &str) {
    for (p, b) in everything_but(dir, vault) {
        for w in canary_words()
            .iter()
            .map(String::as_str)
            .chain([CANARY_LINK])
        {
            assert!(!holds(&b, w), "{} holds the kit ({w})", p.display());
        }
    }
}

#[test]
fn the_kit_reads_from_the_services_answer_and_never_prints() {
    let k = kit();
    assert_eq!(k.words().split(' ').count(), 24);
    assert_eq!(k.link(), CANARY_LINK);
    let shown = format!("{k:?}");
    assert_eq!(shown, "KitSecret(fleet-1a2b3c4d)");
    let mut short = answer();
    short["words"] = json!(["one", "two"]);
    assert!(KitSecret::from_answer(short).is_err());
    assert!(KitSecret::from_answer(json!({"link": "x"})).is_err());
}

#[test]
fn a_managers_message_that_repeats_the_kit_is_hidden() {
    let k = kit();
    assert_eq!(k.redact("vault not found"), "vault not found");
    let w = canary_words();
    for leak in [
        format!("bad item: {}", w.join(" ")),
        format!("near {} {} here", w[3], w[4]),
        format!("link {CANARY_LINK}"),
    ] {
        let shown = k.redact(&leak);
        assert!(!shown.contains("canary"), "{shown}");
    }
}

#[test]
fn programs_are_found_on_the_path_or_in_the_usual_folders() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    assert_eq!(cli::locate_in("op", None, &[]), None);
    #[cfg(unix)]
    {
        let op = fake(b.path(), "op", "exit 0");
        // Not on PATH, but in a usual folder.
        assert_eq!(
            cli::locate_in(
                "op",
                Some(a.path().as_os_str().to_owned()),
                &[b.path().to_path_buf()]
            ),
            Some(op.clone())
        );
        // A file that can't run isn't the program.
        std::fs::write(a.path().join("op"), "not a program").unwrap();
        assert_eq!(
            cli::locate_in("op", Some(a.path().as_os_str().to_owned()), &[]),
            None
        );
    }
}

#[cfg(unix)]
#[test]
fn checks_are_read_only_and_tell_the_states_apart() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let op_in = fake(p, "op", r#"echo '[{"url":"my.1password.com"}]'"#);
    let bw_locked = fake(p, "bw", r#"echo '{"status":"locked"}'"#);
    let t = tools(Some(op_in), Some(bw_locked));
    let found = detect(&t);
    let reach = |m| found.iter().find(|f| f.manager == m).unwrap().reach;
    assert_eq!(reach(Manager::OnePassword), Reach::Ready);
    assert_eq!(reach(Manager::Bitwarden), Reach::Locked);
    assert_eq!(reach(Manager::Lockdown), {
        if lockdown::LockdownChannel::installed(&NotYet) {
            Reach::Unavailable
        } else {
            Reach::Missing
        }
    });
    // Only the read-only checks ran.
    let args = std::fs::read_to_string(p.join("op.args")).unwrap();
    assert_eq!(args.trim(), "account list --format json");
    let args = std::fs::read_to_string(p.join("bw.args")).unwrap();
    assert_eq!(args.trim(), "status --nointeraction");

    let e = tempfile::tempdir().unwrap();
    let op_out = fake(e.path(), "op", "echo '[]'");
    let bw_out = fake(e.path(), "bw", r#"echo '{"status":"unauthenticated"}'"#);
    let t = tools(Some(op_out), Some(bw_out));
    let found = detect(&t);
    assert!(
        found
            .iter()
            .filter(|f| f.manager != Manager::Lockdown)
            .all(|f| f.reach == Reach::SignedOut),
        "{found:?}"
    );
    let none = tools(None, None);
    assert!(
        detect(&none)
            .iter()
            .filter(|f| f.manager != Manager::Lockdown)
            .all(|f| f.reach == Reach::Missing)
    );
}

/// The canary through 1Password: only `op`'s input holds it.
#[cfg(unix)]
#[test]
fn a_canary_kit_reaches_op_only_through_its_input() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let op = fake(
        p,
        "op",
        &format!(
            "cat > '{}/op.vault'\necho '{{\"id\":\"x\",\"fields\":[\"echo of the item\"]}}'",
            p.display()
        ),
    );
    let t = tools(Some(op), None);
    save(&t, Manager::OnePassword, &kit(), &label()).unwrap();

    let args = std::fs::read_to_string(p.join("op.args")).unwrap();
    assert_eq!(args.trim(), "item create --format json");
    let item: Value = serde_json::from_slice(&std::fs::read(p.join("op.vault")).unwrap()).unwrap();
    assert_eq!(item["category"], "SECURE_NOTE");
    assert_eq!(item["title"], "Synapse recovery kit · snds/workspace");
    let field = |id: &str| {
        item["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(field("words")["type"], "CONCEALED");
    assert_eq!(field("words")["value"], canary_words().join(" "));
    assert_eq!(field("link")["type"], "CONCEALED");
    assert_eq!(field("link")["value"], CANARY_LINK);
    assert_no_canary(p, "op.vault");
}

/// The canary through Bitwarden: `bw status`, then `bw create item` with the encoded item on its
/// input, and nowhere else.
#[cfg(unix)]
#[test]
fn a_canary_kit_reaches_bw_only_through_its_input() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let bw = fake(
        p,
        "bw",
        &format!(
            "case \"$1\" in\n\
             status) echo '{{\"status\":\"unlocked\"}}' ;;\n\
             create) cat > '{}/bw.vault' ;;\n\
             esac",
            p.display()
        ),
    );
    let t = tools(None, Some(bw));
    save(&t, Manager::Bitwarden, &kit(), &label()).unwrap();

    let args = std::fs::read_to_string(p.join("bw.args")).unwrap();
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        ["status --nointeraction", "create item --nointeraction"]
    );
    let encoded = std::fs::read(p.join("bw.vault")).unwrap();
    let item: Value = serde_json::from_slice(
        &base64::engine::general_purpose::STANDARD
            .decode(&encoded)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(item["type"], 2);
    assert_eq!(item["reprompt"], 1);
    assert_eq!(item["fields"][0]["type"], 1);
    assert_eq!(item["fields"][0]["value"], canary_words().join(" "));
    assert_eq!(item["fields"][1]["value"], CANARY_LINK);
    assert_no_canary(p, "bw.vault");
}

#[cfg(unix)]
#[test]
fn a_locked_bitwarden_is_never_given_the_kit() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let bw = fake(
        p,
        "bw",
        &format!(
            "case \"$1\" in\n\
             status) echo '{{\"status\":\"locked\"}}' ;;\n\
             create) cat > '{}/bw.vault' ;;\n\
             esac",
            p.display()
        ),
    );
    let t = tools(None, Some(bw));
    let e = save(&t, Manager::Bitwarden, &kit(), &label()).unwrap_err();
    assert_eq!(e, "Bitwarden is locked.");
    assert!(!p.join("bw.vault").exists());
    assert_no_canary(p, "none");
}

/// A manager that fails and echoes its input in its error: the error says it failed, without the
/// kit.
#[cfg(unix)]
#[test]
fn a_failing_manager_that_echoes_the_kit_doesnt_leak_it() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let op = fake(p, "op", "cat >&2\nexit 1");
    let t = tools(Some(op), None);
    let e = save(&t, Manager::OnePassword, &kit(), &label()).unwrap_err();
    assert!(e.starts_with("1Password didn't save it:"), "{e}");
    assert!(!e.contains("canary"), "{e}");
    assert_no_canary(p, "none");

    // A plain failure says what the manager said.
    let op = fake(
        p,
        "op2",
        "echo '[ERROR] no vault named Private' >&2\nexit 1",
    );
    let t = tools(Some(op), None);
    let e = save(&t, Manager::OnePassword, &kit(), &label()).unwrap_err();
    assert!(e.contains("no vault named Private"), "{e}");
}

#[cfg(unix)]
#[test]
fn a_manager_that_hangs_is_stopped() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let op = fake(p, "op", "sleep 30");
    let mut t = tools(Some(op), None);
    t.wait = Duration::from_millis(300);
    let e = save(&t, Manager::OnePassword, &kit(), &label()).unwrap_err();
    assert!(e.contains("too long"), "{e}");
}

#[test]
fn a_missing_manager_is_refused_before_anything_runs() {
    let t = tools(None, None);
    assert!(save(&t, Manager::OnePassword, &kit(), &label()).is_err());
    assert!(save(&t, Manager::Bitwarden, &kit(), &label()).is_err());
    // The real Lockdown channel isn't built yet: nothing is kept.
    assert!(save(&t, Manager::Lockdown, &kit(), &label()).is_err());
}

#[test]
fn lockdown_keeps_the_kit_once_per_workspace() {
    let mut t = tools(None, None);
    let fake = std::sync::Arc::new(Fake::ready());
    struct Shared(std::sync::Arc<Fake>);
    impl lockdown::LockdownChannel for Shared {
        fn hello(&self) -> Result<Hello, String> {
            self.0.hello()
        }
        fn installed(&self) -> bool {
            self.0.installed()
        }
        fn keep_kit(&self, k: &KitSecret, l: &Label) -> Result<(), String> {
            self.0.keep_kit(k, l)
        }
        fn approve_device(&self, a: &DeviceAsk) -> Result<Approval, String> {
            self.0.approve_device(a)
        }
    }
    t.lockdown = Box::new(Shared(fake.clone()));
    let found = detect(&t);
    assert_eq!(found[0].manager, Manager::Lockdown);
    assert_eq!(found[0].reach, Reach::Ready);
    save(&t, Manager::Lockdown, &kit(), &label()).unwrap();
    save(&t, Manager::Lockdown, &kit(), &label()).unwrap();
    let kept = fake.kept.lock().unwrap();
    assert_eq!(kept.len(), 1, "a second save replaces the first");
    assert_eq!(kept[0].1, canary_words().join(" "));
    assert_eq!(kept[0].2, CANARY_LINK);
    assert_eq!(kept[0].3, "fleet-1a2b3c4d");
}

#[test]
fn lockdown_states_come_from_its_hello() {
    let mut f = Fake::ready();
    assert_eq!(lockdown::reach(&f), Reach::Ready);
    f.hello = Ok(Hello {
        version: "1".into(),
        unlocked: false,
        offers: vec![Offer::KeepKit],
    });
    assert_eq!(lockdown::reach(&f), Reach::Locked);
    f.hello = Ok(Hello {
        version: "1".into(),
        unlocked: true,
        offers: vec![],
    });
    assert_eq!(lockdown::reach(&f), Reach::Unavailable);
    f.hello = Err("no answer".into());
    assert_eq!(lockdown::reach(&f), Reach::Unavailable, "installed");
    f.installed = false;
    assert_eq!(lockdown::reach(&f), Reach::Missing);
}

#[test]
fn lockdowns_second_approval_is_optional_but_binding() {
    let ask = DeviceAsk {
        workspace: "snds/workspace".into(),
        device: "Sean's iPhone".into(),
        kind: "phone".into(),
        phrase: "orbit lantern quiet fern".into(),
    };
    let f = Fake::ready();
    assert_eq!(lockdown::second_approval(&f, &ask), Approval::Approved);
    assert_eq!(
        f.asked.lock().unwrap().as_slice(),
        std::slice::from_ref(&ask)
    );

    let mut no = Fake::ready();
    no.answer = Ok(Approval::Refused);
    assert_eq!(lockdown::second_approval(&no, &ask), Approval::Refused);
    // Asked, but the answer never came: a no.
    no.answer = Err("timed out".into());
    assert_eq!(lockdown::second_approval(&no, &ask), Approval::Refused);
    // Not offered, or not there: not asked, and pairing goes on with its own approval.
    let mut off = Fake::ready();
    off.hello = Ok(Hello {
        version: "1".into(),
        unlocked: true,
        offers: vec![Offer::KeepKit],
    });
    assert_eq!(lockdown::second_approval(&off, &ask), Approval::NotAsked);
    assert!(off.asked.lock().unwrap().is_empty());
    assert_eq!(lockdown::second_approval(&NotYet, &ask), Approval::NotAsked);
}

#[test]
fn manager_words_match_the_services_copy_places() {
    for m in Manager::ALL {
        assert_eq!(Manager::parse(m.word()), Some(m));
    }
    // sy_hub::kit::Place's words, which `recovery_copy` takes.
    assert_eq!(
        Manager::ALL.map(Manager::word),
        ["lockdown", "one-password", "bitwarden"]
    );
    assert_eq!(Manager::parse("paper"), None);
}
