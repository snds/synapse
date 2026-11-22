//! X15e, re-scoped (snds/app-updates docs/self-hosting-service-apps.md, section 4): Warpcore updates
//! itself through its own service app, and the home relay is only a window onto its status. It reads
//! the service app's status-only endpoint, shows it to the workspace's devices with a link to
//! Warpcore's own Settings, never sends it anything else, and refuses to update or roll it back.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{dev, relay_with, status};
use sy_relay::updates::State;
use sy_relay::updates::views::ServiceApp;
use tiny_http::{Response, Server};

/// A Warpcore service app that answers `GET /v1/status` with `body`, and keeps every request.
fn service_app(body: serde_json::Value) -> (String, Arc<Mutex<Vec<String>>>) {
    let server = Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let auth = req.headers().iter().any(|h| h.field.equiv("Authorization"));
            s.lock()
                .unwrap()
                .push(format!("{} {} auth={auth}", req.method(), req.url()));
            let resp = if req.url() == "/v1/status" {
                Response::from_string(body.to_string())
            } else {
                Response::from_string("{}").with_status_code(404)
            };
            let _ = req.respond(resp);
        }
    });
    (url, seen)
}

fn warpcore(state: &str) -> serde_json::Value {
    serde_json::json!({
        "app": "warpcore", "name": "Warpcore", "state": state,
        "version": "0.1.0-main.20261120010203", "offered": "0.1.0-main.20261121010203",
        "downloaded": true, "by_hand": false, "notes": null, "previous": "0.1.0-main.20261119010203",
        "services": ["api", "sandbox", "web"], "step": null, "blockers": [], "supervisor_offered": null,
        "error": null, "off": null, "checked": 1763600000,
        "policy": { "auto_check": true, "mode": "manual" }, "history": []
    })
}

#[test]
fn x15e_the_home_server_view_shows_warpcores_own_service_app_and_cant_change_it() {
    let (url, seen) = service_app(warpcore("available"));
    let link = "https://warpcore.example.com/?settings=updates";
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.service_apps = vec![ServiceApp {
            id: "warpcore".into(),
            url: url.clone(),
            link: Some(link.into()),
        }];
    });
    let a = dev();
    let ws = a.client(&relay.url()).create(relay.link_code()).unwrap();
    let c = a.client(&relay.url()).in_workspace(&ws);

    let st = c.updates().unwrap().apps.remove(0);
    assert_eq!(
        (st.app.as_str(), st.name.as_str()),
        ("warpcore", "Warpcore")
    );
    assert_eq!(st.state, State::Available);
    assert_eq!(st.offered.as_deref(), Some("0.1.0-main.20261121010203"));
    assert_eq!(st.previous.as_deref(), Some("0.1.0-main.20261119010203"));
    assert_eq!(st.downloaded, Some(true));
    assert_eq!(st.managed.as_deref(), Some("service-app"));
    assert_eq!(st.link.as_deref(), Some(link));

    // Accepting, rolling back and checking are Warpcore's own: the relay refuses them.
    for e in [
        c.update_app("warpcore").unwrap_err(),
        c.roll_back_app("warpcore").unwrap_err(),
        c.check_updates("warpcore").unwrap_err(),
    ] {
        assert_eq!(status(&e), 409, "{e}");
        assert!(e.contains("its own service app"), "{e}");
    }
    // The relay only ever read the status, and never sent a token.
    std::thread::sleep(Duration::from_millis(50));
    let seen = seen.lock().unwrap().clone();
    assert!(!seen.is_empty());
    assert!(
        seen.iter().all(|r| r == "GET /v1/status auth=false"),
        "{seen:?}"
    );
}

#[test]
fn a_service_app_that_is_down_or_answers_for_another_product_shows_as_failed() {
    let (other, _) = service_app(serde_json::json!({
        "app": "vale", "name": "Vale", "state": "up_to_date", "version": "1.0.0", "offered": null,
        "previous": null, "error": null, "off": null, "checked": null
    }));
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.service_apps = vec![
            ServiceApp {
                id: "warpcore".into(),
                url: other,
                link: None,
            },
            ServiceApp {
                id: "lockdown".into(),
                url: "http://127.0.0.1:9".into(),
                link: None,
            },
        ];
    });
    let a = dev();
    let ws = a.client(&relay.url()).create(relay.link_code()).unwrap();
    let apps = a
        .client(&relay.url())
        .in_workspace(&ws)
        .updates()
        .unwrap()
        .apps;
    assert_eq!(apps[0].state, State::Failed);
    assert!(
        apps[0]
            .error
            .as_deref()
            .unwrap()
            .contains("says it is vale")
    );
    assert_eq!(apps[1].state, State::Failed);
    assert!(apps[1].error.as_deref().unwrap().contains("doesn't answer"));
}

#[test]
fn a_hosted_relay_never_shows_service_apps_and_strangers_see_nothing() {
    let (url, seen) = service_app(warpcore("up_to_date"));
    let apps = vec![ServiceApp {
        id: "warpcore".into(),
        url,
        link: None,
    }];
    let (_d, hosted) = relay_with(|c| c.service_apps = apps.clone());
    let a = dev();
    let ws = a.client(&hosted.url()).create(None).unwrap();
    assert_eq!(
        status(
            &a.client(&hosted.url())
                .in_workspace(&ws)
                .updates()
                .unwrap_err()
        ),
        404
    );

    let (_d, home) = relay_with(|c| {
        c.hosted = false;
        c.service_apps = apps;
    });
    let ws = a.client(&home.url()).create(home.link_code()).unwrap();
    let stranger = dev().client(&home.url()).in_workspace(&ws);
    assert_eq!(status(&stranger.updates().unwrap_err()), 401);
    assert!(
        seen.lock().unwrap().is_empty(),
        "nothing was read for a hosted relay or a stranger"
    );
}
