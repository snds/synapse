//! `sy-relay`: the Synapse relay as one small program (L5.10). L5.11 puts it in the home-server
//! container. Every setting is a flag or an environment variable, so nothing needs a config file.

use std::path::PathBuf;

use sy_relay::server::{Config, Relay};

const HELP: &str = "sy-relay: the Synapse relay. It stores and forwards sealed frames between your
devices, sends Web Push to your phone, and keeps sealed git bundles. It never sees content.

Usage: sy-relay [options]

  --listen ADDR         where to answer (SY_RELAY_LISTEN, default 0.0.0.0:18787)
  --data DIR            where to keep its database (SY_RELAY_DATA, default ./relay-data)
  --home                a relay on your own server (SY_RELAY_HOME=1); the default is hosted
  --workspace-mb N      the cap on what one workspace holds (SY_RELAY_WORKSPACE_MB, default 256)
  --no-bundles          keep no git bundles at all (SY_RELAY_NO_BUNDLES=1)
  --frames-days N       delete frames nobody took after N days (SY_RELAY_FRAMES_DAYS, default 30)
  --bundles-days N      delete bundles after N days (SY_RELAY_BUNDLES_DAYS, default 90)
  --rate N              requests per minute per address and per device (SY_RELAY_RATE, default 600)
  --invite CODE         ask for this code to make a workspace (SY_RELAY_INVITE)
  --trust-forwarded     read the caller's address from the tunnel's headers (SY_RELAY_TRUST_FORWARDED=1)
  --push-subject S      a mailto: or https: contact for push services (SY_RELAY_PUSH_SUBJECT)
  --public-url URL      a home relay's https:// address from outside, through a tunnel
                        (SY_RELAY_PUBLIC_URL)
  --lan-link-minutes N  how long after start a home relay not linked yet links from the local
                        network with no code; 0 always asks for the code
                        (SY_RELAY_LAN_LINK_MINUTES, default 30)
  --pwa DIR             serve the phone web app's built files from DIR (SY_RELAY_PWA)
  --updates             on a home relay, keep Synapse's own server parts up to date (other
                        products update themselves through their own service apps):
                        check their signed releases, update and roll back (SY_RELAY_UPDATES=1).
                        Off unless turned on; it needs the Docker API (see deploy/README.md)
  --docker ADDR         the Docker API for --updates: tcp://host:port (a socket proxy) or
                        unix:///var/run/docker.sock (SY_RELAY_DOCKER, default the socket)
  --update-health-secs N  how long an updated app has to become healthy before it is rolled
                        back (SY_RELAY_UPDATE_HEALTH_SECS, default 120)
                        For private images, set SY_RELAY_REGISTRY_USER and
                        SY_RELAY_REGISTRY_TOKEN (a read-only token; environment only, never a
                        flag) and SY_RELAY_REGISTRY (default ghcr.io). Sent only on pulls from it
  (env only)            SY_RELAY_SERVICE_APPS: other products' service apps to show in Devices,
                        Home server, read-only: id|http://host:port|https://settings-link, ;-separated
  --sso-issuer URL      single sign-on for the fallback sign-in page, on a home relay: your
                        OpenID Connect provider's issuer, such as Cloudflare Access's
                        (SY_RELAY_SSO_ISSUER). Off unless set
  --sso-client-id ID    this relay's client id there; a public client with PKCE, so there is
                        no secret (SY_RELAY_SSO_CLIENT_ID)
  --sso-allow LIST      who may sign in: emails, or @domain, separated by commas
                        (SY_RELAY_SSO_ALLOW)
  --sso-name NAME       what the sign-in button says (SY_RELAY_SSO_NAME, default from the issuer)
  --sso-redirect URL    the redirect address registered with the provider (SY_RELAY_SSO_REDIRECT,
                        default <--public-url>/v1/signin/sso/callback)
  --release-statement APP VERSION SERVICE IMAGE
                        print the bytes a server app's release signature covers, for CI to sign
  --health              ask the running relay on this machine whether it is well, and exit 0 if
                        so (for a container's health check)

Put TLS in front of it: a tunnel, a proxy or a load balancer.";

fn main() {
    match run() {
        Ok(()) => {}
        Err(e) => {
            eprintln!("sy-relay: {e}");
            std::process::exit(2);
        }
    }
}

fn run() -> Result<(), String> {
    let mut cfg = Config::default();
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let flag = |k: &str| env(k).is_some_and(|v| v != "0" && v != "false");
    let num = |what: &str, v: &str| -> Result<u64, String> {
        v.parse().map_err(|_| format!("{what}: not a number"))
    };
    let mb = 1024 * 1024;
    if let Some(v) = env("SY_RELAY_LISTEN") {
        cfg.listen = v.parse().map_err(|_| format!("{v}: not an address"))?;
    }
    if let Some(v) = env("SY_RELAY_DATA") {
        cfg.data = PathBuf::from(v);
    }
    cfg.hosted = !flag("SY_RELAY_HOME");
    if let Some(v) = env("SY_RELAY_WORKSPACE_MB") {
        cfg.workspace_bytes = num("SY_RELAY_WORKSPACE_MB", &v)? * mb;
    }
    cfg.bundles = !flag("SY_RELAY_NO_BUNDLES");
    if let Some(v) = env("SY_RELAY_FRAMES_DAYS") {
        cfg.frames_days = num("SY_RELAY_FRAMES_DAYS", &v)?;
    }
    if let Some(v) = env("SY_RELAY_BUNDLES_DAYS") {
        cfg.bundles_days = num("SY_RELAY_BUNDLES_DAYS", &v)?;
    }
    if let Some(v) = env("SY_RELAY_RATE") {
        cfg.requests_per_minute = num("SY_RELAY_RATE", &v)?;
    }
    cfg.invite = env("SY_RELAY_INVITE");
    cfg.trust_forwarded = flag("SY_RELAY_TRUST_FORWARDED");
    if let Some(v) = env("SY_RELAY_PUSH_SUBJECT") {
        cfg.push_subject = v;
    }
    cfg.public_url = env("SY_RELAY_PUBLIC_URL");
    cfg.pwa = env("SY_RELAY_PWA").map(PathBuf::from);
    if let Some(v) = env("SY_RELAY_LAN_LINK_MINUTES") {
        cfg.lan_link_secs = num("SY_RELAY_LAN_LINK_MINUTES", &v)? * 60;
    }
    let mut sso_issuer = env("SY_RELAY_SSO_ISSUER");
    let mut sso_client = env("SY_RELAY_SSO_CLIENT_ID");
    let mut sso_allow = env("SY_RELAY_SSO_ALLOW");
    let mut sso_name = env("SY_RELAY_SSO_NAME");
    let mut sso_redirect = env("SY_RELAY_SSO_REDIRECT");
    let mut health = false;
    let mut updates = flag("SY_RELAY_UPDATES");
    let mut docker = env("SY_RELAY_DOCKER").unwrap_or_else(|| "unix:///var/run/docker.sock".into());
    let mut update_settings = sy_relay::updates::Settings::default();
    // Other products' service apps, shown read-only (X15e): `id|http://host:port[|https link]`, `;` apart.
    if let Some(v) = env("SY_RELAY_SERVICE_APPS") {
        cfg.service_apps = sy_relay::updates::views::parse(&v)?;
    }
    if let Some(v) = env("SY_RELAY_UPDATE_HEALTH_SECS") {
        update_settings.health_wait =
            std::time::Duration::from_secs(num("SY_RELAY_UPDATE_HEALTH_SECS", &v)?);
    }

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--listen" => {
                let v = value()?;
                cfg.listen = v.parse().map_err(|_| format!("{v}: not an address"))?;
            }
            "--data" => cfg.data = PathBuf::from(value()?),
            "--home" => cfg.hosted = false,
            "--workspace-mb" => cfg.workspace_bytes = num(&a, &value()?)? * mb,
            "--no-bundles" => cfg.bundles = false,
            "--frames-days" => cfg.frames_days = num(&a, &value()?)?,
            "--bundles-days" => cfg.bundles_days = num(&a, &value()?)?,
            "--rate" => cfg.requests_per_minute = num(&a, &value()?)?,
            "--invite" => cfg.invite = Some(value()?),
            "--trust-forwarded" => cfg.trust_forwarded = true,
            "--push-subject" => cfg.push_subject = value()?,
            "--public-url" => cfg.public_url = Some(value()?),
            "--pwa" => cfg.pwa = Some(PathBuf::from(value()?)),
            "--lan-link-minutes" => cfg.lan_link_secs = num(&a, &value()?)? * 60,
            "--health" => health = true,
            "--sso-issuer" => sso_issuer = Some(value()?),
            "--sso-client-id" => sso_client = Some(value()?),
            "--sso-allow" => sso_allow = Some(value()?),
            "--sso-name" => sso_name = Some(value()?),
            "--sso-redirect" => sso_redirect = Some(value()?),
            "--updates" => updates = true,
            "--docker" => docker = value()?,
            "--update-health-secs" => {
                update_settings.health_wait = std::time::Duration::from_secs(num(&a, &value()?)?);
            }
            "--release-statement" => {
                let mut four = Vec::new();
                for _ in 0..4 {
                    four.push(
                        args.next()
                            .ok_or("--release-statement needs APP VERSION SERVICE IMAGE")?,
                    );
                }
                sy_relay::updates::release::image_ok(&four[3])?;
                print!(
                    "{}",
                    sy_relay::updates::release::statement(&four[0], &four[1], &four[2], &four[3])
                );
                return Ok(());
            }
            other => return Err(format!("{other}: not an option (see --help)")),
        }
    }
    if health {
        return check_health(cfg.listen);
    }
    if let Some(u) = &cfg.public_url {
        sy_relay::client::url_ok(u).map_err(|e| format!("--public-url: {e}"))?;
    }
    if let Some(issuer) = sso_issuer {
        let redirect = match (sso_redirect, &cfg.public_url) {
            (Some(r), _) => r,
            (None, Some(u)) => format!("{}{}", u.trim_end_matches('/'), sy_relay::signin::CALLBACK),
            (None, None) => {
                return Err("--sso-issuer needs --public-url or --sso-redirect".to_owned());
            }
        };
        let cloudflare = issuer.contains(".cloudflareaccess.com");
        cfg.sso = Some(sy_relay::signin::Sso {
            name: sso_name.unwrap_or_else(|| {
                if cloudflare {
                    "Cloudflare Access".to_owned()
                } else {
                    "single sign-on".to_owned()
                }
            }),
            issuer,
            client_id: sso_client.ok_or("--sso-issuer needs --sso-client-id")?,
            allow: sso_allow
                .ok_or("--sso-issuer needs --sso-allow")?
                .split(',')
                .map(|a| a.trim().to_owned())
                .filter(|a| !a.is_empty())
                .collect(),
            redirect,
        });
    }
    if updates {
        if cfg.hosted {
            return Err("--updates is for a home relay (--home)".into());
        }
        let at = sy_relay::updates::docker::Address::parse(&docker)?;
        let mut engine = sy_relay::updates::docker::Docker::new(at);
        // A registry sign-in, for private images. Read from the environment only, so the token
        // never shows in the process list.
        match (
            env("SY_RELAY_REGISTRY_USER"),
            env("SY_RELAY_REGISTRY_TOKEN"),
        ) {
            (Some(user), Some(token)) => {
                let host = env("SY_RELAY_REGISTRY").unwrap_or_else(|| "ghcr.io".into());
                engine = engine.with_registry_auth(sy_relay::updates::docker::RegistryAuth::new(
                    &host, &user, &token,
                )?);
            }
            (None, None) => {}
            _ => {
                return Err(
                    "SY_RELAY_REGISTRY_USER and SY_RELAY_REGISTRY_TOKEN go together".into(),
                );
            }
        }
        cfg.updates = Some(sy_relay::updates::Helper::new(
            update_settings,
            Box::new(engine),
        ));
    }
    let relay = Relay::start(cfg.clone())?;
    eprintln!(
        "sy-relay: {} relay answering on {}, data in {}",
        if cfg.hosted { "hosted" } else { "home" },
        relay.address(),
        cfg.data.display()
    );
    if cfg.updates.is_some() {
        eprintln!(
            "sy-relay: the update helper is on, using the Docker API at {docker}. It updates only \
             containers labelled org.snds.update.app."
        );
    }
    if let Some(code) = relay.link_code() {
        let grouped: Vec<&str> = code
            .as_bytes()
            .chunks(4)
            .filter_map(|c| std::str::from_utf8(c).ok())
            .collect();
        eprintln!(
            "sy-relay: not linked yet. Open Synapse on a computer on the same network and it links \
             by itself. Elsewhere, Synapse asks for this link code: {}",
            grouped.join("-")
        );
    }
    relay.wait();
    Ok(())
}

/// The container's health check: `GET /healthz` on this machine. The image has no shell or curl.
fn check_health(listen: std::net::SocketAddr) -> Result<(), String> {
    use std::io::{Read, Write};
    let mut at = listen;
    if at.ip().is_unspecified() {
        at.set_ip(if at.is_ipv4() {
            std::net::Ipv4Addr::LOCALHOST.into()
        } else {
            std::net::Ipv6Addr::LOCALHOST.into()
        });
    }
    let wait = std::time::Duration::from_secs(3);
    let mut s = std::net::TcpStream::connect_timeout(&at, wait)
        .map_err(|e| format!("not answering on {at}: {e}"))?;
    s.set_read_timeout(Some(wait)).map_err(|e| e.to_string())?;
    s.write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n")
        .map_err(|e| e.to_string())?;
    let mut answer = Vec::new();
    let _ = s.take(4096).read_to_end(&mut answer);
    let text = String::from_utf8_lossy(&answer);
    let status_ok = text
        .lines()
        .next()
        .is_some_and(|l| l.split_whitespace().nth(1) == Some("200"));
    if status_ok && text.contains("\"ok\":true") {
        Ok(())
    } else {
        Err(format!("{at} answered, but not well"))
    }
}
