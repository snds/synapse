//! `sy-access`: the access process (Stage 4, item 4) and its own small admin commands.
//!
//!   sy-access serve [--device <id>] [--data <dir>]
//!   sy-access register helper|ui|admin <program> [--data <dir>]
//!   sy-access register helper|ui|admin <installed program> --next <new build's program>
//!                 (D202: the Mac's rebuild adds a new build's hash to a program you registered;
//!                 it never registers one)
//!   sy-access helpers [--data <dir>]
//!   sy-access status [--data <dir>]
//!   sy-access ask (--url <repo URL> | --service <name> | --default) [--remote <url>]...
//!                 [--surface <id>] [--as <identity>] [--data <dir>]
//!   sy-access autostart on|off|status
//!   sy-access signin <identity> (--github-app <client id> | --from-gh | --token-stdin)
//!   sy-access signin <identity> --mcp [--service <name>]   (a browser sign-in to an MCP server;
//!                 the tokens go to the running process, which keeps them in its vault, item 6)
//!   sy-access ssh-key generate|import|remove|check <identity> [--private <file> | --public <file>]
//!                 (D209: a key per identity, kept in the vault or in your own agent)
//!   sy-access audit [--last <n>] [--verify]
//!   sy-access token set|clear <identity>   (the token on stdin; kept by the running process)
//!   sy-access approvals | approve <n> | deny <n>   ("ask first" calls waiting for an answer)
//!
//! Nothing here prints or stores a secret. Tokens pass through to the running process only.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::json;
use sy_access::daemon::{self, CarriedForward, Registry, Role};

const USAGE: &str = "sy-access: serve | register helper|ui|admin <program> [--next <new build>] | helpers | status | ask … | as <identity> -- <command> | autostart on|off|status | signin <identity> … | audit [--last n] [--verify] | token set|clear <identity> | ssh-key generate|import|remove|check <identity> | approvals | approve <n> | deny <n>. Each takes --data <dir>.";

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
                return Ok((
                    2,
                    "sy-access register helper|ui|admin <program> [--next <new build's program>]"
                        .into(),
                ));
            };
            if let Some(next) = flag(args, "--next") {
                return match Registry::carry_forward(
                    &data(args)?,
                    Path::new(exe),
                    Path::new(next),
                    role,
                )? {
                    CarriedForward::Recorded(r) => Ok((
                        0,
                        format!(
                            "{} ({}): the new build from {next} is accepted there too, SHA-256 {}",
                            r.path,
                            r.role.name(),
                            r.next_sha256.as_deref().unwrap_or(&r.sha256)
                        ),
                    )),
                    CarriedForward::NotRegistered(path) => Ok((
                        0,
                        format!(
                            "{path} isn't registered as {}, so nothing was carried forward. \
                             Register it once from your own terminal: sy-access register {} \"{path}\"",
                            role.name(),
                            role.name()
                        ),
                    )),
                };
            }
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
                    .map(|h| {
                        let next = h
                            .next_sha256
                            .as_deref()
                            .map(|n| format!("\tnext {}", &n[..16.min(n.len())]))
                            .unwrap_or_default();
                        format!("{:?}\t{}\t{}{next}", h.role, h.path, &h.sha256[..16])
                    })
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
            if let Some(f) = flag(args, "--folder") {
                params["folder"] = json!(f);
            }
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
        "as" => as_identity(args),
        "ssh-key" => ssh_key(args),
        "autostart" => autostart(args.get(1).map(String::as_str).unwrap_or("status")),
        "signin" => signin(args),
        "token" => token(args),
        "approvals" => {
            let (code, text) = client_call(args, "approvals.list", json!({}))?;
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let waiting = v["waiting"].as_array().cloned().unwrap_or_default();
            if waiting.is_empty() {
                return Ok((code, "Nothing is waiting for an answer.".into()));
            }
            Ok((
                code,
                waiting
                    .iter()
                    .map(|w| {
                        format!(
                            "{}\t{} wants {} on {} (refused in {} s){}",
                            w["n"],
                            w["identity"].as_str().unwrap_or(""),
                            w["tool"].as_str().unwrap_or(""),
                            w["service"].as_str().unwrap_or(""),
                            w["refused_in"],
                            w["arguments"]
                                .as_str()
                                .filter(|a| !a.is_empty())
                                .map(|a| format!("\n\targuments, as the agent wrote them: {a}"))
                                .unwrap_or_default()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ))
        }
        "approve" | "deny" => {
            let Some(n) = args.get(1).and_then(|n| n.parse::<u64>().ok()) else {
                return Ok((
                    2,
                    format!("sy-access {cmd} <n> (the number from sy-access approvals)"),
                ));
            };
            let allow = cmd == "approve";
            let (_, text) = client_call(args, "approvals.answer", json!({"n": n, "allow": allow}))?;
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            Ok(if v["answered"] == true {
                (
                    0,
                    format!("{n}: {}", if allow { "allowed, once" } else { "denied" }),
                )
            } else {
                (
                    1,
                    format!("{n}: nothing by that number is waiting (answered, or timed out)"),
                )
            })
        }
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

/// `sy-access as <identity> -- <command>` (`sy as`, D211): runs one command with a named
/// identity's token in `GH_TOKEN` and `GITHUB_TOKEN`, overriding the rule for this folder's repo.
/// The access process decides with the override (never across a wall), asks you to confirm
/// you're here (Touch ID or your password) every time, and logs it. A person runs it, never an
/// agent's shell. Only that command gets the token; nothing is printed or kept.
#[cfg(unix)]
fn as_identity(args: &[String]) -> Result<(u8, String), String> {
    let usage = "sy-access as <identity> [--surface <name>] -- <command> [args]";
    let Some(split) = args.iter().position(|a| a == "--") else {
        return Ok((2, usage.into()));
    };
    let (own, cmd) = (&args[..split], &args[split + 1..]);
    let (Some(identity), Some((program, rest))) = (own.get(1), cmd.split_first()) else {
        return Ok((2, usage.into()));
    };
    if identity.starts_with('-') {
        return Ok((2, usage.into()));
    }
    if let Some(sign) = sy_access::install::agent_sign(&|k| std::env::var(k).ok()) {
        return Ok((
            1,
            format!(
                "sy as: {sign} is set, so this looks like an agent's shell. Only a person uses another identity; run it in your own terminal. Nothing ran."
            ),
        ));
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let remotes = sy_access::policy::remotes_in(&cwd).unwrap_or_default();
    let target = match remotes.first() {
        Some(r) => json!({"kind": "repo", "value": r}),
        None => json!({"kind": "default"}),
    };
    let data = data(own)?;
    let params = sy_access::workspaces::with_folder(
        json!({
            "target": target,
            "remotes": remotes,
            "surface": flag(own, "--surface").unwrap_or("terminal"),
            "as": identity,
        }),
        &data,
        &cwd,
    );
    let mut c = sy_access::client::Client::connect(&data, "sy-access")?;
    // Touch ID may wait on you, so the call waits as long as an approval would.
    let _ = c.set_wait(std::time::Duration::from_secs(120));
    let v = c.call("credential.as", params)?;
    if v["outcome"]["outcome"] != "release" {
        let reason = v["outcome"]["reason"].as_str().unwrap_or("refused");
        let fix = v["outcome"]["fix"].as_str().unwrap_or("");
        return Ok((
            1,
            format!(
                "sy as: {} Nothing ran.",
                sy_access::doors::sentence(reason, fix)
            ),
        ));
    }
    let token = v["password"].as_str().unwrap_or_default();
    if token.is_empty() {
        return Ok((
            1,
            "sy as: the access process released no token. Nothing ran.".into(),
        ));
    }
    eprintln!("sy as: running {program} as {identity} (logged)");
    let status = std::process::Command::new(program)
        .args(rest)
        .env("GH_TOKEN", token)
        .env("GITHUB_TOKEN", token)
        .status();
    match status {
        Ok(s) => Ok((
            u8::try_from(s.code().unwrap_or(1)).unwrap_or(1),
            String::new(),
        )),
        Err(e) => Ok((1, format!("sy as: {program}: {e}"))),
    }
}

#[cfg(not(unix))]
fn as_identity(_: &[String]) -> Result<(u8, String), String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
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
    let data = data(args)?;
    // Item 6: tokens are kept in the vault, its class keys in the platform's own store.
    let tokens = match sy_access::vault::platform(&data) {
        Ok(keys) => daemon::TokenStore::with_vault(sy_access::vault::Vault::new(&data, keys)),
        Err(e) => {
            eprintln!("sy-access: tokens are held in memory only: {e}");
            daemon::TokenStore::default()
        }
    };
    // D289: access follows the computer's own lock.
    let lock = std::sync::Arc::new(sy_access::lock::Lock::new(
        &data,
        Box::new(sy_access::lock::This),
    ));
    lock.watch();
    let tokens = tokens.with_lock(lock);
    // The doors' stand-in `gh` lives here (install::Places::shim_dir); never ask it for a token.
    let shim = data.join("shim");
    let ctx = daemon::Ctx {
        data,
        device: flag(args, "--device").map(str::to_owned),
        hostname,
        gh: match flag(args, "--gh") {
            Some(g) => g.to_owned(),
            None => sy_access::doors::gh_for_process(
                &std::env::var_os("PATH").unwrap_or_default(),
                Some(&shim),
            )
            .display()
            .to_string(),
        },
        tokens: std::sync::Arc::new(tokens),
        approvals: Default::default(),
        prompt: sy_access::approvals::prompt,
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

use sy_access::login_item::{self, LABEL};

/// Mac: a launch agent that starts `sy-access serve` at login and again if it crashes.
/// Linux: an XDG autostart entry, for development. Windows waits for item 17.
fn autostart(what: &str) -> Result<(u8, String), String> {
    let home = directories::UserDirs::new()
        .ok_or("no home folder")?
        .home_dir()
        .to_path_buf();
    let Some(path) = login_item::path(&home) else {
        return Err("starting at login on Windows comes with item 17".into());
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
                let what = login_item::reload(&path)
                    .map_err(|e| format!("wrote {}, but {e}", path.display()))?;
                return Ok((
                    0,
                    format!("starting at login is on ({}); {what}", path.display()),
                ));
            }
            Ok((0, format!("starting at login is on ({})", path.display())))
        }
        "off" => match login_item::off(&home, true)? {
            login_item::Off::Removed(_) => Ok((0, "starting at login is off".into())),
            login_item::Off::AlreadyOff => Ok((0, "starting at login was already off".into())),
        },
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
/// limits. Only a token that passes is handed to the running access process, which keeps it in its
/// vault (D209); a GitHub App's comes with its refresh token, so it renews itself.
fn signin(args: &[String]) -> Result<(u8, String), String> {
    use sy_access::signin::{self, Endpoints, Https, Secret, Tokens};
    let Some(id) = args.get(1).filter(|a| !a.starts_with("--")) else {
        return Ok((
            2,
            "sy-access signin <identity> (--github-app <client id> | --from-gh | --token-stdin | --mcp | --linear-app <client id>)"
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
    if args.iter().any(|a| a == "--mcp") {
        return signin_mcp(args, &dir, &identity, now());
    }
    if let Some(client) = flag(args, "--linear-app") {
        return signin_linear_app(args, &dir, &identity, client, now());
    }
    let ep = Endpoints::default();
    let client_id = flag(args, "--github-app");
    let tokens = if let Some(client) = client_id {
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
                "{id}: signed in as {}{}{}; {}.",
                v.login,
                if v.scopes.is_empty() {
                    String::new()
                } else {
                    format!(", scopes {}", v.scopes.join(" "))
                },
                v.expires_at
                    .map(|t| format!(", expires in {} h", (t - now()) / 3600))
                    .unwrap_or_default(),
                keep_signed_in(&dir, id, &tokens, &ep, client_id)
            ),
        )),
        Err(why) => Ok((1, format!("{id}: refused: {why}"))),
    }
}

/// `sy-access signin <identity> --mcp`: the browser sign-in to the identity's MCP server, checked
/// against the identity's workspace, then handed to the running access process, which keeps it in
/// its vault (item 6; in memory only where there is none) and renews it. The tokens never reach
/// disk in plain, or the screen.
#[cfg(unix)]
fn signin_mcp(
    args: &[String],
    dir: &Path,
    identity: &sy_access::policy::Identity,
    now: i64,
) -> Result<(u8, String), String> {
    use sy_access::mcp_oauth;
    let id = &identity.id;
    let service = flag(args, "--service").unwrap_or(&identity.provider);
    let url = sy_access::gateway::endpoint(dir, service)
        .ok_or_else(|| format!("no MCP server is known for {service}; name it in services.toml"))?;
    // Reach the running process first, so a sign-in isn't wasted on a process that isn't there.
    let mut c = sy_access::client::Client::connect(dir, "sy-access")?;
    let server = mcp_oauth::discover(&url)?;
    let pending = mcp_oauth::begin(&server)?;
    eprintln!(
        "Opening the sign-in page for {id} in your browser.{}\nIf it doesn't open, go to:\n{}\n",
        identity
            .workspace
            .as_deref()
            .map(|w| format!(" Sign in to the workspace {w}."))
            .unwrap_or_default(),
        pending.url
    );
    mcp_oauth::open_browser(&pending.url);
    let grant = mcp_oauth::finish(pending, mcp_oauth::WAIT, now)?;
    let owner = match mcp_oauth::check_owner(&url, identity, &grant.access) {
        Ok(o) => o,
        Err(why) => return Ok((1, format!("{id}: refused: {why}"))),
    };
    let mut params = json!({
        "identity": id,
        "token": grant.access.expose(),
        "expires_at": grant.expires_at,
    });
    if let Some(r) = &grant.refresh {
        params["refresh"] = json!(r.expose());
        params["token_endpoint"] = json!(grant.token_endpoint);
        params["client_id"] = json!(grant.client_id);
        params["resource"] = json!(grant.resource);
    }
    let held = c.call("token.set", params);
    let v = held?;
    Ok((
        0,
        format!(
            "{id}: signed in{}, {}{}.",
            owner
                .map(|o| format!(" ({o})"))
                .unwrap_or_else(|| " (no workspace to check it against)".into()),
            kept_words(&v),
            if v["renews"] == true {
                "; it renews itself"
            } else {
                ""
            }
        ),
    ))
}

/// `sy-access signin <identity> --linear-app <client id>` (L8.11): an app token for Warpcore's
/// Linear mirror, from the client credentials grant with the secret read from stdin. It asks for
/// exactly the mirror's scopes and refuses any other answer (LS29), checks the token against the
/// identity's workspace like a personal sign-in, then hands only the token to the running access
/// process. The secret is dropped after the one request.
#[cfg(unix)]
fn signin_linear_app(
    args: &[String],
    dir: &Path,
    identity: &sy_access::policy::Identity,
    client: &str,
    now: i64,
) -> Result<(u8, String), String> {
    use sy_access::linear_app;
    let id = &identity.id;
    if identity.provider != "linear" {
        return Ok((
            2,
            format!(
                "{id} is a {} identity; --linear-app is for Linear",
                identity.provider
            ),
        ));
    }
    let mut c = sy_access::client::Client::connect(dir, "sy-access")?;
    let mut buf = Vec::new();
    std::io::Read::read_to_end(&mut std::io::stdin(), &mut buf).map_err(|e| e.to_string())?;
    while buf.last().is_some_and(u8::is_ascii_whitespace) {
        buf.pop();
    }
    let secret = sy_access::signin::Secret::new(buf);
    let token_url = flag(args, "--token-url").unwrap_or(linear_app::TOKEN_URL);
    let t = match linear_app::mint(&sy_access::signin::Https, token_url, client, &secret, now) {
        Ok(t) => t,
        Err(why) => return Ok((1, format!("{id}: refused: {why}"))),
    };
    drop(secret);
    if let Some(url) = sy_access::gateway::endpoint(dir, "linear")
        && let Err(why) = sy_access::mcp_oauth::check_owner(&url, identity, &t.access)
    {
        return Ok((1, format!("{id}: refused: {why}")));
    }
    let v = c.call(
        "token.set",
        json!({"identity": id, "token": t.access.expose(), "expires_at": t.expires_at}),
    )?;
    Ok((
        0,
        format!(
            "{id}: app token for Linear, scopes {}{}, {}. Run this again before it expires; it has no refresh token.",
            t.scopes.join(" "),
            t.expires_at
                .map(|e| format!(", expires in {} days", (e - now) / 86_400))
                .unwrap_or_default(),
            kept_words(&v)
        ),
    ))
}

#[cfg(not(unix))]
fn signin_linear_app(
    _: &[String],
    _: &Path,
    _: &sy_access::policy::Identity,
    _: &str,
    _: i64,
) -> Result<(u8, String), String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}

/// `sy-access ssh-key …` (item 7, D209): an SSH key per identity.
/// - `generate <identity>`: a new ed25519 key, its private half kept in the vault (never on disk
///   in plain), its public half printed to add to the identity's account.
/// - `import <identity> --private <file>`: the same for a key you have (no passphrase).
/// - `import <identity> --public <file>`: only the public key, for a key that stays in your own
///   agent (D205's way).
/// - `remove <identity>`; `check <identity>`: signs in to GitHub with only that key and checks
///   the account is the identity's own (S11).
#[cfg(unix)]
fn ssh_key(args: &[String]) -> Result<(u8, String), String> {
    const USE: &str = "sy-access ssh-key generate|import|remove|check <identity> [--private <file> | --public <file>]";
    let (Some(op), Some(id)) = (
        args.get(1).map(String::as_str),
        args.get(2).filter(|a| !a.starts_with("--")),
    ) else {
        return Ok((2, USE.into()));
    };
    let dir = data(args)?;
    let mut c = sy_access::client::Client::connect(&dir, "sy-access")?;
    match op {
        "generate" | "import" => {
            let (private, public) = if op == "generate" {
                let (k, p) = sy_access::ssh::generate(
                    &dir.join(format!("keygen-{}", std::process::id())),
                    id,
                )?;
                (Some(k), p)
            } else if let Some(f) = flag(args, "--private") {
                let (k, p) = sy_access::ssh::read_private(Path::new(f))?;
                (Some(k), p)
            } else if let Some(f) = flag(args, "--public") {
                let p = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
                (None, p.trim().to_owned())
            } else {
                return Ok((2, USE.into()));
            };
            let mut params = json!({"identity": id, "public_key": public});
            if let Some(k) = &private {
                params["private_key"] = json!(k.expose());
            }
            let v = c.call("ssh.keep", params)?;
            let account = daemon::load_policy(&dir)
                .ok()
                .and_then(|p| p.identity(id).and_then(|i| i.account.clone()))
                .unwrap_or_else(|| "its account".into());
            Ok((
                0,
                format!(
                    "{id}: {}; public key at {}.\nAdd this key to {account} (on GitHub: Settings → SSH and GPG keys), then run sy-access ssh-key check {id}:\n{public}",
                    if v["private_kept"] == true {
                        "private key kept in the vault"
                    } else {
                        "the private key stays in your SSH agent"
                    },
                    v["public_key"].as_str().unwrap_or("?"),
                ),
            ))
        }
        "remove" => {
            let v = c.call("ssh.forget", json!({"identity": id}))?;
            Ok((
                0,
                format!(
                    "{id}: {}",
                    if v["private_removed"] == true || v["public_removed"] == true {
                        "SSH key removed"
                    } else {
                        "had no SSH key here"
                    }
                ),
            ))
        }
        "check" => {
            let v = c.call("ssh.session", json!({"identity": id}))?;
            let used = match sy_access::ssh::used(&dir, &v) {
                Ok(u) => u,
                Err(why) => return Ok((1, format!("{id}: refused: {why}"))),
            };
            let mut cmd = std::process::Command::new("ssh");
            cmd.args([
                "-F",
                "none",
                "-o",
                "IdentitiesOnly=yes",
                "-o",
                "BatchMode=yes",
                "-i",
            ])
            .arg(&used.key);
            if let Some(sock) = &used.agent {
                cmd.arg("-o")
                    .arg(format!("IdentityAgent=\"{}\"", sock.display()));
            }
            let out = cmd
                .args(["-T", "git@github.com"])
                .stdin(std::process::Stdio::null())
                .output()
                .map_err(|e| format!("ssh didn't run: {e}"))?;
            let said = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            let want = daemon::load_policy(&dir)?
                .identity(id)
                .and_then(|i| i.account.clone())
                .unwrap_or_default();
            match sy_access::ssh::github_login(&said) {
                Some(login) if login.eq_ignore_ascii_case(&want) => Ok((
                    0,
                    format!("{id}: the key signs in to GitHub as {login}, its own account"),
                )),
                Some(login) => Ok((
                    1,
                    format!(
                        "{id}: refused (S11): the key signs in as {login}, not {want}; remove it from {login}'s keys"
                    ),
                )),
                None => Ok((
                    1,
                    format!("{id}: GitHub didn't accept the key yet: {}", said.trim()),
                )),
            }
        }
        _ => Ok((2, USE.into())),
    }
}

#[cfg(not(unix))]
fn ssh_key(_: &[String]) -> Result<(u8, String), String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}

/// Hands a verified sign-in to the running access process. Returns what happened, in words.
#[cfg(unix)]
fn keep_signed_in(
    dir: &Path,
    id: &str,
    tokens: &sy_access::signin::Tokens,
    ep: &sy_access::signin::Endpoints,
    client_id: Option<&str>,
) -> String {
    let mut params = json!({
        "identity": id,
        "token": tokens.access.expose(),
        "expires_at": tokens.expires_at,
    });
    if let (Some(r), Some(client)) = (&tokens.refresh, client_id) {
        params["refresh"] = json!(r.expose());
        params["token_endpoint"] = json!(format!("{}{}", ep.web, daemon::GITHUB_TOKEN_PATH));
        params["client_id"] = json!(client);
        params["renew_kind"] = json!("github-app");
    }
    let answer = sy_access::client::Client::connect(dir, "sy-access")
        .and_then(|mut c| c.call("token.set", params));
    match answer {
        Ok(v) => format!(
            "{}{}",
            kept_words(&v),
            if v["renews"] == true {
                "; it renews itself"
            } else {
                ""
            }
        ),
        Err(e) => format!("not kept: the access process didn't take it ({e})"),
    }
}

#[cfg(not(unix))]
fn keep_signed_in(
    _: &Path,
    _: &str,
    _: &sy_access::signin::Tokens,
    _: &sy_access::signin::Endpoints,
    _: Option<&str>,
) -> String {
    "not kept: the access process isn't built for Windows yet (item 17)".into()
}

/// How `token.set`'s answer says where the token went.
#[cfg(unix)]
fn kept_words(v: &serde_json::Value) -> String {
    match (v["until"].as_str(), v["not_kept"].as_str()) {
        (Some("you clear it"), _) => "kept by the access process until you clear it".into(),
        (_, Some(why)) => {
            format!("held in memory until the access process stops (not kept: {why})")
        }
        _ => "held in memory until the access process stops".into(),
    }
}

#[cfg(not(unix))]
fn signin_mcp(
    _: &[String],
    _: &Path,
    _: &sy_access::policy::Identity,
    _: i64,
) -> Result<(u8, String), String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}

/// `sy-access token set|clear <identity>` (item 12): hands a token to the running access process
/// for an identity `gh` can't serve (a Linear workspace, say), read from stdin. The process keeps
/// it in its vault (item 6) when the policy names the identity; never printed.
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
            let v = c.call(
                "token.set",
                json!({"identity": id, "token": secret.expose()}),
            )?;
            Ok((0, format!("{id}: token {}", kept_words(&v))))
        }
        _ => Ok((2, "sy-access token set|clear <identity>".into())),
    }
}

#[cfg(not(unix))]
fn token(_: &[String]) -> Result<(u8, String), String> {
    Err("the access process isn't built for Windows yet (item 17)".into())
}
