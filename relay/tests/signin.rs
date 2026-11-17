//! L5.16 (D260, LS16): the fallback sign-in page's side on a real relay on loopback, against a
//! local fake OpenID Connect provider (never a real one).
//!
//! - Single sign-on: the authorization-code flow with PKCE, end to end. The phone's sign-in
//!   request then reaches the desktop, which answers it; the four words match and the phone joins
//!   with a scoped key. A wrong person, a replayed or unknown `state`, and a token for another app
//!   are refused, and each counts.
//! - A paired device hands on a request it scanned.
//! - The recovery kit: the live kit's fleet key signs in, with or without the workspace named; a
//!   kit for a retired fleet key is refused.
//! - Ten failed attempts lock sign-in from that address, even for a good kit, for a while.

mod common;

use std::collections::HashMap;
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use common::{dev, relay_with, status};
use sha2::{Digest, Sha256};
use sy_hub::device_key::DeviceKey;
use sy_hub::kit;
use sy_hub::pair::{self, Answer, HelloBody, Offer, Request, Stage};
use sy_hub::registry::now;
use sy_hub::roster::{self, Scope};
use sy_hub::steady;
use sy_relay::client::{Client, PairBox};
use sy_relay::recover;
use sy_relay::signin::{self, Sso, SsoStatus};
use tiny_http::{Header, Response, Server};

const CLIENT: &str = "synapse-relay";

/// The fake provider's codes: code -> (PKCE challenge, nonce, redirect).
type Codes = HashMap<String, (String, String, String)>;

fn b64u() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
}

/// A fake OpenID Connect provider on loopback. It hands out a code bound to the PKCE challenge
/// and the nonce, and trades it for an ID token only with the matching verifier.
struct FakeIdp {
    issuer: String,
    /// Who signs in next.
    email: Arc<Mutex<String>>,
    /// What the next ID token's audience is.
    aud: Arc<Mutex<String>>,
    /// The verifiers the token endpoint was given, and whether each matched.
    redeemed: Arc<Mutex<Vec<bool>>>,
    _server: Arc<Server>,
}

fn fake_idp() -> FakeIdp {
    let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
    let addr = server.server_addr().to_ip().unwrap();
    let issuer = format!("http://{addr}");
    let email = Arc::new(Mutex::new("sean@example.com".to_owned()));
    let aud = Arc::new(Mutex::new(CLIENT.to_owned()));
    let redeemed = Arc::new(Mutex::new(Vec::new()));
    // code -> (challenge, nonce, redirect)
    let codes: Arc<Mutex<Codes>> = Arc::default();
    {
        let (server, issuer, email, aud, redeemed) = (
            server.clone(),
            issuer.clone(),
            email.clone(),
            aud.clone(),
            redeemed.clone(),
        );
        std::thread::spawn(move || {
            let mut n = 0u32;
            for mut req in server.incoming_requests() {
                let url = req.url().to_owned();
                let (path, query) = url.split_once('?').unwrap_or((&url, ""));
                let q: HashMap<String, String> = signin::parse_query(query).into_iter().collect();
                let json = |v: serde_json::Value| {
                    Response::from_data(v.to_string()).with_header(
                        Header::from_bytes("Content-Type", "application/json").unwrap(),
                    )
                };
                match path {
                    "/.well-known/openid-configuration" => {
                        let _ = req.respond(json(serde_json::json!({
                            "issuer": issuer,
                            "authorization_endpoint": format!("{issuer}/authorize"),
                            "token_endpoint": format!("{issuer}/token"),
                        })));
                    }
                    "/authorize" => {
                        assert_eq!(q["response_type"], "code");
                        assert_eq!(q["client_id"], CLIENT);
                        assert_eq!(q["code_challenge_method"], "S256");
                        assert!(q["scope"].contains("openid"));
                        n += 1;
                        let code = format!("code-{n}");
                        codes.lock().unwrap().insert(
                            code.clone(),
                            (
                                q["code_challenge"].clone(),
                                q["nonce"].clone(),
                                q["redirect_uri"].clone(),
                            ),
                        );
                        let to = format!(
                            "{}?{}",
                            q["redirect_uri"],
                            signin::form(&[("code", &code), ("state", &q["state"])])
                        );
                        let _ = req.respond(
                            Response::empty(302)
                                .with_header(Header::from_bytes("Location", to).unwrap()),
                        );
                    }
                    "/token" => {
                        let mut body = String::new();
                        req.as_reader().read_to_string(&mut body).unwrap();
                        let f: HashMap<String, String> =
                            signin::parse_query(&body).into_iter().collect();
                        let Some((challenge, nonce, redirect)) =
                            codes.lock().unwrap().remove(&f["code"])
                        else {
                            let _ = req.respond(
                                json(serde_json::json!({"error": "invalid_grant"}))
                                    .with_status_code(400),
                            );
                            continue;
                        };
                        // PKCE: the verifier must hash to the challenge. No client secret.
                        let ok = b64u().encode(Sha256::digest(f["code_verifier"].as_bytes()))
                            == challenge
                            && f["client_id"] == CLIENT
                            && f["redirect_uri"] == redirect
                            && f["grant_type"] == "authorization_code"
                            && !f.contains_key("client_secret");
                        redeemed.lock().unwrap().push(ok);
                        if !ok {
                            let _ = req.respond(
                                json(serde_json::json!({"error": "invalid_grant"}))
                                    .with_status_code(400),
                            );
                            continue;
                        }
                        let claims = serde_json::json!({
                            "iss": issuer,
                            "aud": *aud.lock().unwrap(),
                            "sub": "u-1",
                            "email": *email.lock().unwrap(),
                            "email_verified": true,
                            "nonce": nonce,
                            "iat": now(),
                            "exp": now() + 300,
                        });
                        let jwt = format!(
                            "{}.{}.c2ln",
                            b64u().encode(br#"{"alg":"RS256","typ":"JWT"}"#),
                            b64u().encode(claims.to_string())
                        );
                        let _ = req.respond(json(serde_json::json!({
                            "access_token": "at",
                            "token_type": "Bearer",
                            "id_token": jwt,
                        })));
                    }
                    _ => {
                        let _ = req.respond(Response::empty(404));
                    }
                }
            }
        });
    }
    FakeIdp {
        issuer,
        email,
        aud,
        redeemed,
        _server: server,
    }
}

fn free_port() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

/// A home relay with single sign-on through `idp`, linked to a desktop's workspace.
fn sso_relay(
    idp: &FakeIdp,
) -> (
    tempfile::TempDir,
    sy_relay::server::Relay,
    common::Dev,
    String,
) {
    let at = free_port();
    let (d, relay) = relay_with(|c| {
        c.listen = at;
        c.hosted = false;
        c.lan_loopback = true;
        c.sso = Some(Sso {
            name: "Cloudflare Access".to_owned(),
            issuer: idp.issuer.clone(),
            client_id: CLIENT.to_owned(),
            allow: vec!["sean@example.com".to_owned()],
            redirect: format!("http://{at}{}", signin::CALLBACK),
        });
    });
    let desk = dev();
    let ws = desk.client(&relay.url()).create(None).unwrap();
    (d, relay, desk, ws)
}

fn browser() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

fn get(url: &str) -> (u16, String, Option<String>) {
    let mut r = browser().get(url).call().unwrap();
    let loc = r
        .headers()
        .get("location")
        .map(|v| v.to_str().unwrap().to_owned());
    (
        r.status().as_u16(),
        r.body_mut().read_to_string().unwrap_or_default(),
        loc,
    )
}

fn post(url: &str, body: &serde_json::Value) -> (u16, serde_json::Value) {
    let mut r = browser()
        .post(url)
        .header("Content-Type", "application/json")
        .send(body.to_string().as_bytes())
        .unwrap();
    let s = r.status().as_u16();
    let v = serde_json::from_str(&r.body_mut().read_to_string().unwrap()).unwrap_or_default();
    (s, v)
}

/// The phone's browser: the page starts single sign-on, the provider sends it back to the relay.
/// Returns the callback page and the sign-on's handle.
fn sign_on(relay: &str, link: &str) -> (u16, String, String) {
    let (s, started) = post(
        &format!("{relay}/v1/signin/sso/start"),
        &serde_json::json!({ "link": link }),
    );
    assert_eq!(s, 200, "{started}");
    let handle = started["handle"].as_str().unwrap().to_owned();
    let (s, _, to) = get(started["url"].as_str().unwrap());
    assert_eq!(s, 302);
    let (s, page, _) = get(&to.unwrap());
    (s, page, handle)
}

fn sso_status(relay: &str, handle: &str) -> SsoStatus {
    let (s, body, _) = get(&format!("{relay}/v1/signin/sso/status/{handle}"));
    assert_eq!(s, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}

fn about(relay: &str) -> signin::About {
    let (_, body, _) = get(&format!("{relay}/v1/signin"));
    serde_json::from_str(&body).unwrap()
}

fn phone_hello() -> HelloBody {
    let s = ed25519_dalek::SigningKey::from_bytes(&[5; 32]);
    let sign = pair::key_b64(s.verifying_key().as_bytes());
    HelloBody {
        kind: Scope::Phone,
        name: "iPhone".to_owned(),
        device: None,
        link: Some(pair::key_b64(&sy_hub::seal::peer_public(&sign).unwrap())),
        sign,
    }
}

#[test]
fn single_sign_on_with_pkce_hands_the_phones_request_to_the_desktop() {
    let idp = fake_idp();
    let (_d, relay, desk, ws) = sso_relay(&idp);
    let url = relay.url();
    let a = about(&url);
    assert_eq!(a.sso.as_ref().unwrap().kind, "cloudflare");
    assert_eq!(a.sso.unwrap().name, "Cloudflare Access");
    assert!(!a.lock.locked && a.lock.left == signin::FAILS);

    // The phone, not paired: a sign-in request, and single sign-on with it.
    let request = Request::generate(&url, "iPhone").unwrap();
    let (s, page, handle) = sign_on(&url, &request.link());
    assert_eq!(s, 200);
    assert!(page.contains("Signed in as sean@example.com"), "{page}");
    assert_eq!(
        *idp.redeemed.lock().unwrap(),
        vec![true],
        "PKCE verifier matched"
    );
    let st = sso_status(&url, &handle);
    assert_eq!(st.state, "signed-in");
    assert_eq!(st.who.as_deref(), Some("sean@example.com"));

    // The desktop finds the request, answers it, and the person matches the words there.
    let c = desk.client(&url).in_workspace(&ws);
    let waiting = c.signin_requests().unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(
        (waiting[0].via.as_str(), waiting[0].who.as_str()),
        ("sso", "sean@example.com")
    );
    assert_eq!(waiting[0].name, "iPhone");
    let mb = PairBox::new(&url).unwrap();
    let t = steady::now();
    let read = pair::parse_request(&waiting[0].link).unwrap();
    let mut offer = Offer::answering(&desk.store, &mb, &read, "snds/workspace", t).unwrap();
    let me = phone_hello();
    let joining = pair::join(request.ticket(), &me, &mb).unwrap();
    assert_eq!(offer.poll(&mb, t).unwrap(), Stage::Words);
    assert_eq!(offer.words().unwrap(), joining.words());
    let entry = offer
        .confirm(&desk.store, &mb, true, t, now())
        .unwrap()
        .unwrap();
    assert!(matches!(
        joining.answer(&mb, &me).unwrap(),
        Some(Answer::Welcome { .. })
    ));
    assert_eq!(entry.scope, Scope::Phone);
    // Every device is told: the join waits with its undo.
    assert_eq!(roster::joins(&desk.store).unwrap().len(), 1);
}

#[test]
fn single_sign_on_refuses_the_wrong_person_a_replay_and_another_apps_token() {
    let idp = fake_idp();
    let (_d, relay, desk, ws) = sso_relay(&idp);
    let url = relay.url();
    let c = desk.client(&url).in_workspace(&ws);
    let link = Request::generate(&url, "iPhone").unwrap().link();

    // Someone not on the owner's list.
    *idp.email.lock().unwrap() = "eve@example.com".to_owned();
    let (_, page, handle) = sign_on(&url, &link);
    assert!(
        page.contains("Not signed in") && page.contains("eve@example.com may not"),
        "{page}"
    );
    assert_eq!(sso_status(&url, &handle).state, "refused");
    assert!(c.signin_requests().unwrap().is_empty());

    // A token minted for another app.
    *idp.email.lock().unwrap() = "sean@example.com".to_owned();
    *idp.aud.lock().unwrap() = "another-app".to_owned();
    let (_, page, _) = sign_on(&url, &link);
    assert!(page.contains("another app"), "{page}");
    *idp.aud.lock().unwrap() = CLIENT.to_owned();

    // A callback replayed, and one with a state the relay never made.
    let (_, started) = post(
        &format!("{url}/v1/signin/sso/start"),
        &serde_json::json!({ "link": link }),
    );
    let (_, _, to) = get(started["url"].as_str().unwrap());
    let to = to.unwrap();
    let (_, page, _) = get(&to);
    assert!(page.contains("Signed in"), "{page}");
    let (_, page, _) = get(&to);
    assert!(page.contains("expired or was used"), "{page}");
    let (_, page, _) = get(&format!("{url}{}?code=x&state=made-up", signin::CALLBACK));
    assert!(page.contains("expired or was used"), "{page}");
    // A request that isn't one.
    let (s, _) = post(
        &format!("{url}/v1/signin/sso/start"),
        &serde_json::json!({ "link": "https://x/pair#1.e30" }),
    );
    assert_eq!(s, 400);
    // Five failures so far: the wrong person, another app, the replay, the made-up state, the bad
    // request.
    assert_eq!(about(&url).lock.left, signin::FAILS - 5);
    // The good one still went through.
    assert_eq!(c.signin_requests().unwrap().len(), 1);
}

#[test]
fn a_paired_device_hands_on_a_request_it_scanned() {
    let (_d, relay) = relay_with(|_| {});
    let url = relay.url();
    let desk = dev();
    let phone = dev();
    let cs = common::workspace(&url, &[&desk, &phone]);
    let link = Request::generate(&url, "Pixel").unwrap().link();
    cs[1].signin_ask(&link).unwrap();
    cs[1].signin_ask(&link).unwrap();
    let w = cs[0].signin_requests().unwrap();
    assert_eq!(w.len(), 1, "the same request once");
    assert_eq!(
        (w[0].via.as_str(), w[0].who.as_str()),
        ("device", phone.id.as_str())
    );
    assert_eq!(w[0].name, "Pixel");
    // Only members hand requests on, and only real ones.
    assert_eq!(status(&cs[1].signin_ask("not a link").unwrap_err()), 400);
    let stranger = dev();
    assert_eq!(
        status(
            &stranger
                .client(&url)
                .in_workspace(cs[0].workspace())
                .signin_ask(&link)
                .unwrap_err()
        ),
        401
    );
    // No single sign-on on a relay that has none.
    assert!(about(&url).sso.is_none());
    let (s, _) = post(
        &format!("{url}/v1/signin/sso/start"),
        &serde_json::json!({ "link": link }),
    );
    assert_eq!(s, 404);
}

fn fleet_client(url: &str, k: &kit::Kit, ws: Option<&str>) -> Client {
    let fk = k.fleet();
    let c = Client::new(
        url,
        &fk.device(),
        &fk.public_b64(),
        Box::new(fk.clone_key()),
    )
    .unwrap();
    match ws {
        Some(w) => c.in_workspace(w),
        None => c,
    }
}

#[test]
fn ls16_a_retired_kit_is_refused_and_ten_failures_lock_sign_in() {
    let (_d, relay) = relay_with(|_| {});
    let url = relay.url();
    let laptop = dev();
    let ws = laptop.client(&url).create(None).unwrap();
    let c = laptop.client(&url).in_workspace(&ws);
    let key = DeviceKey::load(&laptop.store).unwrap();
    let old = kit::make(&laptop.store, &key, now()).unwrap();
    let fk = old.kit.fleet();
    recover::enroll(&c, &fk.device(), &fk.public_b64(), old.retired.as_deref()).unwrap();

    // The live kit signs in, with its workspace (from the QR) or without (the words alone).
    assert_eq!(
        fleet_client(&url, &old.kit, Some(&ws))
            .signin_kit()
            .unwrap()
            .workspace,
        ws
    );
    assert_eq!(
        fleet_client(&url, &old.kit, None)
            .signin_kit()
            .unwrap()
            .workspace,
        ws
    );

    // A new kit retires it: the old one is refused, words or QR.
    let new = kit::make(&laptop.store, &key, now()).unwrap();
    let nk = new.kit.fleet();
    recover::enroll(&c, &nk.device(), &nk.public_b64(), new.retired.as_deref()).unwrap();
    for w in [Some(ws.as_str()), None] {
        let e = fleet_client(&url, &old.kit, w).signin_kit().unwrap_err();
        assert_eq!(status(&e), 401, "{e}");
        assert!(e.contains("newer kit replaced it"), "{e}");
    }
    // A kit nobody made, and a key that isn't a fleet key.
    let stranger = kit::Kit::from_seed([42; kit::SEED]);
    assert_eq!(
        status(
            &fleet_client(&url, &stranger, None)
                .signin_kit()
                .unwrap_err()
        ),
        401
    );
    assert_eq!(status(&c.signin_kit().unwrap_err()), 401);
    let left = about(&url).lock.left;
    assert_eq!(left, signin::FAILS - 4);

    // The rest of ten: then sign-in locks here, even for the live kit.
    for _ in 0..left {
        let _ = fleet_client(&url, &old.kit, None).signin_kit().unwrap_err();
    }
    let lock = about(&url).lock;
    assert!(
        lock.locked && lock.seconds > 0 && lock.left == 0,
        "{lock:?}"
    );
    let e = fleet_client(&url, &new.kit, Some(&ws))
        .signin_kit()
        .unwrap_err();
    assert_eq!(status(&e), 429, "{e}");
    assert!(e.contains("locked"), "{e}");
    // The rest of the relay still works for the desktop.
    c.usage().unwrap();
}

#[test]
fn the_lock_lifts_after_a_while() {
    let (_d, relay) = relay_with(|c| {
        c.signin_fails = 2;
        c.signin_lock_secs = 1;
    });
    let url = relay.url();
    let stranger = kit::Kit::from_seed([7; kit::SEED]);
    for _ in 0..2 {
        let _ = fleet_client(&url, &stranger, None).signin_kit();
    }
    assert!(about(&url).lock.locked);
    std::thread::sleep(Duration::from_millis(1_200));
    let l = about(&url).lock;
    assert!(!l.locked && l.left == 2, "{l:?}");
}
