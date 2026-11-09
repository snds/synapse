//! The logins GitHub's `gh` holds, read from its `hosts.yml`: names only, never a token.
//!
//! `gh` keeps tokens in the system keychain and names the accounts in `hosts.yml`. An older or
//! keychain-less login writes `oauth_token:` into the file itself; that's noted as a plain-text
//! token and its value is skipped as the line is read.

use crate::Env;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Config {
    pub dir: String,
    /// `default` (the one the workspace's route uses) or `GH_CONFIG_DIR` (this process's).
    pub source: &'static str,
    pub found: bool,
    pub hosts: Vec<Host>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Host {
    pub host: String,
    pub active: Option<String>,
    pub users: Vec<User>,
}

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub login: String,
    pub plain_token: bool,
}

/// `gh`'s own default config folder, picked the way `gh` picks it: `XDG_CONFIG_HOME` on every
/// system, then `%APPDATA%\GitHub CLI` on Windows, then `~/.config/gh`.
pub fn default_dir(env: &Env) -> Option<PathBuf> {
    if let Some(x) = &env.xdg_config_home {
        return Some(x.join("gh"));
    }
    if cfg!(windows)
        && let Some(a) = &env.appdata
    {
        return Some(a.join("GitHub CLI"));
    }
    env.home.as_ref().map(|h| h.join(".config").join("gh"))
}

/// The default config, and the one `GH_CONFIG_DIR` names when it's set and different.
pub fn configs(env: &Env) -> Vec<Config> {
    let mut out = Vec::new();
    let default = default_dir(env);
    if let Some(d) = &default {
        out.push(read(d, "default"));
    }
    if let Some(d) = &env.gh_config_dir
        && default.as_ref() != Some(d)
    {
        out.push(read(d, "GH_CONFIG_DIR"));
    }
    out
}

fn read(dir: &Path, source: &'static str) -> Config {
    let text = std::fs::read_to_string(dir.join("hosts.yml"));
    Config {
        dir: dir.display().to_string(),
        source,
        found: text.is_ok(),
        hosts: text.map(|t| parse(&t)).unwrap_or_default(),
    }
}

/// Parses the small YAML shape `gh` writes: hosts at the margin, then `user`, `users` (one key
/// per login) and, in plain-text logins, `oauth_token`. Values of `oauth_token` are never kept.
pub fn parse(text: &str) -> Vec<Host> {
    let mut hosts: Vec<Host> = Vec::new();
    let mut child_indent: Option<usize> = None;
    let mut users_indent: Option<usize> = None;
    let mut in_users = false;
    let mut host_token = false;
    let finish = |hosts: &mut Vec<Host>, host_token: bool| {
        // A host-level token belongs to the active login (gh's older layout).
        if host_token
            && let Some(h) = hosts.last_mut()
            && let Some(active) = h.active.clone()
        {
            match h.users.iter_mut().find(|u| u.login == active) {
                Some(u) => u.plain_token = true,
                None => h.users.push(User {
                    login: active,
                    plain_token: true,
                }),
            }
        }
    };
    for line in text.lines() {
        let body = line.trim_end();
        if body.trim_start().is_empty() || body.trim_start().starts_with('#') {
            continue;
        }
        let indent = body.len() - body.trim_start().len();
        let Some((key, value)) = body.trim_start().split_once(':') else {
            continue;
        };
        let key = key.trim().trim_matches(['"', '\'']).to_owned();
        let value = value.trim().trim_matches(['"', '\'']);
        if indent == 0 {
            finish(&mut hosts, host_token);
            hosts.push(Host {
                host: key,
                active: None,
                users: vec![],
            });
            child_indent = None;
            users_indent = None;
            in_users = false;
            host_token = false;
            continue;
        }
        let Some(host) = hosts.last_mut() else {
            continue;
        };
        let ci = *child_indent.get_or_insert(indent);
        if indent <= ci {
            in_users = key == "users";
            users_indent = None;
            match key.as_str() {
                "user" if !value.is_empty() => host.active = Some(value.to_owned()),
                "oauth_token" if !value.is_empty() => host_token = true,
                _ => {}
            }
            continue;
        }
        if !in_users {
            continue;
        }
        let ui = *users_indent.get_or_insert(indent);
        if indent == ui {
            host.users.push(User {
                login: key,
                plain_token: false,
            });
        } else if indent > ui
            && key == "oauth_token"
            && !value.is_empty()
            && let Some(u) = host.users.last_mut()
        {
            u.plain_token = true;
        }
    }
    finish(&mut hosts, host_token);
    hosts
}
