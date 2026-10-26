//! The workspace's installers, run through the app (D147): the app is the person's trigger.
//!
//! - **Agents only ask.** `sy setup request` leaves a request in the app's data folder; nothing
//!   else an agent can do here starts an installer.
//! - **A person approves in the app, once or as a standing permission.** The service previews an
//!   installer (`installers.py … --plan`, which writes nothing), the app shows the diff, and the
//!   person's click writes an approval for exactly that diff. A standing permission lets a
//!   request run without the click, only for an installer the workspace marks `backed-up`, and only
//!   while the installer scripts are the ones the permission was given for.
//! - **The installer checks the approval** (`installers.py … --approval FILE`): it stands in for the
//!   terminal only, binds the run to the previewed diff, and is spent on use. Every sign of an
//!   agent still refuses, so an approved run happens only from the service, never an agent's shell.
//!
//! Residual risk (D147): until the app's caller check and device key exist, a program running as
//! you could ask the service to apply, as it could reach any of the service's methods.

use crate::Env;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DOCTOR: &str = "00-bootstrap/doctor/workspace-doctor.sh";
pub const INSTALLERS: &str = "00-bootstrap/doctor/installers.py";
/// The files whose bytes a standing permission is given for.
pub const FINGERPRINTED: [&str; 3] = [
    INSTALLERS,
    "00-bootstrap/doctor/approval.py",
    "00-bootstrap/doctor/pin_lib.py",
];
const RUN_LIMIT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Serialize)]
pub struct Setup {
    /// The workspace has the doctor and its installers.
    pub declared: bool,
    /// The installers take approvals from the app (D147); without it, they only run at a terminal.
    pub approvals: bool,
    pub installers: Vec<String>,
    pub pin: Pin,
    /// When the scheduled doctor last wrote its state (`telemetry/install-state.json`).
    pub last_scheduled: Option<String>,
    /// The installer scripts' fingerprint now: a standing permission given for another is paused.
    pub fingerprint: Option<String>,
    pub requests: Vec<Request>,
    pub permissions: Vec<Permission>,
    /// The latest runs, newest first.
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Pin {
    /// The commit the pinned library (`lib/current`) holds; the rules every hook heals from.
    pub pinned: Option<String>,
    /// The checkout's commit and branch.
    pub checkout: Option<String>,
    pub branch: Option<String>,
    /// The remote default branch's commit, as last fetched.
    pub main: Option<String>,
    /// The pinned commit is on the remote default branch.
    pub pinned_on_main: Option<bool>,
}

/// An agent's ask to run an installer. The agent can file it; only the app acts on it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub id: String,
    pub installer: String,
    pub arg: Option<String>,
    pub action: String,
    pub why: String,
    /// Who asked, as the asker says (an app family, or a name).
    pub from: String,
    pub created: u64,
    /// `waiting`, `applied`, `nothing` (already in place), `refused` or `dismissed`.
    pub state: String,
    pub note: Option<String>,
}

/// A person's standing permission for one installer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Permission {
    pub installer: String,
    /// The installer scripts' fingerprint when it was given; it holds only while they match.
    pub fingerprint: String,
    pub granted: u64,
}

/// What an installer would do, from `--plan`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub label: String,
    pub action: String,
    pub changes: bool,
    /// `backed-up` (a standing permission may run it) or `walls` (asks every time).
    pub risk: String,
    pub plan_sha: Option<String>,
    pub text: String,
}

/// One approved run, as the app records it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub at: u64,
    pub label: String,
    /// `person` or `standing`.
    pub by: String,
    pub request: Option<String>,
    pub exit_code: i32,
    pub ok: bool,
    pub output: String,
}

/// The installer names `installers.py` declares in its `NAMES` tuple, read as text, never run.
pub fn names(source: &str) -> Vec<String> {
    let Some(start) = source.find("NAMES = (") else {
        return vec![];
    };
    let rest = &source[start + "NAMES = (".len()..];
    let body = &rest[..rest.find(')').unwrap_or(rest.len())];
    body.split(',')
        .map(|s| s.trim().trim_matches(['"', '\'']))
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
        .map(str::to_owned)
        .collect()
}

/// An installer's argument (`shims=codex`, `mcp=claude-code`): short and plain.
pub fn valid_arg(arg: &str) -> bool {
    (1..=64).contains(&arg.len())
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
}

/// The app's own setup folder: requests, permissions and the run record.
pub fn data_dir() -> Option<PathBuf> {
    Some(
        directories::ProjectDirs::from("design", "snds", "sy")?
            .data_local_dir()
            .join("setup"),
    )
}

fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn new_id(prefix: &str) -> String {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{prefix}-{n:x}-{:x}", std::process::id())
}

/// Checks an installer name and argument against the workspace's own list.
fn checked(root: &Path, installer: &str, arg: Option<&str>, action: &str) -> Result<(), String> {
    let source = std::fs::read_to_string(root.join(INSTALLERS))
        .map_err(|_| "this workspace has no installers".to_owned())?;
    if !names(&source).iter().any(|n| n == installer) {
        return Err(format!(
            "{installer}: not one of the workspace's installers"
        ));
    }
    if !matches!(action, "install" | "uninstall") {
        return Err("action is install or uninstall".to_owned());
    }
    if let Some(a) = arg
        && !valid_arg(a)
    {
        return Err(format!("{a}: not a plain installer argument"));
    }
    Ok(())
}

fn spec(installer: &str, arg: Option<&str>) -> String {
    arg.map_or_else(|| installer.to_owned(), |a| format!("{installer}={a}"))
}

/// The installer scripts' fingerprint (blake3 over their bytes, in a fixed order).
pub fn fingerprint(root: &Path) -> Option<String> {
    let mut h = blake3::Hasher::new();
    for rel in FINGERPRINTED {
        let bytes = std::fs::read(root.join(rel)).ok()?;
        h.update(rel.as_bytes());
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    Some(h.finalize().to_hex().to_string())
}

// ------------------------------------------------------------------ requests

/// Files an agent's request. It runs nothing.
pub fn request(
    root: &Path,
    dir: &Path,
    installer: &str,
    arg: Option<&str>,
    action: &str,
    why: &str,
    from: &str,
) -> Result<Request, String> {
    checked(root, installer, arg, action)?;
    let why = why.trim();
    if why.is_empty() || why.len() > 500 {
        return Err("say why, in under 500 characters".to_owned());
    }
    let r = Request {
        id: new_id("req"),
        installer: installer.to_owned(),
        arg: arg.map(str::to_owned),
        action: action.to_owned(),
        why: why.to_owned(),
        from: from.chars().filter(|c| !c.is_control()).take(40).collect(),
        created: now_s(),
        state: "waiting".to_owned(),
        note: None,
    };
    save_request(dir, &r)?;
    Ok(r)
}

fn save_request(dir: &Path, r: &Request) -> Result<(), String> {
    let d = dir.join("requests");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let tmp = d.join(format!("{}.json.tmp", r.id));
    std::fs::write(
        &tmp,
        serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, d.join(format!("{}.json", r.id))).map_err(|e| e.to_string())
}

/// Every request, newest first.
pub fn requests(dir: &Path) -> Vec<Request> {
    let mut out: Vec<Request> = std::fs::read_dir(dir.join("requests"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
        .collect();
    out.sort_by(|a, b| b.created.cmp(&a.created).then(b.id.cmp(&a.id)));
    out
}

/// Marks a request done, refused or dismissed.
pub fn settle(dir: &Path, id: &str, state: &str, note: Option<String>) -> Result<(), String> {
    let mut r = requests(dir)
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| format!("no request {id}"))?;
    r.state = state.to_owned();
    r.note = note;
    save_request(dir, &r)
}

// ------------------------------------------------------------------ permissions

pub fn permissions(dir: &Path) -> Vec<Permission> {
    std::fs::read(dir.join("permissions.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Gives or takes back a standing permission. Given only for an installer the workspace marks
/// `backed-up`, for the installer scripts as they are now.
pub fn permit(
    root: &Path,
    dir: &Path,
    env: &Env,
    installer: &str,
    on: bool,
) -> Result<Vec<Permission>, String> {
    let mut list = permissions(dir);
    list.retain(|p| p.installer != installer);
    if on {
        checked(root, installer, None, "install")?;
        let plan = plan(root, env, installer, None, "install")?;
        if plan.risk != "backed-up" {
            return Err(format!(
                "{installer} shapes identities, credentials, hooks or agent permissions: the app asks every time"
            ));
        }
        list.push(Permission {
            installer: installer.to_owned(),
            fingerprint: fingerprint(root).ok_or("the installer scripts can't be read")?,
            granted: now_s(),
        });
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("permissions.json"),
        serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(list)
}

// ------------------------------------------------------------------ runs

pub fn runs(dir: &Path, limit: usize) -> Vec<Run> {
    let text = std::fs::read_to_string(dir.join("runs.jsonl")).unwrap_or_default();
    let mut out: Vec<Run> = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    out.reverse();
    out.truncate(limit);
    out
}

fn record(dir: &Path, run: &Run) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("runs.jsonl"))
        && let Ok(line) = serde_json::to_string(run)
    {
        let _ = writeln!(f, "{line}");
    }
}

// ------------------------------------------------------------------ the installer

fn python(root: &Path, env: &Env, args: &[&str]) -> Result<(i32, String, String), String> {
    let mut c = Command::new(&env.python);
    c.arg("-I")
        .arg(root.join(INSTALLERS))
        .args(args)
        .current_dir(root);
    for k in [
        "PYTHONPATH",
        "PYTHONHOME",
        "PYTHONSTARTUP",
        "PYTHONINSPECT",
        "PYTHONUSERBASE",
    ] {
        c.env_remove(k);
    }
    let mut child = c
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("the installer didn't start: {e}"))?;
    let (mut o, mut e) = (child.stdout.take(), child.stderr.take());
    let ot = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = o.as_mut() {
            let _ = p.read_to_string(&mut s);
        }
        s
    });
    let et = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = e.as_mut() {
            let _ = p.read_to_string(&mut s);
        }
        s
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if start.elapsed() > RUN_LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "the installer gave no answer within {} s",
                    RUN_LIMIT.as_secs()
                ));
            }
            None => std::thread::sleep(Duration::from_millis(25)),
        }
    };
    Ok((
        status.code().unwrap_or(-1),
        ot.join().unwrap_or_default(),
        et.join().unwrap_or_default(),
    ))
}

/// What an installer would do. Writes nothing: the installer refuses every write in this mode.
pub fn plan(
    root: &Path,
    env: &Env,
    installer: &str,
    arg: Option<&str>,
    action: &str,
) -> Result<Plan, String> {
    checked(root, installer, arg, action)?;
    let (code, out, err) = python(root, env, &[action, &spec(installer, arg), "--plan"])?;
    if code == 0 || code == 3 {
        let plan: Plan = serde_json::from_str(out.trim()).map_err(|_| {
            "this workspace's installers can't preview yet: they need the app-approval change (D147)".to_owned()
        })?;
        return Ok(plan);
    }
    Err(err
        .trim()
        .lines()
        .last()
        .unwrap_or("the preview failed")
        .to_owned())
}

/// Whose approval, for which plan, and the request it answers.
#[derive(Debug, Clone, Copy)]
pub struct Approve<'a> {
    pub plan_sha: &'a str,
    /// `person` (a click) or `standing` (a permission).
    pub by: &'a str,
    pub request: Option<&'a str>,
}

/// Writes a one-use approval for `plan_sha` in the control folder, runs the installer with it, and
/// records the run. The installer refuses if what it would do differs from the approved plan.
pub fn apply(
    root: &Path,
    dir: &Path,
    env: &Env,
    installer: &str,
    arg: Option<&str>,
    action: &str,
    approve: Approve<'_>,
) -> Result<Run, String> {
    let Approve {
        plan_sha,
        by,
        request,
    } = approve;
    checked(root, installer, arg, action)?;
    if plan_sha.len() != 64 || !plan_sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("not a plan fingerprint".to_owned());
    }
    if !matches!(by, "person" | "standing") {
        return Err("by is person or standing".to_owned());
    }
    let label = format!(
        "--{action}-{installer}{}",
        arg.map(|a| format!("={a}")).unwrap_or_default()
    );
    let home = env.home.as_ref().ok_or("no home folder")?;
    let approvals = home.join(".config/snds-workspace/control/approvals");
    std::fs::create_dir_all(&approvals).map_err(|e| e.to_string())?;
    private(&approvals, 0o700)?;
    let id = new_id("ap");
    let file = approvals.join(format!("{id}.json"));
    let created = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64());
    let body = serde_json::json!({"schema_version": 1, "id": id, "label": label,
        "plan_sha": plan_sha, "by": by, "created": created});
    write_private(&file, body.to_string().as_bytes())?;
    let result = python(
        root,
        env,
        &[
            action,
            &spec(installer, arg),
            "--approval",
            &file.display().to_string(),
        ],
    );
    // The installer spends it; one it refused before spending isn't left lying about.
    let _ = std::fs::remove_file(&file);
    let (code, out, err) = result?;
    let run = Run {
        at: now_s(),
        label,
        by: by.to_owned(),
        request: request.map(str::to_owned),
        exit_code: code,
        ok: code == 0,
        output: format!("{out}{err}").chars().take(20_000).collect(),
    };
    record(dir, &run);
    Ok(run)
}

/// Runs waiting requests that have a standing permission, for installer scripts that still match
/// it. Requests without one wait for the person. Returns the runs made.
pub fn tick(root: &Path, dir: &Path, env: &Env) -> Vec<Run> {
    let perms = permissions(dir);
    let Some(now) = fingerprint(root) else {
        return vec![];
    };
    let mut made = Vec::new();
    for r in requests(dir).into_iter().filter(|r| r.state == "waiting") {
        let Some(p) = perms.iter().find(|p| p.installer == r.installer) else {
            continue;
        };
        if p.fingerprint != now {
            continue; // paused: the installer scripts changed since the permission was given
        }
        let arg = r.arg.as_deref();
        match plan(root, env, &r.installer, arg, &r.action) {
            Ok(plan) if !plan.changes => {
                let _ = settle(dir, &r.id, "nothing", Some("already in place".to_owned()));
            }
            Ok(plan) if plan.risk == "backed-up" => {
                let sha = plan.plan_sha.clone().unwrap_or_default();
                match apply(
                    root,
                    dir,
                    env,
                    &r.installer,
                    arg,
                    &r.action,
                    Approve {
                        plan_sha: &sha,
                        by: "standing",
                        request: Some(&r.id),
                    },
                ) {
                    Ok(run) => {
                        let state = if run.ok { "applied" } else { "refused" };
                        let _ = settle(
                            dir,
                            &r.id,
                            state,
                            run.output.lines().last().map(str::to_owned),
                        );
                        made.push(run);
                    }
                    Err(e) => {
                        let _ = settle(dir, &r.id, "refused", Some(e));
                    }
                }
            }
            Ok(_) => {} // walls: always the person's click
            Err(e) => {
                let _ = settle(dir, &r.id, "refused", Some(e));
            }
        }
    }
    made
}

#[cfg(unix)]
fn private(path: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn private(_path: &Path, _mode: u32) -> Result<(), String> {
    Ok(())
}

/// Creates a file only you can read, before any byte is written to it.
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut f = o.open(path).map_err(|e| e.to_string())?;
    f.write_all(bytes).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ status

pub fn status(root: &Path, env: &Env, dir: Option<&Path>) -> Setup {
    let declared = root.join(DOCTOR).is_file() && root.join(INSTALLERS).is_file();
    let source = std::fs::read_to_string(root.join(INSTALLERS)).unwrap_or_default();
    let installers = names(&source);
    let cfg = env
        .home
        .as_ref()
        .map(|h| h.join(".config").join("snds-workspace"));
    let pinned = cfg
        .as_ref()
        .and_then(|c| std::fs::read_link(c.join("lib").join("current")).ok())
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    let last_scheduled = cfg
        .as_ref()
        .and_then(|c| std::fs::read_to_string(c.join("telemetry").join("install-state.json")).ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| {
            v.get("generated_at")
                .and_then(|g| g.as_str())
                .map(str::to_owned)
        });
    let git = |args: &[&str]| -> Option<String> {
        let out = Command::new(&env.git)
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    let main = git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        "refs/remotes/origin/HEAD",
    ])
    .or_else(|| {
        git(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "refs/remotes/origin/main",
        ])
    });
    let pinned_on_main = match (&pinned, &main) {
        (Some(p), Some(m)) => Command::new(&env.git)
            .arg("-C")
            .arg(root)
            .args(["merge-base", "--is-ancestor", p, m])
            .status()
            .ok()
            .and_then(|s| s.code())
            .and_then(|c| match c {
                0 => Some(true),
                1 => Some(false),
                _ => None,
            }),
        _ => None,
    };
    Setup {
        declared,
        approvals: source.contains("--approval") && root.join(FINGERPRINTED[1]).is_file(),
        installers,
        pin: Pin {
            checkout: git(&["rev-parse", "HEAD"]),
            branch: git(&["branch", "--show-current"]),
            main,
            pinned_on_main,
            pinned,
        },
        last_scheduled,
        fingerprint: fingerprint(root),
        requests: dir.map(requests).unwrap_or_default(),
        permissions: dir.map(permissions).unwrap_or_default(),
        runs: dir.map(|d| runs(d, 20)).unwrap_or_default(),
    }
}
