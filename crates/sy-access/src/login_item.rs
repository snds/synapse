//! The access process's login item: the Mac's launch agent that starts `sy-access serve` at login
//! (and again after a crash), or Linux's XDG autostart entry. `sy-access autostart` turns it on
//! and off; `sy uninstall --apply` turns it off with everything else Synapse put outside its
//! folders, so nothing starts the access process again after an uninstall.

use std::path::{Path, PathBuf};

/// The launch agent's label. Identifiers never carry the app's name (D37).
pub const LABEL: &str = "design.snds.sy.access";

/// Where the login item lives under `home`, or None where there isn't one (Windows, item 17).
pub fn path(home: &Path) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(home.join(format!("Library/LaunchAgents/{LABEL}.plist")))
    } else if cfg!(windows) {
        None
    } else {
        Some(home.join(format!(".config/autostart/{LABEL}.desktop")))
    }
}

/// Unloads the launch agent from this login session (the Mac), so the running access process
/// stops and launchd won't start it again. Harmless when it isn't loaded.
pub fn unload() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let uid = std::process::Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    if uid.is_empty() {
        return;
    }
    let _ = std::process::Command::new("launchctl")
        .args(["bootout", &format!("gui/{uid}/{LABEL}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// What turning the login item off did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Off {
    /// It was there and is gone.
    Removed(PathBuf),
    /// There was nothing to remove.
    AlreadyOff,
}

/// Turns the login item off under `home`: unloads it first when `unload_it` (the real login
/// session; tests pass false), then deletes its file.
pub fn off(home: &Path, unload_it: bool) -> Result<Off, String> {
    let Some(p) = path(home) else {
        return Ok(Off::AlreadyOff);
    };
    if unload_it {
        unload();
    }
    match std::fs::remove_file(&p) {
        Ok(()) => Ok(Off::Removed(p)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Off::AlreadyOff),
        Err(e) => Err(format!("{}: {e}", p.display())),
    }
}

/// What one `launchctl` call returned: whether it succeeded, and its stderr (or stdout) trimmed.
pub type Outcome = (bool, String);

/// How many times `reload` tries `launchctl bootstrap`, and how long it waits for a bootout.
const BOOTSTRAP_TRIES: u32 = 5;
const BOOTOUT_WAIT_STEPS: u32 = 40;
const BOOTOUT_STEP: std::time::Duration = std::time::Duration::from_millis(250);
const RETRY_PAUSE: std::time::Duration = std::time::Duration::from_secs(1);

/// Reloads the launch agent at `plist` into `gui/<uid>` so launchd runs the program it names now:
/// bootout, then wait until launchd has really let go of the label (bootout returns before the old
/// process has exited, and a bootstrap in that window fails with "5: Input/output error"), then
/// bootstrap, retrying. Returns one line saying what happened, for the caller's log.
/// `launchctl` runs through `run` and pauses through `pause`, so tests can stand in for both.
pub fn reload_with(
    plist: &Path,
    uid: &str,
    run: &mut dyn FnMut(&[&str]) -> Outcome,
    pause: &mut dyn FnMut(std::time::Duration),
) -> Result<String, String> {
    let target = format!("gui/{uid}/{LABEL}");
    let domain = format!("gui/{uid}");
    let plist = plist.to_string_lossy().into_owned();
    let loaded = |run: &mut dyn FnMut(&[&str]) -> Outcome| run(&["print", &target]).0;
    let was_loaded = loaded(run);
    if was_loaded {
        run(&["bootout", &target]);
        let mut waited = 0;
        while loaded(run) {
            if waited == BOOTOUT_WAIT_STEPS {
                return Err(format!(
                    "launchctl bootout {target} didn't finish in {}s; the old access process may still be running",
                    (BOOTOUT_STEP * BOOTOUT_WAIT_STEPS).as_secs()
                ));
            }
            pause(BOOTOUT_STEP);
            waited += 1;
        }
    }
    let mut last = String::new();
    for attempt in 1..=BOOTSTRAP_TRIES {
        let (ok, why) = run(&["bootstrap", &domain, &plist]);
        if ok || loaded(run) {
            let before = if was_loaded {
                "unloaded the old one, then "
            } else {
                ""
            };
            let tries = if attempt == 1 {
                String::new()
            } else {
                format!(" on try {attempt} of {BOOTSTRAP_TRIES} (earlier: {last})")
            };
            return Ok(format!("launchd: {before}loaded {target}{tries}"));
        }
        last = if why.is_empty() {
            "no message".into()
        } else {
            why
        };
        if attempt < BOOTSTRAP_TRIES {
            pause(RETRY_PAUSE);
        }
    }
    Err(format!(
        "launchctl couldn't load {plist} after {BOOTSTRAP_TRIES} tries (last: {last}); \
         run `sy-access autostart on` again from your own terminal"
    ))
}

/// `reload_with` against the real `launchctl` and the current user.
pub fn reload(plist: &Path) -> Result<String, String> {
    let uid = std::process::Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    if uid.is_empty() {
        return Err("couldn't read this user's id for launchctl".into());
    }
    let mut run = |args: &[&str]| -> Outcome {
        match std::process::Command::new("launchctl").args(args).output() {
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_owned();
                let msg = if err.is_empty() {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_owned()
                } else {
                    err
                };
                (
                    o.status.success(),
                    if o.status.success() {
                        String::new()
                    } else {
                        msg
                    },
                )
            }
            Err(e) => (false, e.to_string()),
        }
    };
    reload_with(plist, &uid, &mut run, &mut std::thread::sleep)
}

#[cfg(test)]
mod reload_tests {
    use super::*;
    use std::time::Duration;

    /// A stand-in launchd: `print` answers from `loaded`; bootout clears it after `lag` prints;
    /// each bootstrap pops the next answer from `boots` (true loads it).
    struct Fake {
        loaded: bool,
        lag: u32,
        unloading: Option<u32>,
        boots: Vec<bool>,
        calls: Vec<String>,
    }

    impl Fake {
        fn run(&mut self, args: &[&str]) -> Outcome {
            self.calls.push(args[0].to_owned());
            match args[0] {
                "print" => {
                    if let Some(n) = self.unloading {
                        if n == 0 {
                            self.loaded = false;
                            self.unloading = None;
                        } else {
                            self.unloading = Some(n - 1);
                        }
                    }
                    (self.loaded, String::new())
                }
                "bootout" => {
                    self.unloading = Some(self.lag);
                    (true, String::new())
                }
                "bootstrap" => {
                    let ok = if self.boots.is_empty() {
                        false
                    } else {
                        self.boots.remove(0)
                    };
                    if ok {
                        self.loaded = true;
                    }
                    (
                        ok,
                        if ok {
                            String::new()
                        } else {
                            "Bootstrap failed: 5: Input/output error".into()
                        },
                    )
                }
                _ => (false, "unexpected".into()),
            }
        }
    }

    fn go(f: &mut Fake) -> (Result<String, String>, Vec<Duration>) {
        let mut pauses = Vec::new();
        let r = reload_with(
            Path::new("/x/a.plist"),
            "501",
            &mut |a| f.run(a),
            &mut |d| pauses.push(d),
        );
        (r, pauses)
    }

    #[test]
    fn waits_for_the_bootout_before_bootstrapping() {
        let mut f = Fake {
            loaded: true,
            lag: 3,
            unloading: None,
            boots: vec![true],
            calls: vec![],
        };
        let (r, pauses) = go(&mut f);
        let msg = r.unwrap();
        assert!(
            msg.contains("unloaded the old one") && !msg.contains("try"),
            "{msg}"
        );
        let boot = f.calls.iter().position(|c| c == "bootstrap").unwrap();
        let out = f.calls.iter().position(|c| c == "bootout").unwrap();
        assert!(out < boot);
        // No bootstrap while launchd still held the label.
        assert_eq!(pauses.len(), 3);
    }

    #[test]
    fn retries_a_failed_bootstrap_and_says_so() {
        let mut f = Fake {
            loaded: false,
            lag: 0,
            unloading: None,
            boots: vec![false, false, true],
            calls: vec![],
        };
        let (r, pauses) = go(&mut f);
        let msg = r.unwrap();
        assert!(
            msg.contains("on try 3 of 5") && msg.contains("Input/output error"),
            "{msg}"
        );
        assert!(
            !f.calls.contains(&"bootout".to_owned()),
            "nothing to unload"
        );
        assert_eq!(pauses, vec![RETRY_PAUSE, RETRY_PAUSE]);
    }

    #[test]
    fn gives_up_after_five_tries_with_the_reason() {
        let mut f = Fake {
            loaded: false,
            lag: 0,
            unloading: None,
            boots: vec![],
            calls: vec![],
        };
        let (r, _) = go(&mut f);
        let e = r.unwrap_err();
        assert!(
            e.contains("after 5 tries") && e.contains("Input/output error"),
            "{e}"
        );
        assert_eq!(f.calls.iter().filter(|c| *c == "bootstrap").count(), 5);
    }

    #[test]
    fn a_bootout_that_never_finishes_is_reported_not_raced() {
        let mut f = Fake {
            loaded: true,
            lag: u32::MAX,
            unloading: None,
            boots: vec![true],
            calls: vec![],
        };
        let (r, _) = go(&mut f);
        assert!(r.unwrap_err().contains("didn't finish"));
        assert!(!f.calls.contains(&"bootstrap".to_owned()));
    }
}
