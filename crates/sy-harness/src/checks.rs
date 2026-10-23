//! The built-in measured checks (Stage H, H2; items 8–9).
//!
//! A criterion names a check id; [`bind`] turns it into one of these, or reports that nothing
//! here can run it (a person then decides, D119). Each check reads named evidence the run hands
//! in (a JSON report or a Markdown finding), never the network and never the workspace's files,
//! and returns pass or fail with the reasons. Each ships planted defects ([`Check::fixtures`]):
//! one good example and one bad one per rule, so a check that misses a defect or fires on good
//! work fails its own self-test (HE6).
//!
//! A check's hash covers its id and this file's source, so any change to how checks decide shows
//! in every verdict as a changed hash (the tamper wall, item 11).
//!
//! The evidence shapes, by name (the `evidence` a criterion lists):
//!
//! | Evidence | File | Shape |
//! |---|---|---|
//! | `component-report` | `component-report.json` | `{"nodes": [{"name", "instance_of", "library": bool}]}` |
//! | `token-report` | `token-report.json` | `{"values": [{"node", "property", "value", "token", "tier"}]}` |
//! | `contrast-report` | `contrast-report.json` | `{"text": [{"node", "fg": "#rrggbb", "bg": "#rrggbb", "size_px"}]}` |
//! | `capture` | `capture.json` | `{"app", "build", "viewport": {"width", "height"}, "theme", "time", "captures": [{"theme", "width"}], "supported_widths": [..], "levels": [{"name", "lc": [..]}]}` |
//! | `state-captures` | `state-captures.json` | `{"states": ["empty", "loading", "error", "full"]}` |
//! | `axe-report` | `axe-report.json` | `{"violations": [{"id"}], "keyboard": {"unreachable": [..]}}` |
//! | `sources` | `sources.json` | `{"sources": [{"id", "title", "url" or "path", "date"}]}` |
//! | `finding` | `finding.md` | Markdown; claims cite sources as `[1]` or `[^1]`; a `Confidence: low/medium/high` line |

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};

/// This file, hashed into every check's hash.
const SOURCE: &str = include_str!("checks.rs");

/// The evidence a run hands in: name → parsed JSON, or a Markdown text as a JSON string.
pub type Evidence = BTreeMap<String, Value>;

/// What one check decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    /// `pass`, `fail` or `unknown` (evidence present but unreadable).
    pub result: String,
    /// Why, one line per problem; empty on a pass.
    pub problems: Vec<String>,
}

impl Outcome {
    fn of(problems: Vec<String>) -> Outcome {
        Outcome {
            result: if problems.is_empty() { "pass" } else { "fail" }.to_owned(),
            problems,
        }
    }
    fn unknown(why: String) -> Outcome {
        Outcome {
            result: "unknown".to_owned(),
            problems: vec![why],
        }
    }
}

type Run = fn(&Evidence, Option<&Value>) -> Outcome;

/// One fixture: its name, the evidence, the threshold, and the result the check must give.
pub type Fixture = (&'static str, Evidence, Option<Value>, &'static str);

/// One built-in check.
pub struct Check {
    pub id: &'static str,
    /// The evidence it reads.
    pub reads: &'static [&'static str],
    /// What it decides, in a sentence.
    pub rule: &'static str,
    run: Run,
    /// (name, evidence, threshold, expected result): one good, then the planted defects.
    fixtures: fn() -> Vec<Fixture>,
}

impl Check {
    /// blake3 of the id and this file's source.
    pub fn hash(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(self.id.as_bytes());
        h.update(&[0]);
        h.update(SOURCE.as_bytes());
        h.finalize().to_hex().to_string()
    }

    /// Runs the check; missing evidence is the caller's to report before this.
    pub fn run(&self, evidence: &Evidence, threshold: Option<&Value>) -> Outcome {
        (self.run)(evidence, threshold)
    }

    /// The planted defects and the good example, each with what the check must say.
    pub fn fixtures(&self) -> Vec<Fixture> {
        (self.fixtures)()
    }

    /// Runs every fixture: the ones whose result isn't what was planted.
    pub fn self_test(&self) -> Vec<String> {
        self.fixtures()
            .into_iter()
            .filter_map(|(name, ev, t, want)| {
                let got = self.run(&ev, t.as_ref());
                (got.result != want).then(|| {
                    format!(
                        "{} · {name}: wanted {want}, got {} ({})",
                        self.id,
                        got.result,
                        got.problems.join("; ")
                    )
                })
            })
            .collect()
    }
}

/// Every built-in check, by id.
pub fn all() -> &'static [Check] {
    &CHECKS
}

/// The built-in check for an id, if there is one.
pub fn bind(id: &str) -> Option<&'static Check> {
    CHECKS.iter().find(|c| c.id == id)
}

fn ev(pairs: &[(&str, Value)]) -> Evidence {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}

fn arr<'a>(v: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    v.get(key).and_then(Value::as_array)
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn name_of(v: &Value) -> String {
    ["node", "name", "id"]
        .iter()
        .map(|k| s(v, k))
        .find(|n| !n.is_empty())
        .unwrap_or("(unnamed)")
        .to_owned()
}

// ---- design ------------------------------------------------------------------------------------

fn library_instances(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(nodes) = e.get("component-report").and_then(|v| arr(v, "nodes")) else {
        return Outcome::unknown("component-report has no `nodes` list".to_owned());
    };
    Outcome::of(
        nodes
            .iter()
            .filter(|n| {
                n.get("library").and_then(Value::as_bool) != Some(true)
                    || s(n, "instance_of").is_empty()
            })
            .map(|n| format!("{} isn't an instance of a library component", name_of(n)))
            .collect(),
    )
}

fn on_token(e: &Evidence, t: Option<&Value>) -> Outcome {
    let Some(values) = e.get("token-report").and_then(|v| arr(v, "values")) else {
        return Outcome::unknown("token-report has no `values` list".to_owned());
    };
    let tiers: Option<&[&str]> = match t.and_then(Value::as_str) {
        Some("semantic-or-component") => Some(&["semantic", "component"]),
        Some("semantic") => Some(&["semantic"]),
        _ => None,
    };
    let mut out = Vec::new();
    for v in values {
        let what = format!("{} {} {}", name_of(v), s(v, "property"), s(v, "value"));
        if s(v, "token").is_empty() {
            out.push(format!("{what}: a raw value, no token"));
        } else if let Some(ok) = tiers
            && !ok.contains(&s(v, "tier"))
        {
            out.push(format!(
                "{what}: token {} is {} tier, not {}",
                s(v, "token"),
                if s(v, "tier").is_empty() {
                    "an unknown"
                } else {
                    s(v, "tier")
                },
                ok.join(" or ")
            ));
        }
    }
    Outcome::of(out)
}

/// APCA-W3 0.0.98G-4g: the contrast of text `fg` on `bg`, as Lc (positive for dark on light).
pub fn apca(fg: (u8, u8, u8), bg: (u8, u8, u8)) -> f64 {
    let y = |(r, g, b): (u8, u8, u8)| {
        let c = |x: u8| (f64::from(x) / 255.0).powf(2.4);
        let y = 0.212_672_9 * c(r) + 0.715_152_2 * c(g) + 0.072_175 * c(b);
        if y < 0.022 {
            y + (0.022 - y).powf(1.414)
        } else {
            y
        }
    };
    let (yt, yb) = (y(fg), y(bg));
    if (yb - yt).abs() < 0.0005 {
        return 0.0;
    }
    let out = if yb > yt {
        let sapc = (yb.powf(0.56) - yt.powf(0.57)) * 1.14;
        if sapc < 0.1 { 0.0 } else { sapc - 0.027 }
    } else {
        let sapc = (yb.powf(0.65) - yt.powf(0.62)) * 1.14;
        if sapc > -0.1 { 0.0 } else { sapc + 0.027 }
    };
    out * 100.0
}

fn hex(c: &str) -> Option<(u8, u8, u8)> {
    let h = c.trim().trim_start_matches('#');
    let h = if h.len() == 3 {
        h.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        h.to_owned()
    };
    if h.len() != 6 {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

fn contrast_apca(e: &Evidence, t: Option<&Value>) -> Outcome {
    let Some(text) = e.get("contrast-report").and_then(|v| arr(v, "text")) else {
        return Outcome::unknown("contrast-report has no `text` list".to_owned());
    };
    // Bronze, as the criterion states it: Lc 75 under 16 px, Lc 60 at 16 px and above.
    if t.and_then(Value::as_str).is_some_and(|l| l != "bronze") {
        return Outcome::unknown(format!("no APCA level {}", t.unwrap_or(&Value::Null)));
    }
    let mut out = Vec::new();
    for x in text {
        let (Some(fg), Some(bg)) = (hex(s(x, "fg")), hex(s(x, "bg"))) else {
            out.push(format!("{}: colors aren't #rrggbb", name_of(x)));
            continue;
        };
        let size = x.get("size_px").and_then(Value::as_f64).unwrap_or(0.0);
        let need = if size >= 16.0 { 60.0 } else { 75.0 };
        let lc = apca(fg, bg).abs();
        if lc < need {
            out.push(format!(
                "{} at {size} px: Lc {lc:.1}, needs {need}",
                name_of(x)
            ));
        }
    }
    Outcome::of(out)
}

fn drawn_levels(e: &Evidence, t: Option<&Value>) -> Outcome {
    let Some(levels) = e.get("capture").and_then(|v| arr(v, "levels")) else {
        return Outcome::unknown("capture has no `levels` list".to_owned());
    };
    let gap = t.and_then(Value::as_f64).unwrap_or(12.0);
    // Each level's measured range, most emphasis first.
    let ranges: Vec<(String, f64, f64)> = levels
        .iter()
        .map(|l| {
            let lc: Vec<f64> = match l.get("lc") {
                Some(Value::Array(a)) => a.iter().filter_map(Value::as_f64).map(f64::abs).collect(),
                Some(v) => v.as_f64().map(f64::abs).into_iter().collect(),
                None => Vec::new(),
            };
            let lo = lc.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = lc.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            (name_of(l), lo, hi)
        })
        .collect();
    let mut out = Vec::new();
    for (n, lo, _) in &ranges {
        if !lo.is_finite() {
            out.push(format!("{n}: no measured Lc"));
        }
    }
    for w in ranges.windows(2) {
        let ((a, a_lo, _), (b, _, b_hi)) = (&w[0], &w[1]);
        if a_lo.is_finite() && b_hi.is_finite() {
            if b_hi >= a_lo {
                out.push(format!("{b} overlaps {a} (Lc {b_hi:.0} against {a_lo:.0})"));
            } else if a_lo - b_hi < gap {
                out.push(format!(
                    "{a} and {b} are Lc {:.0} apart, need {gap}",
                    a_lo - b_hi
                ));
            }
        }
    }
    Outcome::of(out)
}

fn state_matrix(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(states) = e.get("state-captures").and_then(|v| arr(v, "states")) else {
        return Outcome::unknown("state-captures has no `states` list".to_owned());
    };
    let have: BTreeSet<String> = states
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_lowercase)
        .collect();
    Outcome::of(
        ["empty", "loading", "error", "full"]
            .iter()
            .filter(|s| !have.contains(**s))
            .map(|s| format!("no {s} state drawn"))
            .collect(),
    )
}

fn keyboard_path(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(report) = e.get("axe-report") else {
        return Outcome::unknown("no axe-report".to_owned());
    };
    const KEYBOARD: &[&str] = &[
        "focus-order-semantics",
        "frame-focusable-content",
        "nested-interactive",
        "scrollable-region-focusable",
        "tabindex",
        "accesskeys",
        "focusable-no-name",
    ];
    let mut out: Vec<String> = arr(report, "violations")
        .into_iter()
        .flatten()
        .filter(|v| KEYBOARD.contains(&s(v, "id")))
        .map(|v| format!("axe {}", s(v, "id")))
        .collect();
    if let Some(u) = report.get("keyboard").and_then(|k| arr(k, "unreachable")) {
        out.extend(u.iter().map(|n| {
            format!(
                "{} can't be reached with the keyboard",
                n.as_str().unwrap_or("a control")
            )
        }));
    }
    Outcome::of(out)
}

// ---- captures ----------------------------------------------------------------------------------

fn provenance(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = e.get("capture") else {
        return Outcome::unknown("no capture".to_owned());
    };
    let mut out: Vec<String> = ["app", "build", "theme", "time"]
        .iter()
        .filter(|k| s(c, k).trim().is_empty())
        .map(|k| format!("the capture doesn't say its {k}"))
        .collect();
    let vp = c.get("viewport");
    for k in ["width", "height"] {
        if vp.and_then(|v| v.get(k)).and_then(Value::as_u64).is_none() {
            out.push(format!("the capture doesn't say its viewport {k}"));
        }
    }
    if !s(c, "time").is_empty() && chrono::DateTime::parse_from_rfc3339(s(c, "time")).is_err() {
        out.push(format!(
            "the capture's time {} isn't a date and time",
            s(c, "time")
        ));
    }
    Outcome::of(out)
}

fn capture_matrix(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = e.get("capture") else {
        return Outcome::unknown("no capture".to_owned());
    };
    let caps = arr(c, "captures").cloned().unwrap_or_default();
    let widths: Vec<u64> = arr(c, "supported_widths")
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .collect();
    if widths.is_empty() {
        return Outcome::unknown("the capture doesn't list its supported widths".to_owned());
    }
    let (lo, hi) = (*widths.iter().min().unwrap(), *widths.iter().max().unwrap());
    let mut out = Vec::new();
    for theme in ["light", "dark"] {
        for w in [lo, hi] {
            let has = caps.iter().any(|x| {
                s(x, "theme") == theme && x.get("width").and_then(Value::as_u64) == Some(w)
            });
            if !has {
                out.push(format!("no {theme} capture at {w} px"));
            }
        }
    }
    out.dedup();
    Outcome::of(out)
}

// ---- research ----------------------------------------------------------------------------------

static CITE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\^?([A-Za-z0-9_-]+)\]").expect("valid pattern"));
static CONFIDENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^\W*confidence\W*:?\W*(low|medium|high)\b").expect("valid pattern")
});
static TIMELY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(currently|now|today|latest|recent|recently|this year|so far|to date|nowadays)\b",
    )
    .expect("valid pattern")
});
static QUOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""([^"]+)"|“([^”]+)”"#).expect("valid pattern"));
static DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{4}(-\d{2}(-\d{2})?)?$").expect("valid pattern"));

/// The finding's claims: each paragraph or list item outside headings, footnote definitions and
/// the confidence line.
fn claims(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.trim().is_empty() {
            out.push(cur.trim().to_owned());
        }
        cur.clear();
    };
    let mut in_front = text.starts_with("---\n");
    for (i, line) in text.lines().enumerate() {
        let l = line.trim();
        if in_front {
            if i > 0 && l == "---" {
                in_front = false;
            }
            continue;
        }
        let item = l.starts_with("- ")
            || l.starts_with("* ")
            || l.chars().next().is_some_and(|c| c.is_ascii_digit()) && l.contains(". ");
        if l.is_empty()
            || l.starts_with('#')
            || l.starts_with("[^")
            || CONFIDENCE.is_match(l)
            || item
        {
            flush(&mut cur, &mut out);
            if item {
                cur.push_str(l);
                flush(&mut cur, &mut out);
            }
            continue;
        }
        cur.push(' ');
        cur.push_str(l);
    }
    flush(&mut cur, &mut out);
    out
}

fn sources(e: &Evidence) -> Option<&Vec<Value>> {
    e.get("sources").and_then(|v| arr(v, "sources"))
}

fn finding(e: &Evidence) -> Option<&str> {
    e.get("finding").and_then(Value::as_str)
}

fn short(t: &str) -> String {
    let w: Vec<&str> = t.split_whitespace().take(8).collect();
    format!("\"{}…\"", w.join(" "))
}

fn citations_resolve(e: &Evidence, _: Option<&Value>) -> Outcome {
    let (Some(f), Some(src)) = (finding(e), sources(e)) else {
        return Outcome::unknown("needs a finding and a sources list".to_owned());
    };
    let known: BTreeMap<String, &Value> = src.iter().map(|x| (s(x, "id").to_owned(), x)).collect();
    let mut out = Vec::new();
    for c in claims(f) {
        let ids: Vec<String> = CITE.captures_iter(&c).map(|m| m[1].to_owned()).collect();
        if ids.is_empty() {
            out.push(format!("{} cites no source", short(&c)));
        }
        for id in ids {
            match known.get(&id) {
                None => out.push(format!(
                    "{} cites [{id}], which isn't in the sources",
                    short(&c)
                )),
                Some(x) => {
                    let url = s(x, "url");
                    if !(url.starts_with("https://") || url.starts_with("http://"))
                        && s(x, "path").is_empty()
                    {
                        out.push(format!("source [{id}] has no address to open"));
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    Outcome::of(out)
}

fn dates(e: &Evidence, _: Option<&Value>) -> Outcome {
    let (Some(f), Some(src)) = (finding(e), sources(e)) else {
        return Outcome::unknown("needs a finding and a sources list".to_owned());
    };
    let mut out: Vec<String> = src
        .iter()
        .filter(|x| !DATE.is_match(s(x, "date")))
        .map(|x| format!("source [{}] has no date", s(x, "id")))
        .collect();
    for c in claims(f) {
        for sentence in c.split_inclusive(['.', '!', '?']) {
            if TIMELY.is_match(sentence) && !sentence.to_lowercase().contains("as of") {
                out.push(format!(
                    "{} is about now but doesn't say as of when",
                    short(sentence.trim())
                ));
            }
        }
    }
    Outcome::of(out)
}

fn confidence_stated(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(f) = finding(e) else {
        return Outcome::unknown("no finding".to_owned());
    };
    Outcome::of(if CONFIDENCE.is_match(f) {
        Vec::new()
    } else {
        vec!["the finding doesn't state its confidence (low, medium or high)".to_owned()]
    })
}

fn quote_length(e: &Evidence, t: Option<&Value>) -> Outcome {
    let Some(f) = finding(e) else {
        return Outcome::unknown("no finding".to_owned());
    };
    let max = t.and_then(Value::as_u64).unwrap_or(15) as usize;
    Outcome::of(
        QUOTE
            .captures_iter(f)
            .filter_map(|m| m.get(1).or(m.get(2)))
            .filter(|q| q.as_str().split_whitespace().count() > max)
            .map(|q| {
                format!(
                    "a quote runs {} words, over {max}: {}",
                    q.as_str().split_whitespace().count(),
                    short(q.as_str())
                )
            })
            .collect(),
    )
}

// ---- the table ---------------------------------------------------------------------------------

fn good_capture() -> Value {
    json!({
        "app": "sample", "build": "1.4.0+5", "viewport": {"width": 1440, "height": 900},
        "theme": "light", "time": "2026-10-23T09:00:00Z",
        "captures": [
            {"theme": "light", "width": 360}, {"theme": "light", "width": 1440},
            {"theme": "dark", "width": 360}, {"theme": "dark", "width": 1440}
        ],
        "supported_widths": [360, 768, 1440],
        "levels": [
            {"name": "primary", "lc": [92, 95]},
            {"name": "secondary", "lc": [74, 78]},
            {"name": "tertiary", "lc": [55, 60]}
        ]
    })
}

fn with(mut v: Value, f: impl FnOnce(&mut Value)) -> Value {
    f(&mut v);
    v
}

const GOOD_FINDING: &str = "# Finding\n\nConfidence: medium\n\nSkeleton screens cut perceived wait in two lab studies [1][2].\n\n- As of 2026-09, most surveyed teams use them on lists [2].\n\n[^1]: a note\n";

fn good_sources() -> Value {
    json!({"sources": [
        {"id": "1", "title": "A lab study", "url": "https://example.org/a", "date": "2024-03"},
        {"id": "2", "title": "A survey", "url": "https://example.org/b", "date": "2026-09-14"}
    ]})
}

static CHECKS: LazyLock<Vec<Check>> = LazyLock::new(|| {
    vec![
        Check {
            id: "design.library-instances",
            reads: &["component-report"],
            rule: "Every node is an instance of a library component.",
            run: library_instances,
            fixtures: || {
                let good =
                    json!({"nodes": [{"name": "Save", "instance_of": "Button", "library": true}]});
                vec![
                    ("good", ev(&[("component-report", good)]), None, "pass"),
                    (
                        "hand-drawn",
                        ev(&[(
                            "component-report",
                            json!({"nodes": [{"name": "Save", "instance_of": null, "library": false}]}),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "local component",
                        ev(&[(
                            "component-report",
                            json!({"nodes": [{"name": "Save", "instance_of": "Button", "library": false}]}),
                        )]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "values.on-token",
            reads: &["token-report"],
            rule: "Every value comes from a token; with a tier threshold, from that tier.",
            run: on_token,
            fixtures: || {
                let v = |token: Value, tier: &str| json!({"values": [{"node": "Card", "property": "fill", "value": "#ffffff", "token": token, "tier": tier}]});
                let t = Some(json!("semantic-or-component"));
                vec![
                    (
                        "good",
                        ev(&[("token-report", v(json!("color.surface"), "semantic"))]),
                        t.clone(),
                        "pass",
                    ),
                    (
                        "raw value",
                        ev(&[("token-report", v(Value::Null, ""))]),
                        t.clone(),
                        "fail",
                    ),
                    (
                        "primitive token",
                        ev(&[("token-report", v(json!("gray.0"), "primitive"))]),
                        t.clone(),
                        "fail",
                    ),
                    (
                        "primitive allowed without a tier rule",
                        ev(&[("token-report", v(json!("gray.0"), "primitive"))]),
                        None,
                        "pass",
                    ),
                ]
            },
        },
        Check {
            id: "a11y.contrast-apca",
            reads: &["contrast-report"],
            rule: "Text meets APCA Bronze: Lc 75 under 16 px, Lc 60 at 16 px and above.",
            run: contrast_apca,
            fixtures: || {
                let t = |fg: &str, size: f64| json!({"text": [{"node": "Body", "fg": fg, "bg": "#ffffff", "size_px": size}]});
                let b = Some(json!("bronze"));
                vec![
                    (
                        "good",
                        ev(&[("contrast-report", t("#222222", 14.0))]),
                        b.clone(),
                        "pass",
                    ),
                    (
                        "light small text",
                        ev(&[("contrast-report", t("#888888", 14.0))]),
                        b.clone(),
                        "fail",
                    ),
                    (
                        "light large text passes at 60",
                        ev(&[("contrast-report", t("#777777", 18.0))]),
                        b.clone(),
                        "pass",
                    ),
                    (
                        "too light even large",
                        ev(&[("contrast-report", t("#aaaaaa", 18.0))]),
                        b.clone(),
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "emphasis.drawn-levels",
            reads: &["capture"],
            rule: "Each text level is at least the threshold in Lc from the next, and none overlap.",
            run: drawn_levels,
            fixtures: || {
                let t = Some(json!(12));
                vec![
                    (
                        "good",
                        ev(&[("capture", good_capture())]),
                        t.clone(),
                        "pass",
                    ),
                    (
                        "too close",
                        ev(&[(
                            "capture",
                            with(good_capture(), |c| c["levels"][1]["lc"] = json!([84, 86])),
                        )]),
                        t.clone(),
                        "fail",
                    ),
                    (
                        "overlapping",
                        ev(&[(
                            "capture",
                            with(good_capture(), |c| c["levels"][2]["lc"] = json!([58, 76])),
                        )]),
                        t.clone(),
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "ux.state-matrix",
            reads: &["state-captures"],
            rule: "Empty, loading, error and full are all drawn.",
            run: state_matrix,
            fixtures: || {
                vec![
                    (
                        "good",
                        ev(&[(
                            "state-captures",
                            json!({"states": ["Empty", "loading", "error", "full"]}),
                        )]),
                        None,
                        "pass",
                    ),
                    (
                        "no error state",
                        ev(&[(
                            "state-captures",
                            json!({"states": ["empty", "loading", "full"]}),
                        )]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "a11y.keyboard-path",
            reads: &["axe-report"],
            rule: "No keyboard violation, and every control reached with the keyboard.",
            run: keyboard_path,
            fixtures: || {
                vec![
                    (
                        "good",
                        ev(&[(
                            "axe-report",
                            json!({"violations": [{"id": "color-contrast"}], "keyboard": {"unreachable": []}}),
                        )]),
                        None,
                        "pass",
                    ),
                    (
                        "tabindex",
                        ev(&[("axe-report", json!({"violations": [{"id": "tabindex"}]}))]),
                        None,
                        "fail",
                    ),
                    (
                        "unreachable",
                        ev(&[(
                            "axe-report",
                            json!({"violations": [], "keyboard": {"unreachable": ["Filter menu"]}}),
                        )]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "capture.provenance",
            reads: &["capture"],
            rule: "The capture says its app, build, viewport, theme and time.",
            run: provenance,
            fixtures: || {
                vec![
                    ("good", ev(&[("capture", good_capture())]), None, "pass"),
                    (
                        "no build",
                        ev(&[("capture", with(good_capture(), |c| c["build"] = json!("")))]),
                        None,
                        "fail",
                    ),
                    (
                        "no viewport",
                        ev(&[(
                            "capture",
                            with(good_capture(), |c| {
                                c.as_object_mut().unwrap().remove("viewport");
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "bad time",
                        ev(&[(
                            "capture",
                            with(good_capture(), |c| c["time"] = json!("yesterday")),
                        )]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "capture.matrix",
            reads: &["capture"],
            rule: "Captures cover light and dark at the narrowest and widest supported widths.",
            run: capture_matrix,
            fixtures: || {
                vec![
                    ("good", ev(&[("capture", good_capture())]), None, "pass"),
                    (
                        "no dark wide",
                        ev(&[(
                            "capture",
                            with(good_capture(), |c| {
                                c["captures"].as_array_mut().unwrap().pop();
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "research.citations-resolve",
            reads: &["finding", "sources"],
            rule: "Every claim cites a source, and every cited source is in the list with an address.",
            run: citations_resolve,
            fixtures: || {
                vec![
                    (
                        "good",
                        ev(&[
                            ("finding", json!(GOOD_FINDING)),
                            ("sources", good_sources()),
                        ]),
                        None,
                        "pass",
                    ),
                    (
                        "uncited claim",
                        ev(&[
                            (
                                "finding",
                                json!(format!("{GOOD_FINDING}\nTeams love them.\n")),
                            ),
                            ("sources", good_sources()),
                        ]),
                        None,
                        "fail",
                    ),
                    (
                        "missing source",
                        ev(&[
                            ("finding", json!(GOOD_FINDING.replace("[2].", "[3]."))),
                            ("sources", good_sources()),
                        ]),
                        None,
                        "fail",
                    ),
                    (
                        "no address",
                        ev(&[
                            ("finding", json!(GOOD_FINDING)),
                            (
                                "sources",
                                with(good_sources(), |v| v["sources"][0]["url"] = json!("")),
                            ),
                        ]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "research.dates",
            reads: &["finding", "sources"],
            rule: "Every source has a date, and every claim about now says as of when.",
            run: dates,
            fixtures: || {
                vec![
                    (
                        "good",
                        ev(&[
                            ("finding", json!(GOOD_FINDING)),
                            ("sources", good_sources()),
                        ]),
                        None,
                        "pass",
                    ),
                    (
                        "undated source",
                        ev(&[
                            ("finding", json!(GOOD_FINDING)),
                            (
                                "sources",
                                with(good_sources(), |v| v["sources"][1]["date"] = json!("")),
                            ),
                        ]),
                        None,
                        "fail",
                    ),
                    (
                        "now without as of",
                        ev(&[
                            (
                                "finding",
                                json!(
                                    GOOD_FINDING.replace("As of 2026-09, most", "Currently most")
                                ),
                            ),
                            ("sources", good_sources()),
                        ]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "research.confidence-stated",
            reads: &["finding"],
            rule: "The finding states its confidence: low, medium or high.",
            run: confidence_stated,
            fixtures: || {
                vec![
                    (
                        "good",
                        ev(&[("finding", json!(GOOD_FINDING))]),
                        None,
                        "pass",
                    ),
                    (
                        "no confidence",
                        ev(&[(
                            "finding",
                            json!(GOOD_FINDING.replace("Confidence: medium\n", "")),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "not a level",
                        ev(&[(
                            "finding",
                            json!(GOOD_FINDING.replace("medium", "fairly sure")),
                        )]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "research.quote-length",
            reads: &["finding"],
            rule: "No quote runs longer than the threshold in words.",
            run: quote_length,
            fixtures: || {
                let t = Some(json!(15));
                vec![
                    (
                        "good",
                        ev(&[(
                            "finding",
                            json!(format!(
                                "{GOOD_FINDING}\nOne lead said \"we ship skeletons first\" [2].\n"
                            )),
                        )]),
                        t.clone(),
                        "pass",
                    ),
                    (
                        "long quote",
                        ev(&[(
                            "finding",
                            json!(format!(
                                "{GOOD_FINDING}\nShe said “one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen” [2].\n"
                            )),
                        )]),
                        t.clone(),
                        "fail",
                    ),
                ]
            },
        },
    ]
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apca_matches_the_reference_values() {
        let near = |a: f64, b: f64| (a - b).abs() < 0.2;
        assert!(
            near(apca((0, 0, 0), (255, 255, 255)), 106.04),
            "{}",
            apca((0, 0, 0), (255, 255, 255))
        );
        assert!(
            near(apca((255, 255, 255), (0, 0, 0)), -107.88),
            "{}",
            apca((255, 255, 255), (0, 0, 0))
        );
        assert!(
            near(apca((0x88, 0x88, 0x88), (255, 255, 255)), 63.06),
            "{}",
            apca((0x88, 0x88, 0x88), (255, 255, 255))
        );
    }

    #[test]
    fn every_check_catches_its_planted_defects_and_passes_good_work() {
        for c in all() {
            assert!(c.self_test().is_empty(), "{:?}", c.self_test());
            let f = c.fixtures();
            assert_eq!(
                f[0].3, "pass",
                "{}: the first fixture is the good one",
                c.id
            );
            assert!(
                f.iter().any(|x| x.3 == "fail"),
                "{}: at least one planted defect",
                c.id
            );
            assert_eq!(c.hash().len(), 64);
        }
        let ids: BTreeSet<&str> = all().iter().map(|c| c.id).collect();
        assert_eq!(ids.len(), all().len(), "ids are unique");
    }
}
