//! L5.11: linking a desktop to a home relay (D270). The link code, linking from the local network
//! with no step for the person, the background sign-in with the device key, the pinned relay
//! identity, a moved relay, a second device that needs pairing, and the container's health check.
//! All on loopback, offline.

mod common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::{Dev, dev, relay_with, status};
use sy_hub::links::RelayKind;
use sy_relay::client::{Client, url_ok};
use sy_relay::link::{self, LinkRecord, LinkState, Pasted};
use sy_relay::proto;

fn connect(d: &Dev) -> impl Fn(&str) -> Result<Client, String> + '_ {
    move |url: &str| Ok(d.client(url))
}

/// A raw GET, so a test can add the headers a tunnel would.
fn get(url: &str, path: &str, extra: &str) -> (u16, String) {
    let addr = url.trim_start_matches("http://");
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(s, "GET {path} HTTP/1.0\r\nHost: x\r\n{extra}\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let code = out
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap();
    let body = out.split("\r\n\r\n").nth(1).unwrap_or_default().to_owned();
    (code, body)
}

fn info(url: &str, extra: &str) -> proto::LinkInfo {
    let (code, body) = get(url, "/v1/link", extra);
    assert_eq!(code, 200);
    serde_json::from_str(&body).unwrap()
}

#[test]
fn a_new_home_relay_links_only_with_its_code_from_afar() {
    // Loopback doesn't count as the local network here, as on a real server.
    let (d, relay) = relay_with(|c| c.hosted = false);
    let code = relay.link_code().unwrap().to_owned();
    assert_eq!(code.len(), 20);
    let i = link::probe(&relay.url()).unwrap();
    assert_eq!(
        (i.kind.as_str(), i.linked, i.nearby),
        ("home", false, false)
    );
    assert_eq!(i.relay, relay.push_key());

    let (a, b) = (dev(), dev());
    let ca = a.client(&relay.url());
    assert_eq!(status(&ca.create(None).unwrap_err()), 403);
    assert_eq!(status(&ca.create(Some("WRONGCODE0")).unwrap_err()), 403);
    // Typed in lower case with dashes, as a person might.
    let typed = code
        .to_lowercase()
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join("-");
    let ws = ca.create(Some(&typed)).unwrap();
    assert!(link::probe(&relay.url()).unwrap().linked);
    // Linked: the code is spent, and no second workspace can be made, even with it.
    let cb = b.client(&relay.url());
    assert_eq!(status(&cb.create(Some(&code)).unwrap_err()), 409);
    assert_eq!(status(&cb.create(None).unwrap_err()), 409);
    // The owner's device signs in to its workspace.
    ca.in_workspace(&ws).usage().unwrap();

    // After a restart the relay remembers it is linked and shows no code.
    let cfg = sy_relay::server::Config {
        data: d.path().to_path_buf(),
        listen: "127.0.0.1:0".parse().unwrap(),
        hosted: false,
        ..sy_relay::server::Config::default()
    };
    drop(relay);
    let again = sy_relay::server::Relay::start(cfg).unwrap();
    assert!(again.link_code().is_none());
    assert!(link::probe(&again.url()).unwrap().linked);
}

#[test]
fn the_code_survives_a_restart_and_the_operator_can_set_it() {
    let (d, relay) = relay_with(|c| c.hosted = false);
    let first = relay.link_code().unwrap().to_owned();
    drop(relay);
    let mut cfg = common::config(d.path());
    cfg.hosted = false;
    let again = sy_relay::server::Relay::start(cfg.clone()).unwrap();
    assert_eq!(again.link_code(), Some(first.as_str()));
    drop(again);
    cfg.invite = Some("my-own-code-42".to_owned());
    let own = sy_relay::server::Relay::start(cfg.clone()).unwrap();
    assert_eq!(own.link_code(), Some("MYOWNCODE42"));
    drop(own);
    cfg.invite = Some("short".to_owned());
    assert!(sy_relay::server::Relay::start(cfg).is_err());
}

#[test]
fn from_the_local_network_it_links_with_nothing_to_do_and_signs_in_by_itself() {
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
        c.public_url = Some("https://relay.example.com".to_owned());
    });
    let a = dev();
    let hub = a.dir.path();
    assert!(link::probe(&relay.url()).unwrap().nearby);

    let s = link::connect_home(hub, &[relay.url()], None, &connect(&a)).unwrap();
    let LinkState::Linked {
        workspace, kind, ..
    } = &s
    else {
        panic!("{s:?}")
    };
    assert_eq!(*kind, RelayKind::Home);
    let rec = link::load(hub).unwrap().unwrap();
    assert_eq!(&rec.workspace, workspace);
    assert_eq!(rec.relay, relay.push_key());
    // It learned the address from outside, for when the desktop is away from home.
    assert_eq!(
        rec.urls,
        vec![relay.url(), "https://relay.example.com".to_owned()]
    );
    // The record holds no secret.
    let text = std::fs::read_to_string(hub.join(link::RECORD)).unwrap();
    assert!(!text.contains(&a.secret_hex()));

    // Next start: the background sign-in, nothing found or asked.
    assert!(matches!(
        link::connect_home(hub, &[], None, &connect(&a)).unwrap(),
        LinkState::Linked { .. }
    ));
    assert!(!link::probe(&relay.url()).unwrap().nearby);
}

#[test]
fn a_tunnel_or_proxy_never_counts_as_the_local_network() {
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
    });
    assert!(info(&relay.url(), "").nearby);
    for h in [
        "CF-Connecting-IP: 203.0.113.9\r\n",
        "Cf-Ray: abc\r\n",
        "X-Forwarded-For: 203.0.113.9\r\n",
        "X-Forwarded-Proto: https\r\n",
        "Forwarded: for=203.0.113.9\r\n",
        "X-Real-IP: 203.0.113.9\r\n",
        "Tailscale-User-Login: x@example.com\r\n",
        "Via: 1.1 proxy\r\n",
    ] {
        assert!(!info(&relay.url(), h).nearby, "{h}");
    }
}

#[test]
fn with_the_window_closed_it_asks_for_the_code_then_links() {
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
        c.lan_link_secs = 0;
    });
    let a = dev();
    let hub = a.dir.path();
    let url = relay.url();
    assert_eq!(
        link::connect_home(hub, std::slice::from_ref(&url), None, &connect(&a)).unwrap(),
        LinkState::NeedsCode { url: url.clone() }
    );
    assert_eq!(
        link::connect_home(
            hub,
            std::slice::from_ref(&url),
            Some("NOTTHECODE"),
            &connect(&a)
        )
        .unwrap(),
        LinkState::NeedsCode { url: url.clone() }
    );
    assert!(link::load(hub).unwrap().is_none());
    // The person pastes what the server's log shows.
    let p = link::parse_pasted(&format!("{url}#code={}", relay.link_code().unwrap()));
    assert_eq!(p.url.as_deref(), Some(url.as_str()));
    let s = link::connect_home(hub, &[p.url.unwrap()], p.code.as_deref(), &connect(&a)).unwrap();
    assert!(matches!(s, LinkState::Linked { .. }), "{s:?}");
}

#[test]
fn a_second_device_needs_a_trusted_device_then_signs_in_by_itself() {
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
    });
    let (a, b) = (dev(), dev());
    link::connect_home(a.dir.path(), &[relay.url()], None, &connect(&a)).unwrap();
    // B finds the relay, but it belongs to A's workspace: pairing, not linking.
    assert_eq!(
        link::connect_home(b.dir.path(), &[relay.url()], None, &connect(&b)).unwrap(),
        LinkState::NeedsTrustedDevice { url: relay.url() }
    );
    // Pairing (L5.13): A admits B's key and hands over the link.
    let rec = link::load(a.dir.path()).unwrap().unwrap();
    a.client(&relay.url())
        .in_workspace(&rec.workspace)
        .admit(&b.id, &b.public)
        .unwrap();
    link::adopt(
        b.dir.path(),
        LinkRecord {
            linked_at: 0,
            ..rec.clone()
        },
    )
    .unwrap();
    assert!(matches!(
        link::connect_home(b.dir.path(), &[], None, &connect(&b)).unwrap(),
        LinkState::Linked { .. }
    ));
    // Removed (L5.18): B is refused and needs a trusted device again.
    a.client(&relay.url())
        .in_workspace(&rec.workspace)
        .remove(&b.id)
        .unwrap();
    assert_eq!(
        link::connect_home(b.dir.path(), &[], None, &connect(&b)).unwrap(),
        LinkState::NeedsTrustedDevice { url: relay.url() }
    );
}

#[test]
fn another_relay_at_a_saved_address_is_never_signed_in_to() {
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
    });
    let a = dev();
    let hub = a.dir.path();
    link::connect_home(hub, &[relay.url()], None, &connect(&a)).unwrap();
    let mut rec = link::load(hub).unwrap().unwrap();
    rec.relay = "a-different-relay".to_owned();
    link::save(hub, &rec).unwrap();
    assert_eq!(
        link::connect_home(hub, &[], None, &connect(&a)).unwrap(),
        LinkState::RelayChanged { url: relay.url() }
    );
}

#[test]
fn a_relay_that_moved_is_found_again_by_its_identity() {
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
    });
    let a = dev();
    let hub = a.dir.path();
    link::connect_home(hub, &[relay.url()], None, &connect(&a)).unwrap();
    let mut rec = link::load(hub).unwrap().unwrap();
    // The saved address no longer answers (the server got a new address).
    let dead = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    rec.urls = vec![dead.clone()];
    link::save(hub, &rec).unwrap();
    // The sweep finds it at its address now: same identity, so it signs in.
    let s = link::connect_home(hub, &[relay.url()], None, &connect(&a)).unwrap();
    assert!(
        matches!(s, LinkState::Linked { ref url, .. } if *url == relay.url()),
        "{s:?}"
    );
    assert_eq!(link::load(hub).unwrap().unwrap().urls[0], relay.url());
    // Nothing answers at all.
    rec.urls = vec![dead];
    link::save(hub, &rec).unwrap();
    assert_eq!(
        link::connect_home(hub, &[], None, &connect(&a)).unwrap(),
        LinkState::Unreachable
    );
}

#[test]
fn two_new_relays_nearby_are_never_picked_silently() {
    let (_d, r1) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
    });
    let (_e, r2) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
    });
    let a = dev();
    let s = link::connect_home(a.dir.path(), &[r1.url(), r2.url()], None, &connect(&a)).unwrap();
    assert_eq!(
        s,
        LinkState::Several {
            urls: vec![r1.url(), r2.url()]
        }
    );
    assert!(link::load(a.dir.path()).unwrap().is_none());
}

#[test]
fn settings_can_choose_the_hosted_relay_instead() {
    let (_d, hosted) = relay_with(|_| {});
    let (_e, home) = relay_with(|c| {
        c.hosted = false;
        c.lan_loopback = true;
    });
    let a = dev();
    let hub = a.dir.path();
    let i = link::probe(&hosted.url()).unwrap();
    assert_eq!(
        (i.kind.as_str(), i.linked, i.nearby),
        ("hosted", false, false)
    );
    assert!(hosted.link_code().is_none());
    // A hosted relay is never linked as a home one, nor the reverse.
    assert!(link::link_home(hub, &hosted.url(), &i, None, &connect(&a)).is_err());
    assert!(link::connect_hosted(hub, &home.url(), None, &connect(&a)).is_err());

    let s = link::connect_hosted(hub, &hosted.url(), None, &connect(&a)).unwrap();
    assert!(
        matches!(
            s,
            LinkState::Linked {
                kind: RelayKind::Hosted,
                ..
            }
        ),
        "{s:?}"
    );
    // Signed in again with nothing made.
    let again = link::connect_hosted(hub, &hosted.url(), None, &connect(&a)).unwrap();
    assert_eq!(s, again);
    // Switching to self-hosted forgets the hosted link first.
    assert!(link::forget(hub).unwrap());
    assert!(matches!(
        link::connect_home(hub, &[home.url()], None, &connect(&a)).unwrap(),
        LinkState::Linked {
            kind: RelayKind::Home,
            ..
        }
    ));
    // The linked record gives the transport its relay route.
    let rec = link::load(hub).unwrap().unwrap();
    let route = link::relay_link(&rec, &rec.urls[0], &connect(&a)).unwrap();
    assert_eq!(route.kind(), RelayKind::Home);
}

#[test]
fn pasted_addresses_and_codes_are_read_as_people_type_them() {
    let p = |s: &str| link::parse_pasted(s);
    assert_eq!(
        p("abcd-efgh-jkmn-pqrs-tvwx"),
        Pasted {
            url: None,
            code: Some("ABCDEFGHJKMNPQRSTVWX".to_owned())
        }
    );
    assert_eq!(
        p("192.168.1.20").url.as_deref(),
        Some("http://192.168.1.20:18787")
    );
    assert_eq!(
        p("tower.local:9000").url.as_deref(),
        Some("http://tower.local:9000")
    );
    assert_eq!(
        p("relay.example.com").url.as_deref(),
        Some("https://relay.example.com")
    );
    let both = p(" https://relay.example.com/#code=ABCD-EFGH-JKMN \n");
    assert_eq!(both.url.as_deref(), Some("https://relay.example.com"));
    assert_eq!(both.code.as_deref(), Some("ABCDEFGHJKMN"));
    // Plain HTTP to the internet is never accepted.
    assert_eq!(p("http://203.0.113.9:18787").url, None);
    assert_eq!(p("").url, None);

    assert_eq!(url_ok("http://10.0.0.4:18787"), Ok(true));
    assert_eq!(url_ok("http://[fd00::4]:18787"), Ok(true));
    assert_eq!(url_ok("http://[::1]:18787"), Ok(true));
    assert_eq!(url_ok("https://relay.example.com"), Ok(false));
    for bad in [
        "http://203.0.113.9",
        "http://example.com",
        "http://evil.local.example.com",
        "http://[2001:db8::1]",
        "ftp://10.0.0.4",
    ] {
        assert!(url_ok(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_lan_sweep_finds_open_ports_and_skips_public_networks() {
    assert!(link::lan_sweep("203.0.113.9".parse().unwrap(), 18787).is_empty());
    // A private /24 with nothing on an unused port finds nothing, quickly.
    let t = Instant::now();
    let found = link::lan_sweep("10.255.255.1".parse().unwrap(), 1);
    assert!(found.is_empty());
    assert!(t.elapsed() < Duration::from_secs(10));
}

/// The container's health check, and the code in the log: the real program, as the image runs it.
#[test]
fn the_program_checks_its_own_health_and_logs_the_link_code() {
    let bin = env!("CARGO_BIN_EXE_sy-relay");
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let listen = format!("127.0.0.1:{port}");
    let health = || {
        Command::new(bin)
            .args(["--health", "--listen", &listen])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    };
    assert!(!health(), "nothing is running yet");
    let data = tempfile::tempdir().unwrap();
    let mut child = Command::new(bin)
        .env("SY_RELAY_HOME", "1")
        .env("SY_RELAY_LISTEN", &listen)
        .env("SY_RELAY_DATA", data.path())
        .env("SY_RELAY_PUBLIC_URL", "https://relay.example.com")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let t = Instant::now();
    while !health() {
        assert!(
            t.elapsed() < Duration::from_secs(20),
            "never became healthy"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let i = link::probe(&format!("http://{listen}")).unwrap();
    assert_eq!(i.public_url.as_deref(), Some("https://relay.example.com"));
    child.kill().unwrap();
    let mut log = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut log)
        .unwrap();
    let _ = child.wait();
    assert!(log.contains("home relay answering"), "{log}");
    let shown = log.split("link code: ").nth(1).unwrap().trim();
    assert_eq!(shown.len(), 24, "{shown}");
    assert_eq!(proto::link_code_norm(shown).len(), 20);
    // A public address that isn't HTTPS is refused before starting.
    let out = Command::new(bin)
        .args([
            "--home",
            "--public-url",
            "http://203.0.113.9",
            "--listen",
            &listen,
        ])
        .env("SY_RELAY_DATA", data.path())
        .output()
        .unwrap();
    assert!(!out.status.success());
}
