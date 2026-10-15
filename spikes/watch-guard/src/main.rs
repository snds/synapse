//! Stage 0 spike: file watcher vs an editor (Obsidian) and its Linter.
//!
//! In a temporary folder, with a debounced watcher (notify + notify-debouncer-full, FSEvents on Mac):
//!   1. an editor-style save (truncate and write in place) is seen as an external change
//!   2. a burst of autosaves collapses to few events
//!   3. Synapse's own atomic writes (temp file + rename) are recognized by hash and ignored
//!   4. compare-and-swap: an edit that lands between Synapse's read and write aborts the write
//!   5. quiet period: Synapse won't write a file changed externally a moment ago
//!   6. Synapse's generated text is a fixed point of the vault's three enabled Linter rules
//!
//! Usage: watch-guard

use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, new_debouncer};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime};

const DEBOUNCE: Duration = Duration::from_millis(200);
const SETTLE: Duration = Duration::from_millis(900);
const QUIET: Duration = Duration::from_secs(3);

fn hash(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Synapse's writer: temp file in the same folder (dot-prefixed, so editors ignore it) + rename.
/// Records the hash it wrote so the watcher can recognize the echo.
fn atomic_write(path: &Path, bytes: &[u8], own: &mut HashMap<PathBuf, [u8; 32]>) {
    let tmp = path.with_file_name(format!(".{}.sy-tmp", path.file_name().unwrap().to_string_lossy()));
    fs::write(&tmp, bytes).unwrap();
    own.insert(path.to_path_buf(), hash(bytes));
    fs::rename(&tmp, path).unwrap();
}

/// Compare-and-swap: write only if the file still has the hash we read.
fn write_if_unchanged(path: &Path, expected: [u8; 32], bytes: &[u8], own: &mut HashMap<PathBuf, [u8; 32]>) -> bool {
    if hash(&fs::read(path).unwrap()) != expected {
        return false;
    }
    atomic_write(path, bytes, own);
    true
}

/// Quiet period: refuse to write a file modified within QUIET (it may be open with unsaved edits).
fn recently_changed(path: &Path) -> bool {
    let m = fs::metadata(path).unwrap().modified().unwrap();
    SystemTime::now().duration_since(m).unwrap_or_default() < QUIET
}

/// Drain events for SETTLE and classify each changed file as Synapse's own echo or external.
fn collect(rx: &Receiver<DebounceEventResult>, own: &mut HashMap<PathBuf, [u8; 32]>) -> (usize, Vec<PathBuf>, Vec<PathBuf>) {
    let deadline = Instant::now() + SETTLE;
    let (mut raw, mut external, mut echoes) = (0, vec![], vec![]);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(Ok(events)) = rx.recv_timeout(left) else { continue };
        for ev in events {
            for p in &ev.paths {
                raw += 1;
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if name.ends_with(".sy-tmp") || !p.exists() {
                    continue; // our temp files, and paths that no longer exist
                }
                let h = hash(&fs::read(p).unwrap_or_default());
                if own.get(p) == Some(&h) {
                    own.remove(p);
                    if !echoes.contains(p) { echoes.push(p.clone()); }
                } else if !external.contains(p) && !echoes.contains(p) {
                    external.push(p.clone());
                }
            }
        }
    }
    (raw, external, echoes)
}

/// The vault's three enabled Linter rules (Linter 1.31.2): trailing-spaces (no two-space line
/// breaks), consecutive-blank-lines, space-after-list-markers. Code fences are left alone.
fn lint(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut fence = false;
    let marker = regex_lite_list_marker;
    for line in text.split('\n') {
        if line.trim_start().starts_with("```") {
            fence = !fence;
            out.push(line.to_owned());
            continue;
        }
        if fence {
            out.push(line.to_owned());
            continue;
        }
        let l = marker(line.trim_end());
        if l.is_empty() && out.last().is_some_and(|p| p.is_empty()) {
            continue;
        }
        out.push(l);
    }
    out.join("\n")
}

fn regex_lite_list_marker(line: &str) -> String {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let m = if rest.starts_with(['-', '*', '+']) {
        1
    } else {
        rest.find(['.', ')']).filter(|&i| i > 0 && rest[..i].chars().all(|c| c.is_ascii_digit())).map_or(0, |i| i + 1)
    };
    if m > 0 && rest[m..].starts_with(' ') && rest[m..].trim_start() != "" {
        format!("{}{} {}", &line[..indent], &rest[..m], rest[m..].trim_start())
    } else {
        line.to_owned()
    }
}

fn check(name: &str, ok: bool, results: &mut Vec<bool>) {
    println!("{} {name}", if ok { "ok  " } else { "FAIL" });
    results.push(ok);
}

fn main() {
    let dir = std::env::temp_dir().join(format!("sy-watch-guard-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap(); // macOS: /var -> /private/var, so event paths match
    let (tx, rx) = channel();
    let mut debouncer = new_debouncer(DEBOUNCE, None, tx).unwrap();
    debouncer.watch(&dir, RecursiveMode::Recursive).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let mut own = HashMap::new();
    let mut results = vec![];
    let note = dir.join("note.md");
    fs::write(&note, "# Note\n\nfirst\n").unwrap();
    let _ = collect(&rx, &mut own);

    // 1. editor-style save
    let t = Instant::now();
    fs::write(&note, "# Note\n\nedited in the editor\n").unwrap();
    let (raw, ext, echo) = collect(&rx, &mut own);
    check(&format!("An editor save is seen as an external change ({raw} raw events)"), ext == vec![note.clone()] && echo.is_empty(), &mut results);
    let _ = t;

    // 2. autosave burst: 5 saves 100 ms apart
    for i in 0..5 {
        fs::write(&note, format!("# Note\n\nautosave {i}\n")).unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    let (raw, ext, _) = collect(&rx, &mut own);
    check(&format!("A burst of 5 autosaves is reported as one changed file ({raw} raw events)"), ext == vec![note.clone()], &mut results);

    // 3. Synapse's own atomic write is recognized and ignored
    atomic_write(&note, b"# Note\n\nwritten by Synapse\n", &mut own);
    let (raw, ext, echo) = collect(&rx, &mut own);
    check(&format!("Synapse's own write is recognized as an echo and ignored ({raw} raw events)"), ext.is_empty() && echo == vec![note.clone()], &mut results);
    check("No temp file is left behind", fs::read_dir(&dir).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".sy-tmp")), &mut results);

    // 4. compare-and-swap
    let read = hash(&fs::read(&note).unwrap());
    fs::write(&note, "# Note\n\nan edit lands while Synapse is working\n").unwrap();
    let wrote = write_if_unchanged(&note, read, b"# Note\n\nSynapse's update\n", &mut own);
    check("An edit between Synapse's read and write makes Synapse back off", !wrote && fs::read_to_string(&note).unwrap().contains("an edit lands"), &mut results);
    let _ = collect(&rx, &mut own);

    // 5. quiet period
    fs::write(&note, "# Note\n\njust typed\n").unwrap();
    check("A file changed a moment ago is not written (quiet period)", recently_changed(&note), &mut results);
    let _ = collect(&rx, &mut own);

    // 6. Linter fixed point
    let view = "<!-- sy:view projects-active -->\n- **Synapse:** Stage 0. Next: spikes.\n- **Fontface:** on hold.\n\n1. First\n2. Second\n<!-- /sy:view -->\n";
    check("Synapse's view output is unchanged by the vault's Linter rules", lint(view) == view, &mut results);
    let sloppy = "- **A:** x  \n-  **B:** y\n\n\n1.  First\n";
    check("A sloppy template would be changed by the Linter (so the check has teeth)", lint(sloppy) != sloppy, &mut results);
    let sealed = "```age\n-----BEGIN AGE ENCRYPTED FILE-----\nYWdl  \n\n\n-----END AGE ENCRYPTED FILE-----\n```\n";
    check("The Linter rules leave a fenced block alone", lint(sealed) == sealed, &mut results);

    drop(debouncer);
    let _ = fs::remove_dir_all(&dir);
    let passed = results.iter().filter(|r| **r).count();
    println!("{passed}/{} checks passed", results.len());
    std::process::exit(if passed == results.len() { 0 } else { 1 });
}
