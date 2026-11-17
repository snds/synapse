//! L5.14: what the phone web app needs from the relay. The relay serves the app's built files, so a
//! scanned QR opens it from the relay; and a hub's frame for the phone, left through the
//! `Mailbox` seam with a push kind, pushes only that kind and a count. All on loopback, offline.

mod common;

use std::io::{Read, Write};
use std::net::TcpStream;

use common::{Browser, FakePush, dev, relay_with, workspace};
use sy_hub::links::Mailbox;
use sy_relay::proto::PushNote;

/// A plain GET on loopback: the status, the headers and the body.
fn get(url: &str, path: &str) -> (u16, String, Vec<u8>) {
    let addr = url.trim_start_matches("http://");
    let mut s = TcpStream::connect(addr).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).unwrap();
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&buf[..split]).to_string();
    let code = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    let mut body = buf[split + 4..].to_vec();
    // tiny_http may answer chunked; read the chunks.
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut out = Vec::new();
        let mut rest = body.as_slice();
        loop {
            let nl = rest.windows(2).position(|w| w == b"\r\n").unwrap();
            let n = usize::from_str_radix(std::str::from_utf8(&rest[..nl]).unwrap().trim(), 16)
                .unwrap();
            if n == 0 {
                break;
            }
            out.extend_from_slice(&rest[nl + 2..nl + 2 + n]);
            rest = &rest[nl + 2 + n + 2..];
        }
        body = out;
    }
    (code, head.to_ascii_lowercase(), body)
}

#[test]
fn the_relay_serves_the_phone_web_app_and_nothing_outside_it() {
    let site = tempfile::tempdir().unwrap();
    std::fs::write(
        site.path().join("index.html"),
        "<!doctype html><title>app</title>",
    )
    .unwrap();
    std::fs::write(site.path().join("sw.js"), "self.x = 1").unwrap();
    std::fs::write(site.path().join(".env"), "SECRET=1").unwrap();
    std::fs::create_dir(site.path().join("assets")).unwrap();
    std::fs::write(site.path().join("assets/app-1a2b.js"), "console.log(1)").unwrap();
    let outside = site.path().parent().unwrap().join("outside.txt");
    std::fs::write(&outside, "outside").unwrap();
    let dir = site.path().to_path_buf();
    let (_d, relay) = relay_with(move |c| c.pwa = Some(dir));
    let url = relay.url();

    // A QR's link and the app's own routes get the page; the secret after `#` never reaches here.
    for p in ["/", "/pair", "/sessions", "/pair?x=1"] {
        let (code, head, body) = get(&url, p);
        assert_eq!(code, 200, "{p}");
        assert!(head.contains("content-type: text/html"), "{p}: {head}");
        assert!(head.contains("cache-control: no-cache"));
        assert!(String::from_utf8_lossy(&body).contains("<title>app</title>"));
    }
    let (code, head, _) = get(&url, "/assets/app-1a2b.js");
    assert_eq!(code, 200);
    assert!(
        head.contains("text/javascript") && head.contains("immutable"),
        "{head}"
    );
    let (code, head, _) = get(&url, "/sw.js");
    assert_eq!(code, 200);
    assert!(head.contains("no-cache"));
    // Nothing hidden, nothing outside, nothing of an unknown kind.
    for p in [
        "/.env",
        "/../outside.txt",
        "/assets/../../outside.txt",
        "/%2e%2e/outside.txt",
        "/x.exe",
        "/assets//app-1a2b.js",
    ] {
        assert_eq!(get(&url, p).0, 404, "{p}");
    }
    // The API is still the API.
    let (code, head, _) = get(&url, "/v1/about");
    assert_eq!(code, 200);
    assert!(head.contains("application/json"));
    // A relay with no app set serves none.
    let (_e, bare) = relay_with(|_| {});
    assert_ne!(get(&bare.url(), "/pair").0, 200);
}

#[test]
fn a_hubs_frame_for_the_phone_pushes_only_a_kind_and_a_count() {
    let push = FakePush::start();
    let (_d, relay) = relay_with(|_| {});
    let (desk, phone) = (dev(), dev());
    let cs = workspace(&relay.url(), &[&desk, &phone]);
    let browser = Browser::new();
    cs[1]
        .subscribe(&browser.subscription(&format!("http://{}/push/p1", push.addr)))
        .unwrap();
    let frame = desk.seal_for(
        &phone,
        br#"{"asks":[{"title":"Change the figma-use skill"}]}"#,
    );
    // Through the hub's seam: `put` pushes nothing, `put_notify` pushes the kind.
    Mailbox::put(&cs[0], &phone.id, &frame).unwrap();
    Mailbox::put_notify(&cs[0], &phone.id, &frame, "approval").unwrap();
    let got = push.wait_for(1);
    assert_eq!(got.len(), 1);
    let note: PushNote = serde_json::from_slice(&browser.read(&got[0])).unwrap();
    assert_eq!(note.kind, "approval");
    assert!(note.count >= 1);
    assert!(!String::from_utf8_lossy(&got[0].body).contains("figma"));
}
