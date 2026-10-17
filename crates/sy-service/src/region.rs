//! Region and formats (Stage 2 item 12, W11): which locale shows values on this device.
//!
//! - **Read from the operating system's own settings,** with no prompts and no location lookups:
//!   the Mac's locale (with the region you chose, even when it differs from the language), Windows'
//!   locale name, or the locale variables elsewhere. The time zone comes from the system too.
//! - **Settings can override it per device** (`region` in `settings.json`).
//! - **Files always keep the standard forms** (model §6). Only what the window shows changes, so
//!   changing the region changes no file.

use serde::Serialize;

/// The locale and time zone to show values in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Region {
    /// A BCP 47 tag, such as `en-US`.
    pub locale: String,
    /// An IANA zone, such as `America/Los_Angeles`, when the system names one.
    pub time_zone: Option<String>,
    /// `setting`, `system`, or `default` when neither says.
    pub source: String,
}

/// A POSIX or Apple locale as a BCP 47 tag: `en_US.UTF-8` is `en-US`, and `en_US@rg=gbzzzz` (US
/// English with UK formats) is `en-GB`.
pub fn bcp47(raw: &str) -> Option<String> {
    let raw = raw.trim().trim_matches('"');
    let (base, modifiers) = raw.split_once('@').unwrap_or((raw, ""));
    let base = base.split('.').next().unwrap_or(base);
    if base.is_empty() || base == "C" || base == "POSIX" {
        return None;
    }
    let mut parts: Vec<String> = base.split(['_', '-']).map(str::to_owned).collect();
    // The region chosen in the Mac's settings, when it differs from the language's.
    let rg = modifiers
        .split(';')
        .find_map(|m| m.strip_prefix("rg="))
        .filter(|r| r.len() >= 2)
        .map(|r| r[..2].to_uppercase());
    if let Some(rg) = rg {
        match parts
            .iter()
            .rposition(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic()))
            .filter(|&i| i > 0)
        {
            Some(i) => parts[i] = rg,
            None => parts.push(rg),
        }
    }
    for (i, p) in parts.iter_mut().enumerate() {
        *p = match (i, p.len()) {
            (0, _) => p.to_lowercase(),
            (_, 2) => p.to_uppercase(),
            (_, 4) => {
                let mut c = p.to_lowercase();
                c[..1].make_ascii_uppercase();
                c
            }
            _ => p.clone(),
        };
    }
    Some(parts.join("-"))
}

fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(cmd).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The system's locale, as the operating system reports it.
fn system_locale() -> Option<String> {
    if cfg!(target_os = "macos") {
        return bcp47(&output("defaults", &["read", "-g", "AppleLocale"])?);
    }
    if cfg!(windows) {
        let text = output(
            "reg",
            &[
                "query",
                r"HKCU\Control Panel\International",
                "/v",
                "LocaleName",
            ],
        )?;
        return text
            .lines()
            .find(|l| l.contains("LocaleName"))
            .and_then(|l| l.split_whitespace().last())
            .and_then(bcp47);
    }
    ["LC_ALL", "LC_TIME", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .and_then(|v| bcp47(&v))
}

/// The system's time zone: `TZ`, or where `/etc/localtime` points.
fn system_time_zone() -> Option<String> {
    if let Ok(tz) = std::env::var("TZ")
        && tz.contains('/')
    {
        return Some(tz.trim_start_matches(':').to_owned());
    }
    let target = std::fs::read_link("/etc/localtime").ok()?;
    let text = target.to_string_lossy();
    text.split_once("zoneinfo/").map(|(_, z)| z.to_owned())
}

/// The region to show values in: the setting, else the system's, else `en-US`.
pub fn effective(setting: Option<&str>) -> Region {
    let time_zone = system_time_zone();
    if let Some(tag) = setting.filter(|s| sy_model::values::is_locale(s)) {
        return Region {
            locale: tag.to_owned(),
            time_zone,
            source: "setting".into(),
        };
    }
    match system_locale() {
        Some(locale) => Region {
            locale,
            time_zone,
            source: "system".into(),
        },
        None => Region {
            locale: "en-US".into(),
            time_zone,
            source: "default".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix_and_apple_locales_become_bcp47() {
        for (raw, want) in [
            ("en_US", Some("en-US")),
            ("en_US.UTF-8", Some("en-US")),
            ("de_DE@euro", Some("de-DE")),
            ("en_US@rg=gbzzzz", Some("en-GB")),
            ("zh_Hans_CN", Some("zh-Hans-CN")),
            ("pt-br", Some("pt-BR")),
            ("ja@rg=jpzzzz", Some("ja-JP")),
            ("C", None),
            ("POSIX", None),
            ("", None),
        ] {
            assert_eq!(bcp47(raw).as_deref(), want, "{raw}");
        }
    }

    #[test]
    fn a_setting_wins_and_a_bad_one_is_ignored() {
        assert_eq!(effective(Some("fr-CA")).source, "setting");
        assert_eq!(effective(Some("fr-CA")).locale, "fr-CA");
        assert_ne!(effective(Some("not a tag!")).source, "setting");
    }
}
