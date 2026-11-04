//! `sy-access`: the access process (Stage 4, item 4) and its own small admin commands.
//!
//!   sy-access serve [--device <id>] [--data <dir>]
//!   sy-access register helper|ui|admin <program> [--data <dir>]
//!   sy-access helpers [--data <dir>]
//!   sy-access status [--data <dir>]
//!   sy-access ask (--url <repo URL> | --service <name> | --default) [--remote <url>]...
//!                 [--surface <id>] [--as <identity>] [--data <dir>]
//!   sy-access autostart on|off|status
//!   sy-access signin <identity> (--github-app <client id> | --from-gh | --token-stdin)
//!   sy-access audit [--last <n>] [--verify]
//!   sy-access token set|clear <identity>   (the token on stdin; held in memory by the running process)
//!
//! Nothing here reads, prints or stores a secret: none exists yet (item 6).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::json;
use sy_access::daemon::{self, Registry, Role};

const USAGE: &str = "sy-access: serve | register helper|ui|admin <program> | helpers | status | ask … | autostart on|off|status | signin <identity> … | audit [--last n] [--verify] | token set|clear <identity>. Each takes --data <dir>.";

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn data(args: &[String]) -> Result<PathBuf, String> {
    flag(args, "--data")
        .map(PathBuf::from)
        .or_else(daemon::data_dir)
        .ok_or_else(|| "no data folder; name one with --data".to_owned())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok((code, text)) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::from(code)
        }
        Err(e) => {
            eprintln!("sy-access: {e}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<(u8, String), String> {
    let cmd = args.first().map(String::as_str).unwrap_or_default();
    match cmd {
        "serve" => serve(args),
        "register" => {
            let (Some(role), Some(exe)) = (args.get(1).and_then(|r| Role::parse(r)), args.get(2))
            else {
                return Ok((2, "sy-access register helper|ui|admin <program>".into()));
            };
            let r = Registry::register(&data(args)?, Path::new(exe), role)?;
            Ok((
                0,
                format!(
                    "registered {} as {:?}, SHA-256 {}",
                    r.path, r.role, r.sha256
                ),
            ))
        }
        "helpers" => {
            let reg = Registry::load(&data(args)?)?;
            if reg.helpers.is_empty() {
                return Ok((
                    0,
                    "No programs are registered, so every connection is refused.".into(),
                ));
            }
            Ok((
                0,
                reg.helpers
                    .iter()
                    .map(|h| format!("{:?}\t{}\t{}", h.role, h.path, &h.sha256[..16]))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ))
        }
        "status" => client_call(args, "status", json!({})),
        "ask" => {
            let target = match (
                flag(args, "--url"),
                flag(args, "--service"),
                args.iter().any(|a| a == "--default"),
            ) {
                (Some(u), None, false) => json!({"kind": "repo", "value": u}),
                (None, Some(s), false) => json!({"kind": "service", "value": s}),
                (None, None, true) => json!({"kind": "default"}),
                _ => {
                    return Ok((
                        2,
                        "sy-access ask: one of --url, --service or --default".into(),
                    ));
                }
            };
            let remotes: Vec<&String> = args
                .iter()
                .zip(args.iter().skip(1))
                .filter(|(a, _)| *a == "--remote")
                .map(|(_, v)| v)
                .collect();
            let mut params = json!({"target": target, "remotes": remotes});
            if let Some(s) = flag(args, "--surface") {
                params["surface"] = json!(s);
            }
            if let Some(a) = flag(args, "--as") {
                params["as"] = json!(a);
            }
            let d = sy_access::client::decide(&data(args)?, "sy-access", params);
            let code = u8::from(d.released().is_none());
            Ok((code, serde_json::to_string_pretty(&d).unwrap_or_default()))
        }
        "autostart" => autostart(args.get(1).map(String::as_str).unwrap_or("status")),
        "signin" => signin(args),
        "token" => token(args),
        "audit" => {
            let dir = data(args)?;
            let check = sy_access::audit::verify(&dir);
            if args.iter().any(|a| a == "--verify") {
                return Ok(match check {
                    Ok(n) => (0, format!("The audit log's chain holds: {n} entries.")),
                    Err(e) => (1, format!("The audit log's chain is broken: {e}")),
                });
            }
            let n = flag(args, "--last")
                .and_then(|v| v.parse().ok())
                .unwrap_or(20);
            let mut out: Vec<String> = sy_access::audit::recent(&dir, n)
                .iter()
                .map(|e| {
                    format!(
                        "#{} {} {} {} for {} ({}){}: {}",
                        e.n,
                        e.outcome,
                        e.kind,
                        e.identity.as_deref().unwrap_or("-"),
                        e.target,
                        e.caller.rsplit('/').next().unwrap_or(&e.caller),
                        e.wall
                            .as_deref()
                            .map(|w| format!(", wall {w}"))
                            .unwrap_or_default(),
                        e.why
                    )
                })
                .collect();
            if out.is_empty() {
                out.push("No decisions yet.".into());
            }
            out.push(match check {
                Ok(n) => format!("Chain holds ({n} entries)."),
                Err(e) => format!("CHAIN BROKEN: {e}"),
            });
            Ok((0, out.join("\n")))
        }
        _ => Ok((2, USAGE.into())),
    }
}

#[cfg(unix)]
fn client_call(
    args: &[String],
    method: &str,
    params: serde_json::Value,
) -> Result<(u8, String), String> {
    let mut c = sy_access::client::Client::connect(&data(args)?, "sy-access")?;
    let v = c.call(method, params)?;
    Ok((0, serde_json::to_string_pretty(&v).unwrap_or_default()))
}

#[cfg(not(unix))]
fn client_call(_: &[String], _: &str, _: serde_json::Value) -> Result<(u8, String), String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}

#[cfg(unix)]
fn serve(args: &[String]) -> Result<(u8, String), String> {
    let hostname = nix::unistd::gethostname()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ctx = daemon::Ctx {
        data: data(args)?,
        device: flag(args, "--device").map(str::to_owned),
        hostname,
        gh: flag(args, "--gh").unwrap_or("gh").to_owned(),
        tokens: Default::default(),
    };
    let server = daemon::transport::start(ctx)?;
    eprintln!("sy-access: serving on {}", server.path.display());
    loop {
        std::thread::park();
    }
}

#[cfg(not(unix))]
fn serve(_: &[String]) -> Result<(u8, String), String> {
    Err("the access process isn't built for Windows yet (item 17); nothing is served, so every door refuses".into())
}

/// The launch agent's label. Identifiers never carry the app's name (D37).
const LABEL: &str = "design.snds.sy.access";

/// Mac: a launch agent that starts `sy-access serve` at login and again if it crashes.
/// Linux: an XDG autostart entry, for development. Windows waits for item 17.
fn autostart(what: &str) -> Result<(u8, String), String> {
    let home = directories::UserDirs::new()
        .ok_or("no home folder")?
        .home_dir()
        .to_path_buf();
    let path = if cfg!(target_os = "macos") {
        home.join(format!("Library/LaunchAgents/{LABEL}.plist"))
    } else if cfg!(windows) {
        return Err("starting at login on Windows comes with item 17".into());
    } else {
        home.join(format!(".config/autostart/{LABEL}.desktop"))
    };
    match what {
        "status" => Ok((
            0,
            format!(
                "starting at login is {}",
                if path.exists() { "on" } else { "off" }
            ),
        )),
        "on" => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
            let text = if cfg!(target_os = "macos") {
                launch_agent(&exe)
            } else {
                desktop_entry(&exe)
            };
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            if cfg!(target_os = "macos") {
                let uid = std::process::Command::new("id")
                    .arg("-u")
                    .output()
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
                    .unwrap_or_default();
                let _ = std::process::Command::new("launchctl")
                    .args(["bootout", &format!("gui/{uid}/{LABEL}")])
                    .status();
                let ok = std::process::Command::new("launchctl")
                    .args(["bootstrap", &format!("gui/{uid}")])
                    .arg(&path)
                    .status()
                    .is_ok_and(|s| s.success());
                if !ok {
                    return Err(format!(
                        "wrote {}, but launchctl couldn't load it",
                        path.display()
                    ));
                }
            }
            Ok((0, format!("starting at login is on ({})", path.display())))
        }
        "off" => {
            if cfg!(target_os = "macos") {
                let uid = std::process::Command::new("id")
                    .arg("-u")
                    .output()
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
                    .unwrap_or_default();
                let _ = std::process::Command::new("launchctl")
                    .args(["bootout", &format!("gui/{uid}/{LABEL}")])
                    .status();
            }
            match std::fs::remove_file(&path) {
                Ok(()) => Ok((0, "starting at login is off".into())),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    Ok((0, "starting at login was already off".into()))
                }
                Err(e) => Err(format!("{}: {e}", path.display())),
            }
        }
        _ => Ok((2, "sy-access autostart on|off|status".into())),
    }
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Start at login, and again after a crash, but not after a clean stop.
fn launch_agent(exe: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>serve</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <dict>
    <key>SuccessfulExit</key>
    <false/>
  </dict>
  <key>ProcessType</key>
  <string>Background</string>
</dict>
</plist>
"#,
        xml(&exe.display().to_string())
    )
}

fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=sy-access\nExec=\"{}\" serve\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n",
        exe.display()
    )
}

/// `sy-access signin <identity> (--github-app <client id> | --from-gh | --token-stdin)` (item 7):
/// signs in one way, then checks the token belongs to the identity's account and is within its
/// limits. Nothing is kept yet (secure storage is item 6): the result is reported and the token let go.
fn signin(args: &[String]) -> Result<(u8, String), String> {
    use sy_access::signin::{self, Endpoints, Https, Secret, Tokens};
    let Some(id) = args.get(1).filter(|a| !a.starts_with("--")) else {
        return Ok((
            2,
            "sy-access signin <identity> (--github-app <client id> | --from-gh | --token-stdin)"
                .into(),
        ));
    };
    let dir = data(args)?;
    let policy = daemon::load_policy(&dir)?;
    let identity = policy
        .identity(id)
        .ok_or_else(|| format!("no identity {id} in the policy"))?
        .clone();
    let limits = policy.thresholds_for(id);
    let account = identity.account.clone().unwrap_or_default();
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
    };
    let ep = Endpoints::default();
    let tokens = if let Some(client) = flag(args, "--github-app") {
        let dc = signin::start_device(&Https, &ep, client, now())?;
        eprintln!(
            "Open {} and enter the code {} (signed in to GitHub as {account}).",
            dc.verification_uri, dc.user_code
        );
        signin::poll_device(&Https, &ep, client, &dc, &now, &|s| {
            std::thread::sleep(std::time::Duration::from_secs(s))
        })?
    } else if args.iter().any(|a| a == "--from-gh") {
        Tokens {
            access: signin::import_from_gh("github.com", &account)?,
            expires_at: None,
            refresh: None,
            refresh_expires_at: None,
        }
    } else if args.iter().any(|a| a == "--token-stdin") {
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut buf).map_err(|e| e.to_string())?;
        Tokens {
            access: Secret::new(buf),
            expires_at: None,
            refresh: None,
            refresh_expires_at: None,
        }
    } else {
        return Ok((
            2,
            "name one way in: --github-app <client id>, --from-gh or --token-stdin".into(),
        ));
    };
    match signin::verify(&Https, &ep, &identity, &limits, &tokens, now()) {
        Ok(v) => Ok((
            0,
            format!(
                "{id}: signed in as {}{}{}. Not kept: secure storage comes with item 6.",
                v.login,
                if v.scopes.is_empty() {
                    String::new()
                } else {
                    format!(", scopes {}", v.scopes.join(" "))
                },
                v.expires_at
                    .map(|t| format!(", expires in {} h", (t - now()) / 3600))
                    .unwrap_or_default()
            ),
        )),
        Err(why) => Ok((1, format!("{id}: refused: {why}"))),
    }
}

/// `sy-access token set|clear <identity>` (item 12): hands a token to the running access process
/// for an identity `gh` can't serve (a Linear workspace, say), read from stdin and held in memory
/// only, until the process stops. Never on disk, never printed. Secure storage (item 6) replaces it.
#[cfg(unix)]
fn token(args: &[String]) -> Result<(u8, String), String> {
    let (Some(op), Some(id)) = (
        args.get(1).map(String::as_str),
        args.get(2).filter(|a| !a.starts_with("--")),
    ) else {
        return Ok((2, "sy-access token set|clear <identity>".into()));
    };
    let mut c = sy_access::client::Client::connect(&data(args)?, "sy-access")?;
    match op {
        "clear" => {
            c.call("token.clear", json!({"identity": id}))?;
            Ok((0, format!("{id}: no token held now")))
        }
        "set" => {
            let mut buf = Vec::new();
            std::io::Read::read_to_end(&mut std::io::stdin(), &mut buf)
                .map_err(|e| e.to_string())?;
            let secret = sy_access::signin::Secret::new(buf);
            if secret.is_empty() {
                return Ok((2, "no token on stdin".into()));
            }
            c.call(
                "token.set",
                json!({"identity": id, "token": secret.expose()}),
            )?;
            Ok((
                0,
                format!("{id}: token held in memory until the access process stops"),
            ))
        }
        _ => Ok((2, "sy-access token set|clear <identity>".into())),
    }
}

#[cfg(not(unix))]
fn token(_: &[String]) -> Result<(u8, String), String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}
