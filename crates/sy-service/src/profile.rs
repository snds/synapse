//! Who you are on this device (Sean's UI review, F6), shown at the foot of the app's rail.
//!
//! - **Personal use has no account** (security plan, "Accounts, linking and encryption"): your
//!   devices are your identity. So the profile is you as this device knows you: the name and login
//!   of the account you signed in to the computer with, and the device's own name.
//! - **Personas are separate.** They belong to you, but they aren't who you are signed in as.
//! - **A hosted sign-in,** when the commercial version adds one, would join this; it never
//!   unlocks data.
//!
//! Read from the system each time it's asked, with no prompts. Nothing is written.

use serde::Serialize;

/// You, as this device knows you.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Profile {
    /// Your full name from the system's account, else the login.
    pub name: String,
    /// The login you're signed in to the computer with.
    pub user: String,
    /// This device's name, as its settings show it.
    pub device: String,
    /// `macos`, `windows` or `linux`.
    pub system: String,
}

/// The first field of a Unix account's comment (GECOS), which is the full name where one is set.
fn full_name(gecos: &str) -> Option<String> {
    let name = gecos.split(',').next()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(unix)]
fn account() -> (String, Option<String>) {
    let user = nix::unistd::User::from_uid(nix::unistd::getuid())
        .ok()
        .flatten();
    match user {
        Some(u) => {
            let gecos = u.gecos.to_string_lossy().into_owned();
            (u.name, full_name(&gecos))
        }
        None => (std::env::var("USER").unwrap_or_default(), None),
    }
}

#[cfg(windows)]
fn account() -> (String, Option<String>) {
    (std::env::var("USERNAME").unwrap_or_default(), None)
}

/// The device's name: the Mac's Computer Name ("Sean's MacBook Pro"), Windows' computer name, or
/// the host name.
fn device() -> String {
    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("scutil")
        .args(["--get", "ComputerName"])
        .output()
    {
        let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if out.status.success() && !name.is_empty() {
            return name;
        }
    }
    #[cfg(windows)]
    if let Ok(name) = std::env::var("COMPUTERNAME") {
        return name;
    }
    #[cfg(unix)]
    if let Ok(host) = nix::unistd::gethostname() {
        let host = host.to_string_lossy();
        return host.strip_suffix(".local").unwrap_or(&host).to_owned();
    }
    String::new()
}

/// You, read from the system now.
pub fn current() -> Profile {
    let (user, name) = account();
    Profile {
        name: name.unwrap_or_else(|| user.clone()),
        user,
        device: device(),
        system: std::env::consts::OS.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_name_is_the_first_comment_field() {
        assert_eq!(
            full_name("Ada Lovelace,,,"),
            Some("Ada Lovelace".to_owned())
        );
        assert_eq!(full_name("  "), None);
        assert_eq!(full_name(""), None);
    }

    #[test]
    fn this_device_names_someone() {
        let p = current();
        assert!(!p.user.is_empty(), "a login");
        assert!(!p.name.is_empty(), "a name, at least the login");
        assert_eq!(p.system, std::env::consts::OS);
    }
}
