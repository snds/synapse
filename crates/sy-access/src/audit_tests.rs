//! Item 9's tests: the chain holds, and each way of hiding a decision (an edited line, a removed
//! one, a cut-off end) is caught; no secret is ever written.
use crate::audit::*;

fn d(granted: bool, target: &str) -> Decision {
    Decision {
        at: 1_793_793_600,
        kind: "credential".into(),
        caller: "/Users/x/bin/sy".into(),
        role: "helper".into(),
        surface: Some("terminal".into()),
        target: target.into(),
        granted,
        identity: granted.then(|| "gh-personal".to_owned()),
        why: if granted {
            "github.com/snds/* → gh-personal".into()
        } else {
            "gh-personal is personal, and this repo is employer".into()
        },
        wall: (!granted).then(|| "cross-class".to_owned()),
        overridden: false,
    }
}

fn three() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    append(t.path(), d(true, "https://github.com/snds/a")).unwrap();
    append(t.path(), d(false, "https://github.com/snds/leak")).unwrap();
    append(t.path(), d(true, "https://github.com/snds/b")).unwrap();
    t
}

#[test]
fn a_chain_of_decisions_verifies() {
    let t = three();
    assert_eq!(verify(t.path()), Ok(3));
    let r = recent(t.path(), 10);
    assert_eq!(r[0].outcome, "refused", "refusals first");
    assert_eq!(r.iter().map(|e| e.n).collect::<Vec<_>>(), [2, 3, 1]);
    assert_eq!(
        verify(tempfile::tempdir().unwrap().path()),
        Ok(0),
        "an empty log is fine"
    );
}

#[test]
fn an_edited_entry_is_caught() {
    let t = three();
    let p = log_path(t.path());
    let text = std::fs::read_to_string(&p)
        .unwrap()
        .replace("\"refused\"", "\"granted\"");
    std::fs::write(&p, text).unwrap();
    assert_eq!(
        verify(t.path()),
        Err("entry 2 was changed after it was written".into())
    );
}

#[test]
fn a_removed_entry_is_caught() {
    let t = three();
    let p = log_path(t.path());
    let lines: Vec<String> = std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    std::fs::write(&p, format!("{}\n{}\n", lines[0], lines[2])).unwrap();
    assert!(
        verify(t.path())
            .unwrap_err()
            .contains("entry 2 was expected")
    );
}

#[test]
fn a_log_cut_short_is_caught() {
    let t = three();
    let p = log_path(t.path());
    let lines: Vec<String> = std::fs::read_to_string(&p)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    std::fs::write(&p, format!("{}\n{}\n", lines[0], lines[1])).unwrap();
    assert_eq!(
        verify(t.path()),
        Err("the log ends at entry 2, but 3 were written (cut short)".into())
    );
    std::fs::remove_file(&p).unwrap();
    assert!(verify(t.path()).unwrap_err().contains("the log is gone"));
}

#[test]
fn appending_continues_the_chain_and_threads_dont_break_it() {
    let t = three();
    let dir = t.path().to_path_buf();
    let handles: Vec<_> = (0..8)
        .map(|i| {
            let dir = dir.clone();
            std::thread::spawn(move || {
                append(&dir, d(i % 2 == 0, "https://github.com/snds/x")).unwrap()
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(verify(&dir), Ok(11));
}
