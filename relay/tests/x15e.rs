//! X15e and LS18 (Stage L item L5.12): the home-server container updates Warpcore to a new signed
//! release, then rolls it back; it installs only releases signed by the channel's key, keeps the
//! last version, rolls back on a failed health check, and never pulls `latest`.
//!
//! Offline: a fake publish channel and a fake Docker Engine API on 127.0.0.1 stand in for GitHub,
//! the registry, Docker and Warpcore.

mod common;
mod server_updates;

use std::time::{Duration, Instant};

use common::{dev, relay_with, status};
use server_updates::{Behaves, Channel, FakeDocker, Key, digest, manifest, settings};
use sy_relay::client::Client;
use sy_relay::updates::{AppStatus, Helper, State, release};

const APP: &str = "warpcore";

fn img(svc: &str, c: char) -> String {
    format!("ghcr.io/snds/warpcore-{svc}@{}", digest(c))
}

/// Warpcore 1.0.0 running as one `web` service, 1.1.0 (`b`) published to the registry.
fn warpcore(docker: &FakeDocker, next: Behaves) {
    docker.publish_image(&img("web", 'a'), "1.0.0", Behaves::Healthy);
    docker.publish_image(&img("web", 'b'), "1.1.0", next);
    docker.run("warpcore-web", APP, "web", &img("web", 'a'));
}

fn wait(c: &Client) -> AppStatus {
    let began = Instant::now();
    loop {
        let st = c.updates().unwrap().apps.remove(0);
        if !matches!(st.state, State::Updating | State::RollingBack) {
            return st;
        }
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "still {:?}",
            st.state
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn running_image(docker: &FakeDocker, name: &str) -> Option<String> {
    docker.with(|w| w.ctr(name).filter(|c| c.running).map(|c| c.image.clone()))
}

#[test]
fn x15e_the_container_updates_warpcore_to_a_new_signed_release_then_rolls_it_back() {
    let key = Key::new(7);
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    // An unlabelled container on the same server is never touched.
    docker.publish_image(&img("other", 'c'), "3.0.0", Behaves::Runs);
    docker.with(|w| {
        let i = w.registry[&img("other", 'c')].clone();
        w.images.insert(img("other", 'c'), i);
    });
    docker.run("plex", "not-ours", "plex", &img("other", 'c'));
    docker.with(|w| {
        let c = w.ctrs.iter_mut().find(|c| c.name == "plex").unwrap();
        c.config["Labels"] = serde_json::json!({});
    });
    channel.publish(manifest(&key, APP, "1.1.0", &[("web", &img("web", 'b'))]));

    let helper = Helper::new(settings(APP, &channel.url, &key.public()), docker.engine());
    let (_d, relay) = relay_with(|c| {
        c.hosted = false;
        c.updates = Some(helper);
    });
    let a = dev();
    let ws = a.client(&relay.url()).create(relay.link_code()).unwrap();
    let c = a.client(&relay.url()).in_workspace(&ws);

    // What it updates, and "Check for updates".
    let st = c.updates().unwrap().apps.remove(0);
    assert_eq!((st.app.as_str(), st.name.as_str()), (APP, "Warpcore"));
    assert_eq!(st.version.as_deref(), Some("1.0.0"));
    assert_eq!(st.services, vec!["web"]);
    let st = c.check_updates(APP).unwrap();
    assert_eq!(st.state, State::Available);
    assert_eq!(st.offered.as_deref(), Some("1.1.0"));
    assert!(docker.with(|w| w.pulls.is_empty()), "a check pulls nothing");

    // "Restart to update".
    let st = c.update_app(APP).unwrap();
    assert_eq!(st.state, State::Updating);
    let st = wait(&c);
    assert_eq!(st.state, State::Updated, "{:?}", st.error);
    assert_eq!(st.version.as_deref(), Some("1.1.0"));
    assert_eq!(
        st.previous.as_deref(),
        Some("1.0.0"),
        "the last version is kept"
    );
    assert_eq!(st.offered, None);
    assert_eq!(
        running_image(&docker, "warpcore-web"),
        Some(img("web", 'b'))
    );
    docker.with(|w| {
        // Only the signed digest was pulled.
        assert_eq!(w.pulls, vec![img("web", 'b')]);
        // The old container is kept, stopped, for rollback.
        let kept = w.ctr("warpcore-web-previous").unwrap();
        assert!(!kept.running);
        assert_eq!(kept.image, img("web", 'a'));
        // The new container has the old one's own settings and nothing more.
        let (name, body) = w.created.last().unwrap().clone();
        assert_eq!(name, "warpcore-web");
        assert_eq!(body["Image"], img("web", 'b'));
        assert_eq!(
            body["HostConfig"]["Binds"][0],
            "/mnt/user/appdata/warpcore:/data"
        );
        assert_eq!(
            body["HostConfig"]["PortBindings"]["8080/tcp"][0]["HostPort"],
            "8080"
        );
        assert!(body["HostConfig"].get("Privileged").is_none());
        let env: Vec<&str> = body["Env"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(
            env,
            vec!["WARP_SECRET_REF=sy://warpcore/db"],
            "the old image's own environment is left to the new image"
        );
        assert_eq!(body["Labels"]["org.snds.update.version"], "1.1.0");
        assert_eq!(
            body["NetworkingConfig"]["EndpointsConfig"]["warp"]["Aliases"],
            serde_json::json!(["web"])
        );
        assert!(body.get("Hostname").is_none());
        // The other container was never touched.
        assert!(w.ctr("plex").unwrap().running);
        assert!(!w.calls.iter().any(|c| c.contains("plex")));
    });

    // Checked again: up to date.
    assert_eq!(c.check_updates(APP).unwrap().state, State::UpToDate);

    // "Roll back".
    assert_eq!(c.roll_back_app(APP).unwrap().state, State::RollingBack);
    let st = wait(&c);
    assert_eq!(st.state, State::RolledBack, "{:?}", st.error);
    assert_eq!(st.version.as_deref(), Some("1.0.0"));
    assert_eq!(st.previous, None);
    assert_eq!(
        running_image(&docker, "warpcore-web"),
        Some(img("web", 'a'))
    );
    assert!(docker.with(|w| w.ctr("warpcore-web-previous").is_none()));
    // Nothing more was pulled to roll back.
    assert_eq!(docker.with(|w| w.pulls.len()), 1);
    // And 1.1.0 is on offer again.
    assert_eq!(c.check_updates(APP).unwrap().state, State::Available);
}

#[test]
fn ls18_a_failed_health_check_rolls_every_service_back_by_itself() {
    for bad in [Behaves::Unhealthy, Behaves::Exits] {
        let key = Key::new(7);
        let channel = Channel::start();
        let docker = FakeDocker::start();
        // Two services: the web one updates well, the api one fails after it.
        docker.publish_image(&img("api", 'a'), "1.0.0", Behaves::Runs);
        docker.publish_image(&img("api", 'b'), "1.1.0", bad);
        docker.publish_image(&img("web", 'a'), "1.0.0", Behaves::Healthy);
        docker.publish_image(&img("web", 'b'), "1.1.0", Behaves::Healthy);
        docker.run("warpcore-api", APP, "api", &img("api", 'a'));
        docker.run("warpcore-web", APP, "web", &img("web", 'a'));
        channel.publish(manifest(
            &key,
            APP,
            "1.1.0",
            &[("api", &img("api", 'b')), ("web", &img("web", 'b'))],
        ));
        let h = Helper::new(settings(APP, &channel.url, &key.public()), docker.engine());
        let st = h.update(APP).unwrap();
        assert_eq!(st.state, State::RolledBack, "{bad:?}");
        assert!(
            st.error.as_deref().unwrap().contains("1.1.0"),
            "{:?}",
            st.error
        );
        assert_eq!(st.version.as_deref(), Some("1.0.0"));
        assert_eq!(
            running_image(&docker, "warpcore-api"),
            Some(img("api", 'a'))
        );
        assert_eq!(
            running_image(&docker, "warpcore-web"),
            Some(img("web", 'a'))
        );
        docker.with(|w| {
            assert_eq!(w.ctrs.len(), 2, "no new or kept container is left behind");
            // Both images were pulled before anything was swapped.
            assert_eq!(w.pulls, vec![img("api", 'b'), img("web", 'b')]);
        });
    }
}

#[test]
fn ls18_a_release_not_signed_by_the_channel_key_is_never_pulled() {
    let (key, other) = (Key::new(7), Key::new(9));
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    let h = Helper::new(settings(APP, &channel.url, &key.public()), docker.engine());

    // Signed by another key.
    channel.publish(manifest(&other, APP, "1.1.0", &[("web", &img("web", 'b'))]));
    let e = h.check(APP).unwrap_err();
    assert!(e.contains("doesn't verify"), "{e}");
    assert!(h.update(APP).unwrap_err().contains("doesn't verify"));

    // A good signature moved to another version, another image, or another app.
    let good: serde_json::Value =
        serde_json::from_str(&manifest(&key, APP, "1.1.0", &[("web", &img("web", 'b'))])).unwrap();
    let mut moved = good.clone();
    moved["version"] = "9.0.0".into();
    channel.publish(moved.to_string());
    assert!(h.update(APP).unwrap_err().contains("doesn't verify"));
    let mut moved = good.clone();
    moved["platforms"]["server-web"]["url"] = img("web", 'c').into();
    channel.publish(moved.to_string());
    assert!(h.update(APP).unwrap_err().contains("doesn't verify"));
    channel.publish(manifest(
        &key,
        "vale-gateway",
        "1.1.0",
        &[("web", &img("web", 'b'))],
    ));
    assert!(h.update(APP).unwrap_err().contains("doesn't verify"));

    // Unsigned, or a signature that isn't one.
    let mut unsigned = good.clone();
    unsigned["platforms"]["server-web"]["signature"] = "".into();
    channel.publish(unsigned.to_string());
    assert!(h.update(APP).is_err());

    // One service signed and one not: the whole release is refused.
    let mut half: serde_json::Value =
        serde_json::from_str(&manifest(&key, APP, "1.1.0", &[("web", &img("web", 'b'))])).unwrap();
    half["platforms"]["server-api"] =
        serde_json::json!({ "url": img("api", 'b'), "signature": other.sign(b"x") });
    channel.publish(half.to_string());
    assert!(h.update(APP).is_err());

    assert!(
        docker.with(|w| w.pulls.is_empty()),
        "nothing unsigned is ever pulled"
    );
    assert_eq!(
        running_image(&docker, "warpcore-web"),
        Some(img("web", 'a'))
    );
    assert_eq!(h.status().apps[0].state, State::Failed);
}

#[test]
fn ls18_it_never_pulls_latest_or_any_tag() {
    let key = Key::new(7);
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    let h = Helper::new(settings(APP, &channel.url, &key.public()), docker.engine());
    for tagged in [
        "ghcr.io/snds/warpcore-web:latest".to_owned(),
        "ghcr.io/snds/warpcore-web".to_owned(),
        format!("ghcr.io/snds/warpcore-web:1.1.0@{}", digest('b')),
    ] {
        // Even signed by the right key.
        channel.publish(manifest(&key, APP, "1.1.0", &[("web", &tagged)]));
        let e = h.update(APP).unwrap_err();
        assert!(e.contains("digest") || e.contains("tag"), "{e}");
    }
    assert!(docker.with(|w| w.pulls.is_empty()));
    // The engine itself refuses a tag too.
    use sy_relay::updates::docker::Engine;
    assert!(
        docker
            .engine()
            .pull("ghcr.io/snds/warpcore-web:latest")
            .is_err()
    );
    assert!(docker.with(|w| w.pulls.is_empty()));
}

#[test]
fn only_a_newer_release_is_offered_or_installed() {
    let key = Key::new(7);
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    let h = Helper::new(settings(APP, &channel.url, &key.public()), docker.engine());
    for v in ["1.0.0", "0.9.0", "1.0.0-main.20261116000000"] {
        channel.publish(manifest(&key, APP, v, &[("web", &img("web", 'b'))]));
        assert_eq!(h.check(APP).unwrap().state, State::UpToDate, "{v}");
        assert_eq!(h.update(APP).unwrap().state, State::UpToDate, "{v}");
    }
    assert!(docker.with(|w| w.pulls.is_empty()));
    // With nothing kept, there's nothing to roll back to.
    assert!(h.rollback(APP).unwrap_err().contains("no earlier version"));
}

#[test]
fn a_release_must_match_the_services_this_server_runs() {
    let key = Key::new(7);
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    let h = Helper::new(settings(APP, &channel.url, &key.public()), docker.engine());
    channel.publish(manifest(&key, APP, "1.1.0", &[("api", &img("api", 'b'))]));
    assert!(
        h.update(APP)
            .unwrap_err()
            .contains("no image for its web service")
    );
    channel.publish(manifest(
        &key,
        APP,
        "1.1.0",
        &[("web", &img("web", 'b')), ("worker", &img("worker", 'b'))],
    ));
    assert!(h.update(APP).unwrap_err().contains("adds a worker service"));
    assert!(docker.with(|w| w.pulls.is_empty()));
}

#[test]
fn a_failed_pull_changes_nothing() {
    let key = Key::new(7);
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    // Signed, but the registry doesn't have it.
    channel.publish(manifest(&key, APP, "1.2.0", &[("web", &img("web", 'd'))]));
    let h = Helper::new(settings(APP, &channel.url, &key.public()), docker.engine());
    assert!(h.update(APP).unwrap_err().contains("not found"));
    assert_eq!(
        running_image(&docker, "warpcore-web"),
        Some(img("web", 'a'))
    );
    assert!(docker.with(|w| w.created.is_empty() && w.ctrs.len() == 1));
}

#[test]
fn the_channel_is_https_on_its_hosts_and_redirects_are_checked() {
    let key = Key::new(7);
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    let away = channel.url.replace("/latest.json", "/away");
    let h = Helper::new(settings(APP, &away, &key.public()), docker.engine());
    assert!(
        h.check(APP)
            .unwrap_err()
            .contains("don't come from evil.example")
    );
    // Without the test switch, a loopback channel is refused too.
    let mut s = settings(APP, &channel.url, &key.public());
    s.loopback_feeds = false;
    let h = Helper::new(s, docker.engine());
    assert!(h.check(APP).unwrap_err().contains("https"));
}

#[test]
fn with_no_key_built_in_updates_are_off() {
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    let h = Helper::new(settings(APP, &channel.url, ""), docker.engine());
    let st = h.status().apps.remove(0);
    assert_eq!(st.state, State::Off);
    assert!(st.off.unwrap().contains("no key"));
    assert_eq!(st.version.as_deref(), Some("1.0.0"));
    assert!(h.update(APP).is_err());
    assert!(h.start_update(APP).is_err());
    // The image's built-in catalog: Warpcore, its channel on snds/releases, and its real server
    // release key (relay/keys/warpcore-server.pub), so updates are on for it.
    let built_in = sy_relay::updates::catalog::apps();
    assert_eq!(built_in[0].id, "warpcore");
    assert!(
        built_in[0]
            .endpoint
            .starts_with("https://github.com/snds/releases/")
    );
    assert!(
        release::key_ok(&built_in[0].key),
        "Warpcore's server key is built in"
    );
}

#[test]
fn only_members_reach_the_helper_and_only_on_a_home_relay_that_has_it() {
    let key = Key::new(7);
    let channel = Channel::start();
    let docker = FakeDocker::start();
    warpcore(&docker, Behaves::Healthy);
    let helper = Helper::new(settings(APP, &channel.url, &key.public()), docker.engine());

    // Hosted: never, even with a helper given.
    let (_d, hosted) = relay_with(|c| c.updates = Some(helper.clone()));
    let a = dev();
    let ws = a.client(&hosted.url()).create(None).unwrap();
    let c = a.client(&hosted.url()).in_workspace(&ws);
    assert_eq!(status(&c.updates().unwrap_err()), 404);

    // A home relay without the helper.
    let (_d, home) = relay_with(|c| c.hosted = false);
    let ws = a.client(&home.url()).create(home.link_code()).unwrap();
    let c = a.client(&home.url()).in_workspace(&ws);
    assert_eq!(status(&c.updates().unwrap_err()), 404);

    // A home relay with it: a stranger can't call it, and an unknown app is 404.
    let (_d, home) = relay_with(|c| {
        c.hosted = false;
        c.updates = Some(helper);
    });
    let ws = a.client(&home.url()).create(home.link_code()).unwrap();
    let stranger = dev().client(&home.url()).in_workspace(&ws);
    assert_eq!(status(&stranger.updates().unwrap_err()), 401);
    assert_eq!(status(&stranger.update_app(APP).unwrap_err()), 401);
    let c = a.client(&home.url()).in_workspace(&ws);
    assert_eq!(status(&c.check_updates("picard").unwrap_err()), 404);
    let raw = ureq::get(&format!("{}/v1/updates", home.url())).call();
    assert!(raw.is_err(), "unsigned calls are refused");
    assert!(docker.with(|w| w.pulls.is_empty()));
}

#[test]
fn a_signature_from_tauri_signer_verifies() {
    // Made once with `tauri signer generate` (a throwaway key; only its public half is kept) and
    // `tauri signer sign` over the statement `sy-relay --release-statement warpcore 1.1.0 web
    // ghcr.io/snds/warpcore-web@sha256:b…b` prints. This is the pre-hashed form CI's signer makes.
    let key = include_str!("fixtures/tauri-signer-test.pub").trim();
    let sig = include_str!("fixtures/tauri-signer-statement.sig").trim();
    let image = format!("ghcr.io/snds/warpcore-web@{}", digest('b'));
    let text = release::statement(APP, "1.1.0", "web", &image);
    release::verify(key, text.as_bytes(), sig).unwrap();
    assert!(
        release::verify(
            key,
            release::statement(APP, "1.2.0", "web", &image).as_bytes(),
            sig
        )
        .is_err()
    );
    let m: release::Manifest = serde_json::from_value(serde_json::json!({
        "version": "1.1.0",
        "platforms": { "server-web": { "url": image, "signature": sig } }
    }))
    .unwrap();
    assert_eq!(
        release::check(APP, key, &m).unwrap().version.to_string(),
        "1.1.0"
    );
}
