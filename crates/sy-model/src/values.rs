//! Standard value forms (model v1 §6, D42, D74): what frontmatter, manifests, views and slots must
//! store. Display formatting by region happens elsewhere; this module only judges stored text.
//!
//! The ISO 4217 code list and BCP 47 subtag registry are updatable data, loaded in a later item.
//! Here a currency code must have the right shape, and a locale must be well formed.

/// The kinds of value the model standardizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `2026-10-14`
    Date,
    /// `2026-10-14T16:15:00-07:00` (RFC 3339, offset required)
    DateTime,
    /// `1250.00 USD`
    Money,
    /// `1250.5` (dot decimal, no grouping)
    Number,
    /// `P2W`, `PT1H30M` (ISO 8601)
    Duration,
    /// `en-US` (BCP 47)
    Locale,
    /// `"1.4.0"`, stored as text
    Version,
}

/// How a stored value measures up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The standard form.
    Standard,
    /// A date-time with no offset, read as local time on the device that wrote it (D74). A
    /// warning: the fix adds the offset.
    LocalTime,
    /// Not the standard form, with the reason in plain words.
    NonStandard(&'static str),
}

/// Judges `text` as a value of `kind`.
pub fn check(kind: Kind, text: &str) -> Verdict {
    let ok = |b: bool, why| {
        if b {
            Verdict::Standard
        } else {
            Verdict::NonStandard(why)
        }
    };
    match kind {
        Kind::Date => ok(is_date(text), "not a real YYYY-MM-DD date"),
        Kind::DateTime => datetime(text),
        Kind::Money => ok(
            is_money(text),
            "not an amount, a space and a three-letter currency code",
        ),
        Kind::Number => ok(is_number(text), "not a dot-decimal number without grouping"),
        Kind::Duration => ok(
            is_duration(text),
            "not an ISO 8601 duration such as P2W or PT1H30M",
        ),
        Kind::Locale => {
            if text.contains('_') {
                Verdict::NonStandard("uses an underscore; BCP 47 uses a hyphen, as in en-US")
            } else {
                ok(is_locale(text), "not a well-formed BCP 47 language tag")
            }
        }
        Kind::Version => ok(!text.trim().is_empty(), "empty"),
    }
}

fn digits(s: &str, n: usize) -> Option<u32> {
    (s.len() == n && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

fn is_date(s: &str) -> bool {
    let p: Vec<&str> = s.split('-').collect();
    let [y, m, d] = p.as_slice() else {
        return false;
    };
    let (Some(y), Some(m), Some(d)) = (digits(y, 4), digits(m, 2), digits(d, 2)) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

/// HH:MM:SS with an optional fraction.
fn is_time(s: &str) -> bool {
    let (main, frac) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    if frac.is_some_and(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    let p: Vec<&str> = main.split(':').collect();
    let [h, m, sec] = p.as_slice() else {
        return false;
    };
    // 60 allows a leap second, as RFC 3339 does.
    matches!((digits(h, 2), digits(m, 2), digits(sec, 2)), (Some(h), Some(m), Some(s)) if h < 24 && m < 60 && s <= 60)
}

fn datetime(s: &str) -> Verdict {
    let Some((date, rest)) = s.split_once('T') else {
        return Verdict::NonStandard("needs a T between the date and the time");
    };
    if !is_date(date) {
        return Verdict::NonStandard("not a real YYYY-MM-DD date");
    }
    if let Some(time) = rest.strip_suffix('Z') {
        return if is_time(time) {
            Verdict::Standard
        } else {
            Verdict::NonStandard("not a valid HH:MM:SS time")
        };
    }
    if let Some(i) = rest.rfind(['+', '-']) {
        let (time, offset) = rest.split_at(i);
        let off = &offset[1..];
        let valid_offset = matches!(off.split_once(':'), Some((h, m)) if digits(h, 2).is_some_and(|h| h < 24) && digits(m, 2).is_some_and(|m| m < 60));
        return if is_time(time) && valid_offset {
            Verdict::Standard
        } else {
            Verdict::NonStandard("not a valid time and offset")
        };
    }
    if is_time(rest) {
        Verdict::LocalTime
    } else {
        Verdict::NonStandard("not a valid HH:MM:SS time")
    }
}

fn is_number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    let (int, frac) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    !int.is_empty()
        && int.bytes().all(|b| b.is_ascii_digit())
        && frac.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

fn is_money(s: &str) -> bool {
    matches!(s.split_once(' '), Some((amount, code)) if is_number(amount) && code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()))
}

fn is_duration(s: &str) -> bool {
    let Some(body) = s.strip_prefix('P') else {
        return false;
    };
    let (date, time) = body
        .split_once('T')
        .map_or((body, None), |(a, b)| (a, Some(b)));
    let parts = |part: &str, units: &str| -> Option<usize> {
        let mut n = 0;
        let mut num = String::new();
        let mut last = 0;
        for c in part.chars() {
            if c.is_ascii_digit() || (c == '.' && !num.is_empty()) {
                num.push(c);
            } else {
                let pos = units.find(c)? + 1;
                if num.is_empty() || pos <= last {
                    return None; // units must appear in order, each with a number
                }
                last = pos;
                num.clear();
                n += 1;
            }
        }
        num.is_empty().then_some(n)
    };
    match (parts(date, "YMWD"), time.map(|t| parts(t, "HMS"))) {
        (Some(d), None) => d > 0,
        (Some(_), Some(Some(t))) => t > 0, // a T must be followed by a time part
        _ => false,
    }
}

/// Well formed and in canonical case (BCP 47 / RFC 5646): language, optional title-case script,
/// optional uppercase or numeric region, then variants, extensions and private use, all lowercase.
pub fn is_locale(s: &str) -> bool {
    let lower = |p: &str, n: std::ops::RangeInclusive<usize>| {
        n.contains(&p.len())
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    let mut parts = s.split('-').peekable();
    let Some(lang) = parts.next() else {
        return false;
    };
    if !((2..=3).contains(&lang.len()) || (5..=8).contains(&lang.len()))
        || !lang.bytes().all(|b| b.is_ascii_lowercase())
    {
        return false;
    }
    if let Some(p) = parts.peek()
        && p.len() == 4
        && p.as_bytes()[0].is_ascii_alphabetic()
    {
        if !(p.as_bytes()[0].is_ascii_uppercase() && p[1..].bytes().all(|b| b.is_ascii_lowercase()))
        {
            return false; // a script is title case: Hant
        }
        parts.next();
    }
    if let Some(p) = parts.peek()
        && ((p.len() == 2 && p.bytes().all(|b| b.is_ascii_alphabetic()))
            || (p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit())))
    {
        if !p
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            return false; // a region is uppercase: US
        }
        parts.next();
    }
    while let Some(p) = parts.next() {
        if p.len() == 1 {
            // An extension singleton (or x for private use) needs at least one subtag after it.
            let (min, ok_singleton) = if p == "x" {
                (1, true)
            } else {
                (2, lower(p, 1..=1))
            };
            let mut count = 0;
            while let Some(sub) = parts.peek() {
                if sub.len() == 1 && p != "x" {
                    break;
                }
                if !lower(sub, min..=8) {
                    return false;
                }
                parts.next();
                count += 1;
            }
            if !ok_singleton || count == 0 {
                return false;
            }
        } else if !(lower(p, 5..=8)
            || (p.len() == 4 && p.as_bytes()[0].is_ascii_digit() && lower(p, 4..=4)))
        {
            return false; // a variant: 5 to 8 characters, or 4 starting with a digit
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    fn standard(k: Kind, s: &str) -> bool {
        check(k, s) == Verdict::Standard
    }

    #[test]
    fn dates() {
        for s in ["2026-10-14", "2024-02-29", "2000-02-29"] {
            assert!(standard(Date, s), "{s}");
        }
        for s in [
            "2026-10-32",
            "2026-13-01",
            "2025-02-29",
            "1900-02-29",
            "26-10-14",
            "2026/10/14",
            "14 October 2026",
        ] {
            assert!(!standard(Date, s), "{s}");
        }
    }

    #[test]
    fn date_times() {
        for s in [
            "2026-10-14T16:15:00-07:00",
            "2026-10-14T23:15:00Z",
            "2026-10-14T16:15:00.123+05:30",
            "2016-12-31T23:59:60Z",
        ] {
            assert!(standard(DateTime, s), "{s}");
        }
        assert_eq!(
            check(DateTime, "2026-10-14T09:30:00"),
            Verdict::LocalTime,
            "Obsidian's form (D74)"
        );
        for s in [
            "2026-10-14 16:15:00Z",
            "2026-10-14T16:15Z",
            "2026-10-14T25:00:00Z",
            "2026-10-14T16:15:00+0700",
        ] {
            assert!(matches!(check(DateTime, s), Verdict::NonStandard(_)), "{s}");
        }
    }

    #[test]
    fn money_and_numbers() {
        assert!(standard(Money, "1250.00 USD"));
        assert!(standard(Money, "-3 JPY"));
        for s in ["$1,250.00", "1250.00 usd", "1250.00USD", "1,250.00 USD"] {
            assert!(!standard(Money, s), "{s}");
        }
        for s in ["1250.5", "-0.25", "42"] {
            assert!(standard(Number, s), "{s}");
        }
        for s in ["1,250.5", "1250,5", ".5", "5.", "1e3", ""] {
            assert!(!standard(Number, s), "{s}");
        }
    }

    #[test]
    fn durations() {
        for s in ["P2W", "P1Y2M3D", "PT1H30M", "P1DT12H", "PT0.5S"] {
            assert!(standard(Duration, s), "{s}");
        }
        for s in ["P", "PT", "2W", "P1H", "PT1D", "P2D1Y", "P1.5"] {
            assert!(!standard(Duration, s), "{s}");
        }
    }

    #[test]
    fn locales() {
        for s in [
            "en",
            "en-US",
            "zh-Hant-TW",
            "es-419",
            "de-CH-1996",
            "en-US-u-ca-gregory",
        ] {
            assert!(standard(Locale, s), "{s}");
        }
        assert_eq!(
            check(Locale, "en_US"),
            Verdict::NonStandard("uses an underscore; BCP 47 uses a hyphen, as in en-US")
        );
        for s in [
            "EN-us",
            "e",
            "zh-hant-TW",
            "en-us",
            "en-US-u",
            "en-USA",
            "en-US-abc",
        ] {
            assert!(!standard(Locale, s), "{s}");
        }
    }

    #[test]
    fn versions_are_text() {
        assert!(standard(Version, "1.10"));
        assert!(!standard(Version, " "));
    }
}
