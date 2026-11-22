//! The update helper for server apps (Stage L item L5.12; plan 18 §6.5, D258; the unified updates
//! plan's U5 step; security review LS18; exit test X15e).
//!
//! The home-server container keeps every server-side app up to date, Warpcore first. For each app
//! it knows ([`catalog`]):
//!
//! - **Check for updates** ([`Helper::check`]): reads the app's `latest.json` from the same publish
//!   channel the desktop apps use, and checks every service's signature with the app's own key
//!   ([`release`]). A newer, signed release is offered.
//! - **Restart to update** ([`Helper::update`]): checks the release again, pulls every image by its
//!   digest, then swaps each service's container for one made from the new image, keeping the old
//!   one stopped for rollback ([`docker`]). If a new container fails its health check, every
//!   service goes back to the kept version by itself.
//! - **Roll back** ([`Helper::rollback`]): goes back to the kept version on request.
//!
//! It is off unless the person turns it on (`SY_RELAY_UPDATES=1`) and gives it the Docker API
//! (`SY_RELAY_DOCKER`). It drives only containers labelled `org.snds.update.app=<app>`. The relay
//! never updates its own container.

pub mod catalog;
pub mod docker;
pub mod release;
pub mod views;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use semver::Version;
use serde::{Deserialize, Serialize};

use docker::{Engine, Service};

/// How often a stale status is checked again when it is read: every six hours, as the desktop kit.
pub const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// One server app the helper keeps up to date, and where its releases come from.
#[derive(Debug, Clone)]
pub struct AppFeed {
    /// Its id: the value of its containers' `org.snds.update.app` label (`warpcore`).
    pub id: String,
    /// Its name as a person reads it (`Warpcore`).
    pub name: String,
    /// Its channel's `latest.json`.
    pub endpoint: String,
    /// Its minisign public key, base64, as `tauri signer generate` writes it. Empty: not made yet,
    /// and updates for this app are off.
    pub key: String,
    /// The hosts its manifest may come from.
    pub hosts: Vec<String>,
}

/// How the helper runs.
#[derive(Debug, Clone)]
pub struct Settings {
    pub apps: Vec<AppFeed>,
    /// How long a new container has to become healthy.
    pub health_wait: Duration,
    /// How long a container with no health check must keep running to count as healthy.
    pub settle: Duration,
    /// Allow plain-HTTP channels on loopback (tests only).
    pub loopback_feeds: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            apps: catalog::apps(),
            health_wait: Duration::from_secs(120),
            settle: Duration::from_secs(10),
            loopback_feeds: false,
        }
    }
}

/// Where one app's update stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Not checked yet.
    Idle,
    /// No container on this server carries the app's label.
    NotInstalled,
    /// Updates for this app are off: see `off`.
    Off,
    UpToDate,
    /// A newer signed release is offered: "Restart to update".
    Available,
    Updating,
    /// The update went in and is healthy.
    Updated,
    RollingBack,
    /// Back on the kept version, asked for or after a failed health check.
    RolledBack,
    /// Something went wrong: see `error`.
    Failed,
}

/// One app's status, as Settings shows it (SY-72).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStatus {
    pub app: String,
    pub name: String,
    pub state: State,
    /// The version running.
    pub version: Option<String>,
    /// The newer signed version on offer.
    pub offered: Option<String>,
    /// The version kept for rollback.
    pub previous: Option<String>,
    /// Its services (containers) on this server.
    pub services: Vec<String>,
    /// What went wrong, in plain words.
    pub error: Option<String>,
    /// Why updates for this app are off.
    pub off: Option<String>,
    /// When it was last checked (Unix seconds).
    pub checked: Option<u64>,
    /// `service-app`: another product's own service app runs this app's updates, and the relay only
    /// shows its status ([`views`]). Accepting and rolling back happen in that product's Settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed: Option<String>,
    /// That product's own Settings → Updates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Whether the offered release is already on the server (a service app downloads ahead of time).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloaded: Option<bool>,
}

/// Every app's status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Updates {
    pub apps: Vec<AppStatus>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

struct Inner {
    settings: Settings,
    engine: Box<dyn Engine>,
    status: Mutex<BTreeMap<String, AppStatus>>,
    /// Held while an update or rollback runs: one at a time.
    busy: Mutex<()>,
}

/// The update helper. Cheap to clone; clones share one state.
#[derive(Clone)]
pub struct Helper {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Helper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Helper")
            .field("apps", &self.inner.settings.apps)
            .finish_non_exhaustive()
    }
}

impl Helper {
    pub fn new(settings: Settings, engine: Box<dyn Engine>) -> Helper {
        let status = settings
            .apps
            .iter()
            .map(|a| {
                let off = (!release::key_ok(&a.key)).then(|| {
                    format!(
                        "Updates for {} are off: this build has no key for its releases.",
                        a.name
                    )
                });
                let st = AppStatus {
                    app: a.id.clone(),
                    name: a.name.clone(),
                    state: if off.is_some() {
                        State::Off
                    } else {
                        State::Idle
                    },
                    version: None,
                    offered: None,
                    previous: None,
                    services: Vec::new(),
                    error: None,
                    off,
                    checked: None,
                    managed: None,
                    link: None,
                    downloaded: None,
                };
                (a.id.clone(), st)
            })
            .collect();
        Helper {
            inner: Arc::new(Inner {
                settings,
                engine,
                status: Mutex::new(status),
                busy: Mutex::default(),
            }),
        }
    }

    /// Whether `app` is one this helper updates.
    pub fn knows(&self, app: &str) -> bool {
        self.feed(app).is_ok()
    }

    fn feed(&self, app: &str) -> Result<&AppFeed, String> {
        self.inner
            .settings
            .apps
            .iter()
            .find(|a| a.id == app)
            .ok_or_else(|| format!("{app}: not an app this server updates"))
    }

    fn set(&self, app: &str, f: impl FnOnce(&mut AppStatus)) -> AppStatus {
        let mut all = lock(&self.inner.status);
        let st = all.get_mut(app).expect("every app has a status");
        f(st);
        st.clone()
    }

    fn get(&self, app: &str) -> AppStatus {
        lock(&self.inner.status)[app].clone()
    }

    /// Reads what runs now from the engine into the app's status.
    fn observe(&self, app: &str) -> Result<Vec<Service>, String> {
        let svcs = self.inner.engine.services(app)?;
        self.set(app, |st| {
            st.services = svcs.iter().map(|s| s.service.clone()).collect();
            st.version = svcs.iter().find_map(|s| s.version.clone());
            st.previous = svcs
                .iter()
                .find_map(|s| s.previous.clone())
                .map(|v| v.unwrap_or_else(|| "unknown".into()));
            if svcs.is_empty() && st.state != State::Off {
                st.state = State::NotInstalled;
            }
        });
        Ok(svcs)
    }

    /// Every app's status. One not checked within [`CHECK_EVERY`] is checked now.
    pub fn status(&self) -> Updates {
        let ids: Vec<String> = self
            .inner
            .settings
            .apps
            .iter()
            .map(|a| a.id.clone())
            .collect();
        let stale = |st: &AppStatus| {
            st.off.is_none()
                && !matches!(st.state, State::Updating | State::RollingBack)
                && st
                    .checked
                    .is_none_or(|t| now().saturating_sub(t) >= CHECK_EVERY.as_secs())
        };
        for id in &ids {
            if stale(&self.get(id)) {
                let _ = self.check(id);
            } else if !matches!(self.get(id).state, State::Updating | State::RollingBack) {
                let _ = self.observe(id);
            }
        }
        Updates {
            apps: ids.iter().map(|id| self.get(id)).collect(),
        }
    }

    /// The release on offer for `app` and its services now, checked in full (LS18).
    fn latest(&self, app: &str) -> Result<release::Release, String> {
        let feed = self.feed(app)?;
        if !release::key_ok(&feed.key) {
            return Err(format!(
                "Updates for {} are off: this build has no key for its releases.",
                feed.name
            ));
        }
        let m = release::fetch(
            &feed.endpoint,
            &feed.hosts,
            self.inner.settings.loopback_feeds,
        )?;
        release::check(&feed.id, &feed.key, &m)
    }

    fn running_version(svcs: &[Service]) -> Version {
        svcs.iter()
            .find_map(|s| s.version.as_deref())
            .and_then(|v| Version::parse(v.trim_start_matches('v')).ok())
            .unwrap_or_else(|| Version::new(0, 0, 0))
    }

    /// "Check for updates" for `app`.
    pub fn check(&self, app: &str) -> Result<AppStatus, String> {
        self.feed(app)?;
        if self.get(app).off.is_some() {
            return Ok(self.get(app));
        }
        if self.inner.busy.try_lock().is_err() {
            return Ok(self.get(app));
        }
        let fail = |e: String| {
            self.set(app, |st| {
                st.state = State::Failed;
                st.error = Some(e.clone());
                st.checked = Some(now());
            });
            e
        };
        let svcs = self.observe(app).map_err(fail)?;
        if svcs.is_empty() {
            return Ok(self.set(app, |st| st.checked = Some(now())));
        }
        let rel = self.latest(app).map_err(fail)?;
        let newer = rel.version > Self::running_version(&svcs);
        Ok(self.set(app, |st| {
            st.checked = Some(now());
            st.error = None;
            st.offered = newer.then(|| rel.version.to_string());
            st.state = if newer {
                State::Available
            } else {
                State::UpToDate
            };
        }))
    }

    /// "Restart to update" for `app`, run on its own thread. Returns at once with `updating`.
    pub fn start_update(&self, app: &str) -> Result<AppStatus, String> {
        self.start(app, State::Updating, Helper::update)
    }

    /// "Roll back" for `app`, run on its own thread. Returns at once with `rolling_back`.
    pub fn start_rollback(&self, app: &str) -> Result<AppStatus, String> {
        self.start(app, State::RollingBack, Helper::rollback)
    }

    fn start(
        &self,
        app: &str,
        state: State,
        run: fn(&Helper, &str) -> Result<AppStatus, String>,
    ) -> Result<AppStatus, String> {
        self.feed(app)?;
        if let Some(off) = self.get(app).off {
            return Err(off);
        }
        if matches!(self.get(app).state, State::Updating | State::RollingBack) {
            return Err("an update is already running".into());
        }
        let st = self.set(app, |st| {
            st.state = state;
            st.error = None;
        });
        let (h, app) = (self.clone(), app.to_owned());
        std::thread::spawn(move || {
            let _ = run(&h, &app);
        });
        Ok(st)
    }

    /// Updates `app` to its newest signed release, and waits for it. If a new container isn't
    /// healthy, every service goes back to the kept version and the status says `rolled_back`.
    pub fn update(&self, app: &str) -> Result<AppStatus, String> {
        self.feed(app)?;
        if let Some(off) = self.get(app).off {
            return Err(off);
        }
        let _busy = lock(&self.inner.busy);
        let fail = |e: String| {
            self.set(app, |st| {
                st.state = State::Failed;
                st.error = Some(e.clone());
            });
            e
        };
        self.set(app, |st| st.state = State::Updating);
        let svcs = self.inner.engine.services(app).map_err(fail)?;
        if svcs.is_empty() {
            return Err(fail("no container on this server is part of it".into()));
        }
        // Checked again here, not taken from the last check: only what verifies now goes in.
        let rel = self.latest(app).map_err(fail)?;
        if rel.version <= Self::running_version(&svcs) {
            let _ = self.observe(app);
            return Ok(self.set(app, |st| {
                st.state = State::UpToDate;
                st.offered = None;
            }));
        }
        let mut plan = Vec::new();
        for s in &svcs {
            let image = rel.images.get(&s.service).ok_or_else(|| {
                fail(format!(
                    "the release has no image for its {} service",
                    s.service
                ))
            })?;
            plan.push((s, image.clone()));
        }
        if let Some(extra) = rel
            .images
            .keys()
            .find(|k| !svcs.iter().any(|s| &s.service == *k))
        {
            return Err(fail(format!(
                "the release adds a {extra} service this server doesn't run"
            )));
        }
        // Every image first, so nothing changes until all of them are here.
        for (_, image) in &plan {
            self.inner.engine.pull(image).map_err(fail)?;
        }
        let version = rel.version.to_string();
        let (wait, settle) = (self.inner.settings.health_wait, self.inner.settings.settle);
        let mut swapped: Vec<&Service> = Vec::new();
        let mut problem = None;
        for (s, image) in &plan {
            match self.inner.engine.replace(s, image, &version) {
                Ok(()) => swapped.push(s),
                Err(e) => {
                    if e.started {
                        swapped.push(s);
                    }
                    problem = Some(e.why);
                    break;
                }
            }
            if let Err(e) = self.inner.engine.healthy(&s.name, wait, settle) {
                problem = Some(e);
                break;
            }
        }
        let Some(why) = problem else {
            let _ = self.observe(app);
            return Ok(self.set(app, |st| {
                st.state = State::Updated;
                st.offered = None;
                st.error = None;
            }));
        };
        // Back to the kept version, newest swap first.
        let mut undo_failed = Vec::new();
        for s in swapped.iter().rev() {
            if let Err(e) = self.inner.engine.restore(&s.name) {
                undo_failed.push(e);
            }
        }
        let _ = self.observe(app);
        if undo_failed.is_empty() {
            Ok(self.set(app, |st| {
                st.state = State::RolledBack;
                st.error = Some(format!("{version} didn't start well: {why}"));
            }))
        } else {
            Err(fail(format!(
                "{version} didn't start well ({why}), and going back failed: {}",
                undo_failed.join("; ")
            )))
        }
    }

    /// Goes back to the version kept for `app`, and waits for it.
    pub fn rollback(&self, app: &str) -> Result<AppStatus, String> {
        self.feed(app)?;
        if let Some(off) = self.get(app).off {
            return Err(off);
        }
        let _busy = lock(&self.inner.busy);
        let fail = |e: String| {
            self.set(app, |st| {
                st.state = State::Failed;
                st.error = Some(e.clone());
            });
            e
        };
        self.set(app, |st| st.state = State::RollingBack);
        let svcs = self.inner.engine.services(app).map_err(fail)?;
        let kept: Vec<&Service> = svcs.iter().filter(|s| s.previous.is_some()).collect();
        if kept.is_empty() {
            return Err(fail("no earlier version is kept".into()));
        }
        let (wait, settle) = (self.inner.settings.health_wait, self.inner.settings.settle);
        for s in &kept {
            self.inner.engine.restore(&s.name).map_err(fail)?;
        }
        for s in &kept {
            self.inner
                .engine
                .healthy(&s.name, wait, settle)
                .map_err(fail)?;
        }
        let _ = self.observe(app);
        Ok(self.set(app, |st| {
            st.state = State::RolledBack;
            st.error = None;
            st.offered = None;
        }))
    }
}
