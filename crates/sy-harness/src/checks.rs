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
//! | `context` | `context.json` | `{"subject", "sources": [{"id", "kind", "path" or "url"}], "expectations": [{"id", "statement", "sources": [..], "layer", "for": [who] (IA and content)}], "skipped_layers": [{"layer", "reason"}], "stage", "audience": [{"who", "journey"}], "interactive": [{"id", "name", "can_disable"}], "triggers": [{"id", "name", "transition"}]}`; a `reference` or `northstar` source has `"viewed": true` |
//! | `states` | `states.json` | `{"states": [{"id", "kind", "trigger", "derived_from": [..], "of": [element or trigger ids], "capture", "skip", "representative", "viewport": {"width", "height"}, "dpr", "viewed": [scale, ..]}]}` |
//! | `correction` | `correction.json` | Synapse's own proposal, measured by [`crate::steward::Steward::evidence`]: see [`steward`] |
//! | `findings` | `findings.json` | `{"findings": [{"id", "state", "region": [x, y, w, h], "expected", "expected_from": [..], "observed", "class", "severity", "detail_px", "viewed_scale", "verdict", "recommendation", "layer", "why_now"}], "answers": [{"expectation", "result": "met" or "issue" or "inconclusive", "states": [..], "findings": [..], "motion": [..], "reason"}]}` |

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};

/// This file, hashed into every check's hash.
const SOURCE: &str = include_str!("checks.rs");
/// Synapse's own checks (Stage L, L1.4), hashed in too: they are part of the same table.
const STEWARD_SOURCE: &str = include_str!("checks/steward.rs");

mod steward;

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
        h.update(STEWARD_SOURCE.as_bytes());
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

// ---- context-bound review (D148; v2 coverage, D154; v3 layers and stage, D155; v4 audience) -----------------------------------------------------------

/// What a source can be: the context a review infers the desired result from.
const SOURCE_KINDS: [&str; 8] = [
    "code",
    "reference",
    "northstar",
    "plan",
    "spec",
    "design",
    "prior-review",
    "other",
];
/// The kinds of state a review covers.
const STATE_KINDS: [&str; 11] = [
    "default",
    "hover",
    "focus",
    "active",
    "disabled",
    "triggered",
    "intermediate",
    "loading",
    "empty",
    "error",
    "other",
];
/// What a finding is, so a visual call is never confused with its cause.
const FINDING_CLASSES: [&str; 4] = ["visual", "implementation", "technical", "solution-risk"];
const SEVERITIES: [&str; 3] = ["blocker", "major", "minor"];
/// The layers a review's expectations cover (v3, D155): the look against its references, the
/// states, motion, information architecture and content, and the approach itself.
pub const LAYERS: [&str; 5] = ["fidelity", "state", "motion", "ia-content", "solution"];
/// The project's stage; a finding's severity follows it.
const STAGES: [&str; 3] = ["exploration", "work-in-progress", "release"];
/// Source kinds that are pictures of the desired result, so a review must open them.
const PICTURE_KINDS: [&str; 2] = ["reference", "northstar"];
/// Device pixels a detail needs before a call on it can be an issue rather than inconclusive.
const MIN_DETAIL_DEVICE_PX: f64 = 4.0;

fn ids_of(v: Option<&Vec<Value>>) -> BTreeSet<String> {
    v.into_iter()
        .flatten()
        .map(|x| s(x, "id").to_owned())
        .filter(|x| !x.is_empty())
        .collect()
}

fn str_list(v: &Value, key: &str) -> Vec<String> {
    arr(v, key)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Every id a finding or a state may cite: the sources and the expectations.
fn context_ids(e: &Evidence) -> BTreeSet<String> {
    let c = e.get("context");
    let mut ids = ids_of(c.and_then(|c| arr(c, "sources")));
    ids.extend(ids_of(c.and_then(|c| arr(c, "expectations"))));
    ids
}

/// The interactive elements or triggers the context lists: id → the item. A count where a list
/// belongs is reported by `review.context`; here it reads as none.
fn inventory(c: &Value, key: &str) -> BTreeMap<String, Value> {
    arr(c, key)
        .into_iter()
        .flatten()
        .filter(|x| !s(x, "id").is_empty())
        .map(|x| (s(x, "id").to_owned(), x.clone()))
        .collect()
}

/// A list's ids for a message, the first few then how many more.
fn some_ids(ids: &[String]) -> String {
    let head = ids.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
    if ids.len() > 6 {
        format!("{head} and {} more", ids.len() - 6)
    } else {
        head
    }
}

fn review_context(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(c) = e.get("context") else {
        return Outcome::unknown("no context".to_owned());
    };
    let mut out = Vec::new();
    let sources = arr(c, "sources").cloned().unwrap_or_default();
    if sources.is_empty() {
        out.push("no source the desired result is inferred from".to_owned());
    }
    for (i, src) in sources.iter().enumerate() {
        let id = s(src, "id");
        if id.is_empty() {
            out.push(format!("source {} has no id", i + 1));
        }
        if !SOURCE_KINDS.contains(&s(src, "kind")) {
            out.push(format!(
                "source {id}: kind `{}` isn't one of {SOURCE_KINDS:?}",
                s(src, "kind")
            ));
        }
        if s(src, "path").is_empty() && s(src, "url").is_empty() {
            out.push(format!("source {id} says neither a path nor a URL"));
        }
    }
    let known = ids_of(Some(&sources));
    let exp = arr(c, "expectations").cloned().unwrap_or_default();
    if exp.is_empty() {
        out.push("no expectation is inferred from the sources".to_owned());
    }
    for x in &exp {
        let cites = str_list(x, "sources");
        if cites.is_empty() {
            out.push(format!("expectation {} cites no source", s(x, "id")));
        }
        for c in cites.iter().filter(|c| !known.contains(*c)) {
            out.push(format!(
                "expectation {} cites unknown source {c}",
                s(x, "id")
            ));
        }
    }
    // v2 (D154): each element and trigger by id, so coverage can be checked against it
    for key in ["interactive", "triggers"] {
        match c.get(key) {
            Some(Value::Array(items)) => {
                let mut seen = BTreeSet::new();
                for (i, x) in items.iter().enumerate() {
                    let id = s(x, "id");
                    if id.is_empty() || s(x, "name").is_empty() {
                        out.push(format!("{key} item {} needs an id and a name", i + 1));
                    } else if !seen.insert(id.to_owned()) {
                        out.push(format!("{key}: id {id} is listed twice"));
                    }
                }
            }
            Some(Value::Number(_)) => out.push(format!(
                "`{key}` is a count; list each one with an id and a name, so the states can be checked against it"
            )),
            _ => out.push(format!(
                "no `{key}` list (an empty list when there are none)"
            )),
        }
    }
    // v3 (D155): the stage, each expectation's layer, every layer covered, every picture opened
    if !STAGES.contains(&s(c, "stage")) {
        out.push(format!(
            "the context doesn't say the project's stage (one of {STAGES:?}); severity follows it"
        ));
    }
    for x in &exp {
        if !LAYERS.contains(&s(x, "layer")) {
            out.push(format!(
                "expectation {}: layer `{}` isn't one of {LAYERS:?}",
                s(x, "id"),
                s(x, "layer")
            ));
        }
    }
    let skipped: Vec<&Value> = arr(c, "skipped_layers").into_iter().flatten().collect();
    for layer in LAYERS {
        let covered = exp.iter().any(|x| s(x, "layer") == layer);
        let skip = skipped
            .iter()
            .any(|k| s(k, "layer") == layer && !s(k, "reason").trim().is_empty());
        if !covered && !skip {
            out.push(format!(
                "no expectation in the {layer} layer (infer one from the sources, or skip the layer with a reason in `skipped_layers`)"
            ));
        }
    }
    // v4: who the work is for, and the journey checked; each IA and content expectation names
    // whom it serves, so a review has something the screen can fail besides its own goals
    let audience: Vec<&Value> = arr(c, "audience").into_iter().flatten().collect();
    if audience.is_empty() {
        out.push(
            "no `audience`: say who the work is for and the journey you check (`who`, `journey`)"
                .to_owned(),
        );
    }
    let mut who = BTreeSet::new();
    for (i, a) in audience.iter().enumerate() {
        if s(a, "who").trim().is_empty() || s(a, "journey").trim().is_empty() {
            out.push(format!("audience {} needs a `who` and a `journey`", i + 1));
        } else {
            who.insert(s(a, "who"));
        }
    }
    for x in exp.iter().filter(|x| s(x, "layer") == "ia-content") {
        let serves = str_list(x, "for");
        if serves.is_empty() {
            out.push(format!(
                "expectation {} (IA and content) doesn't say whom it serves (`for`, one of the audience)",
                s(x, "id")
            ));
        }
        for w in serves.iter().filter(|w| !who.contains(w.as_str())) {
            out.push(format!(
                "expectation {} is for {w}, who isn't in the audience",
                s(x, "id")
            ));
        }
    }
    for src in sources
        .iter()
        .filter(|x| PICTURE_KINDS.contains(&s(x, "kind")))
    {
        if src.get("viewed").and_then(Value::as_bool) != Some(true) {
            out.push(format!(
                "{} source {} was never opened (`viewed`: true once it's been looked at)",
                s(src, "kind"),
                s(src, "id")
            ));
        }
    }
    Outcome::of(out)
}

/// The kinds each interactive element needs, and each trigger.
const ELEMENT_KINDS: [&str; 4] = ["hover", "focus", "active", "disabled"];
const TRIGGER_KINDS: [&str; 2] = ["triggered", "intermediate"];

fn review_states(e: &Evidence, _: Option<&Value>) -> Outcome {
    let (Some(c), Some(st)) = (e.get("context"), e.get("states")) else {
        return Outcome::unknown("no context or no states".to_owned());
    };
    let states = arr(st, "states").cloned().unwrap_or_default();
    let known = context_ids(e);
    let elements = inventory(c, "interactive");
    let triggers = inventory(c, "triggers");
    let mut out = Vec::new();
    if !states.iter().any(|x| s(x, "kind") == "default") {
        out.push("no default state".to_owned());
    }
    for x in &states {
        let id = s(x, "id");
        let kind = s(x, "kind");
        if !STATE_KINDS.contains(&kind) {
            out.push(format!(
                "state {id}: kind `{kind}` isn't one of {STATE_KINDS:?}"
            ));
        }
        if kind != "default" && x.get("trigger").is_none_or(Value::is_null) {
            out.push(format!("state {id} ({kind}) doesn't say how it's reached"));
        }
        let captured = !s(x, "capture").is_empty();
        if !captured && s(x, "skip").is_empty() {
            out.push(format!(
                "state {id} has no capture and no reason it's skipped"
            ));
        }
        let from = str_list(x, "derived_from");
        if from.is_empty() {
            out.push(format!("state {id} doesn't say what it was derived from"));
        }
        for f in from.iter().filter(|f| !known.contains(*f)) {
            out.push(format!("state {id} is derived from unknown {f}"));
        }
        // What it covers: elements for interaction kinds, triggers for triggered ones
        let of = str_list(x, "of");
        let (pool, what) = if ELEMENT_KINDS.contains(&kind) {
            (Some(&elements), "element")
        } else if TRIGGER_KINDS.contains(&kind) {
            (Some(&triggers), "trigger")
        } else {
            (None, "")
        };
        if let Some(pool) = pool {
            if of.is_empty() {
                out.push(format!(
                    "state {id} ({kind}) doesn't say which {what}s it covers (`of`)"
                ));
            }
            for o in of.iter().filter(|o| !pool.contains_key(*o)) {
                out.push(format!(
                    "state {id} covers {o}, which isn't a listed {what}"
                ));
            }
        }
        if captured && of.len() > 1 && s(x, "representative").trim().is_empty() {
            out.push(format!(
                "state {id} stands for {} {what}s in one capture but doesn't say why one is representative",
                of.len()
            ));
        }
        // A capture no one looked at is not reviewed (R2, 2026-10-27)
        let viewed = arr(x, "viewed").cloned().unwrap_or_default();
        if captured
            && (viewed.is_empty() || viewed.iter().any(|v| v.as_f64().is_none_or(|v| v <= 0.0)))
        {
            out.push(format!(
                "state {id} is captured but never viewed: record each scale it was looked at (`viewed`, 1 = 100%)"
            ));
        }
    }
    let covers = |kind: &str, id: &str| {
        states
            .iter()
            .any(|x| s(x, "kind") == kind && str_list(x, "of").iter().any(|o| o == id))
    };
    for kind in ELEMENT_KINDS {
        let missing: Vec<String> = elements
            .iter()
            .filter(|(_, el)| {
                kind != "disabled" || el.get("can_disable").and_then(Value::as_bool) == Some(true)
            })
            .map(|(id, _)| id.clone())
            .filter(|id| !covers(kind, id))
            .collect();
        if !missing.is_empty() {
            out.push(format!(
                "no {kind} state for {} interactive element(s): {} (capture it, or skip it with a reason)",
                missing.len(),
                some_ids(&missing)
            ));
        }
    }
    for kind in TRIGGER_KINDS {
        let missing: Vec<String> = triggers
            .iter()
            .filter(|(_, t)| {
                kind != "intermediate" || t.get("transition").and_then(Value::as_bool) == Some(true)
            })
            .map(|(id, _)| id.clone())
            .filter(|id| !covers(kind, id))
            .collect();
        if !missing.is_empty() {
            out.push(format!(
                "no {kind} state for {} trigger(s): {} (capture it, or skip it with a reason)",
                missing.len(),
                some_ids(&missing)
            ));
        }
    }
    Outcome::of(out)
}

fn review_resolution(e: &Evidence, t: Option<&Value>) -> Outcome {
    let (Some(st), Some(fs)) = (e.get("states"), e.get("findings")) else {
        return Outcome::unknown("no states or no findings".to_owned());
    };
    let min = t.and_then(Value::as_f64).unwrap_or(MIN_DETAIL_DEVICE_PX);
    let states = arr(st, "states").cloned().unwrap_or_default();
    let mut out = Vec::new();
    for x in states.iter().filter(|x| !s(x, "capture").is_empty()) {
        let vp = x.get("viewport");
        if ["width", "height"]
            .iter()
            .any(|k| vp.and_then(|v| v.get(*k)).and_then(Value::as_u64).is_none())
            || x.get("dpr").and_then(Value::as_f64).is_none()
        {
            out.push(format!(
                "state {}'s capture doesn't say its viewport and density",
                s(x, "id")
            ));
        }
    }
    for f in arr(fs, "findings").into_iter().flatten() {
        let id = s(f, "id");
        let Some(state) = states.iter().find(|x| s(x, "id") == s(f, "state")) else {
            out.push(format!(
                "finding {id} names state `{}`, which isn't in the inventory",
                s(f, "state")
            ));
            continue;
        };
        if s(state, "capture").is_empty() {
            out.push(format!(
                "finding {id} rests on state {}, which has no capture",
                s(state, "id")
            ));
            continue;
        }
        let Some(detail) = f.get("detail_px").and_then(Value::as_f64) else {
            out.push(format!(
                "finding {id} doesn't say the size of the detail it rests on (detail_px)"
            ));
            continue;
        };
        let dpr = state.get("dpr").and_then(Value::as_f64).unwrap_or(1.0);
        // The scale the detail was judged at: the finding's own, else the closest look at its state
        let scale = f.get("viewed_scale").and_then(Value::as_f64).or_else(|| {
            arr(state, "viewed")
                .into_iter()
                .flatten()
                .filter_map(Value::as_f64)
                .reduce(f64::max)
        });
        let Some(scale) = scale.filter(|v| *v > 0.0) else {
            out.push(format!(
                "finding {id} rests on state {}, which no one viewed",
                s(state, "id")
            ));
            continue;
        };
        let seen = detail * dpr * scale;
        if s(f, "verdict") == "issue" && seen < min {
            out.push(format!(
                "finding {id} is called an issue on a {detail} px detail at density {dpr}, viewed at {scale}×: {seen:.1} px on screen, under {min}; look closer, recapture, or call it inconclusive"
            ));
        }
    }
    Outcome::of(out)
}

/// v2 (D154): every expectation the context infers is answered, so nothing passes by silence.
fn review_expectations(e: &Evidence, _: Option<&Value>) -> Outcome {
    let (Some(c), Some(st), Some(fs)) = (e.get("context"), e.get("states"), e.get("findings"))
    else {
        return Outcome::unknown("no context, states or findings".to_owned());
    };
    let captured: BTreeSet<String> = arr(st, "states")
        .into_iter()
        .flatten()
        .filter(|x| !s(x, "capture").is_empty())
        .map(|x| s(x, "id").to_owned())
        .collect();
    let issues: BTreeSet<String> = arr(fs, "findings")
        .into_iter()
        .flatten()
        .map(|f| s(f, "id").to_owned())
        .collect();
    let answers = arr(fs, "answers").cloned().unwrap_or_default();
    let mut out = Vec::new();
    for x in arr(c, "expectations").into_iter().flatten() {
        let id = s(x, "id");
        let mine: Vec<&Value> = answers
            .iter()
            .filter(|a| s(a, "expectation") == id)
            .collect();
        let [a] = mine.as_slice() else {
            out.push(if mine.is_empty() {
                format!("expectation {id} isn't answered (met, issue or inconclusive)")
            } else {
                format!("expectation {id} is answered {} times", mine.len())
            });
            continue;
        };
        // v3 (D155): motion is judged from frames, never from a still
        if s(x, "layer") == "motion"
            && ["met", "issue"].contains(&s(a, "result"))
            && str_list(a, "motion").is_empty()
        {
            out.push(format!(
                "expectation {id} is about motion: a met or issue answer cites its `vqa motion` evidence (`motion`), or it's inconclusive with a reason"
            ));
        }
        match s(a, "result") {
            "met" => {
                let by = str_list(a, "states");
                if by.is_empty() || by.iter().any(|b| !captured.contains(b)) {
                    out.push(format!(
                        "expectation {id} is met, but it must cite the captured states that show it"
                    ));
                }
            }
            "issue" => {
                let by = str_list(a, "findings");
                if by.is_empty() || by.iter().any(|b| !issues.contains(b)) {
                    out.push(format!(
                        "expectation {id} is an issue, but it must cite its findings"
                    ));
                }
            }
            "inconclusive" => {
                if s(a, "reason").trim().is_empty() {
                    out.push(format!("expectation {id} is inconclusive with no reason"));
                }
            }
            other => out.push(format!(
                "expectation {id}: result `{other}` isn't met, issue or inconclusive"
            )),
        }
    }
    Outcome::of(out)
}

fn review_findings(e: &Evidence, _: Option<&Value>) -> Outcome {
    let Some(fs) = e.get("findings") else {
        return Outcome::unknown("no findings".to_owned());
    };
    let known = context_ids(e);
    let ctx = e.get("context");
    let pictures: BTreeSet<String> = ctx
        .and_then(|c| arr(c, "sources"))
        .into_iter()
        .flatten()
        .filter(|x| PICTURE_KINDS.contains(&s(x, "kind")))
        .map(|x| s(x, "id").to_owned())
        .collect();
    let stage = ctx.map_or("", |c| s(c, "stage"));
    let mut out = Vec::new();
    for f in arr(fs, "findings").into_iter().flatten() {
        let id = s(f, "id");
        let class = s(f, "class");
        if !FINDING_CLASSES.contains(&class) {
            out.push(format!(
                "finding {id}: class `{class}` isn't one of {FINDING_CLASSES:?}"
            ));
        }
        if !SEVERITIES.contains(&s(f, "severity")) {
            out.push(format!(
                "finding {id}: severity `{}` isn't one of {SEVERITIES:?}",
                s(f, "severity")
            ));
        }
        if !["issue", "inconclusive"].contains(&s(f, "verdict")) {
            out.push(format!(
                "finding {id}: verdict must be issue or inconclusive"
            ));
        }
        for k in ["expected", "observed", "recommendation"] {
            if s(f, k).trim().is_empty() {
                out.push(format!("finding {id} has no {k}"));
            }
        }
        let from = str_list(f, "expected_from");
        if from.is_empty() {
            out.push(format!(
                "finding {id} doesn't say where its expected result comes from"
            ));
        }
        for x in from.iter().filter(|x| !known.contains(*x)) {
            out.push(format!("finding {id} cites unknown {x}"));
        }
        if class == "visual" && arr(f, "region").is_none_or(|r| r.len() != 4) {
            out.push(format!(
                "finding {id} is visual but names no region [x, y, w, h]"
            ));
        }
        // v3 (D155): the layer, fidelity judged against a picture, severity that follows the stage
        let layer = s(f, "layer");
        if !LAYERS.contains(&layer) {
            out.push(format!(
                "finding {id}: layer `{layer}` isn't one of {LAYERS:?}"
            ));
        }
        if layer == "fidelity" && !pictures.is_empty() && !from.iter().any(|x| pictures.contains(x))
        {
            out.push(format!(
                "finding {id} is about fidelity but cites none of the references or northstars it was judged against"
            ));
        }
        if s(f, "severity") == "blocker" && stage != "release" && s(f, "why_now").trim().is_empty()
        {
            out.push(format!(
                "finding {id} is a blocker at the {stage} stage but doesn't say why it can't wait (`why_now`)"
            ));
        }
    }
    Outcome::of(out)
}

fn good_context() -> Value {
    json!({
        "subject": "the settings screen",
        "sources": [
            {"id": "s1", "kind": "code", "path": "src/settings/Settings.tsx"},
            {"id": "s2", "kind": "reference", "path": "refs/settings-light.png", "viewed": true},
            {"id": "s3", "kind": "plan", "path": "docs/settings.md"}
        ],
        "stage": "work-in-progress",
        "expectations": [
            {"id": "x1", "statement": "Save is the primary action, disabled until a change", "sources": ["s1", "s3"], "layer": "state"},
            {"id": "x2", "statement": "Layout matches the reference", "sources": ["s2"], "layer": "fidelity"},
            {"id": "x3", "statement": "The saved confirmation fades in, then out", "sources": ["s3"], "layer": "motion"},
            {"id": "x4", "statement": "Save's label says what it saves", "sources": ["s3"], "layer": "ia-content", "for": ["newcomer"]}
        ],
        "audience": [{"who": "newcomer", "journey": "changes a name and saves it without help"}],
        "skipped_layers": [{"layer": "solution", "reason": "a form on the platform's own controls; no approach to question"}],
        "interactive": [
            {"id": "e1", "name": "Save button", "can_disable": true},
            {"id": "e2", "name": "Name field"}
        ],
        "triggers": [{"id": "t1", "name": "Save", "transition": true}]
    })
}

fn good_states() -> Value {
    let st = |id: &str, kind: &str, trig: Value, of: Value| {
        json!({"id": id, "kind": kind, "trigger": trig, "derived_from": ["s1"], "of": of,
               "capture": format!("states/{id}.png"), "viewport": {"width": 1440, "height": 900}, "dpr": 2,
               "viewed": [1]})
    };
    let mut hover = st(
        "hover",
        "hover",
        json!({"hover": "button.save"}),
        json!(["e1", "e2"]),
    );
    hover["representative"] =
        json!("both draw the control token's hover; checked the field's at the same scale");
    json!({"states": [
        st("default", "default", Value::Null, json!([])),
        hover,
        st("save-focus", "focus", json!({"focus": "button.save"}), json!(["e1"])),
        st("name-focus", "focus", json!({"focus": "#name"}), json!(["e2"])),
        st("save-active", "active", json!({"press": "button.save"}), json!(["e1"])),
        {"id": "name-active", "kind": "active", "trigger": {"press": "#name"}, "derived_from": ["s1"],
         "of": ["e2"], "capture": "", "skip": "a text field has no pressed state of its own"},
        st("save-disabled", "disabled", json!({"url": "/settings"}), json!(["e1"])),
        st("saved", "triggered", json!({"steps": [{"type": "#name", "text": "A"}, {"click": "button.save"}]}), json!(["t1"])),
        {"id": "saving", "kind": "intermediate", "trigger": {"steps": [{"click": "button.save"}]},
         "derived_from": ["s3"], "of": ["t1"], "capture": "", "skip": "the save completes in under one frame on this build"}
    ]})
}

fn good_findings() -> Value {
    json!({"findings": [
        {"id": "f1", "state": "save-focus", "region": [1180, 820, 96, 40], "expected": "a 2 px focus ring",
         "expected_from": ["x1"], "observed": "no focus ring", "class": "visual", "severity": "major",
         "detail_px": 2, "verdict": "issue", "recommendation": "draw the focus token's ring", "layer": "state"},
        {"id": "f2", "state": "saved", "expected": "a confirmation after saving", "expected_from": ["s3"],
         "observed": "the toast is removed before it paints", "class": "implementation", "severity": "minor",
         "detail_px": 12, "verdict": "issue", "recommendation": "keep the toast for its full duration", "layer": "state"}
    ],
    "answers": [
        {"expectation": "x1", "result": "issue", "findings": ["f1"]},
        {"expectation": "x2", "result": "met", "states": ["default"]},
        {"expectation": "x3", "result": "met", "states": ["saved"], "motion": ["motion/saved.json"]},
        {"expectation": "x4", "result": "met", "states": ["default"]}
    ]})
}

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
    let mut v = vec![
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
        Check {
            id: "review.context",
            reads: &["context"],
            rule: "The desired result is inferred from named sources, every expectation cites one and names its layer, every layer is covered or skipped with a reason, every reference was opened, the stage and the audience are named, each IA and content expectation says whom it serves, and each interactive element and trigger is listed by id.",
            run: review_context,
            fixtures: || {
                vec![
                    ("good", ev(&[("context", good_context())]), None, "pass"),
                    (
                        "no sources",
                        ev(&[(
                            "context",
                            with(good_context(), |c| c["sources"] = json!([])),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "an expectation from nowhere",
                        ev(&[(
                            "context",
                            with(good_context(), |c| {
                                c["expectations"][1]["sources"] = json!(["s9"])
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "a count where the elements belong",
                        ev(&[(
                            "context",
                            with(good_context(), |c| c["interactive"] = json!(265)),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "no stage",
                        ev(&[(
                            "context",
                            with(good_context(), |c| {
                                c.as_object_mut().unwrap().remove("stage");
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "a reference never opened",
                        ev(&[(
                            "context",
                            with(good_context(), |c| {
                                c["sources"][1].as_object_mut().unwrap().remove("viewed");
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "no audience",
                        ev(&[(
                            "context",
                            with(good_context(), |c| {
                                c.as_object_mut().unwrap().remove("audience");
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "an IA expectation for no one",
                        ev(&[(
                            "context",
                            with(good_context(), |c| {
                                c["expectations"][3].as_object_mut().unwrap().remove("for");
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "an IA expectation for someone not in the audience",
                        ev(&[(
                            "context",
                            with(good_context(), |c| {
                                c["expectations"][3]["for"] = json!(["expert"])
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                    (
                        "no IA and content expectation, and no reason",
                        ev(&[(
                            "context",
                            with(good_context(), |c| {
                                c["expectations"].as_array_mut().unwrap().truncate(3)
                            }),
                        )]),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "review.states",
            reads: &["context", "states"],
            rule: "Every interactive element and trigger has each state it implies, captured and viewed or skipped with a reason, and each says how it's reached.",
            run: review_states,
            fixtures: || {
                let both = |st: Value| ev(&[("context", good_context()), ("states", st)]);
                vec![
                    ("good", both(good_states()), None, "pass"),
                    (
                        "an element with no focus state",
                        both(with(good_states(), |v| {
                            v["states"]
                                .as_array_mut()
                                .unwrap()
                                .retain(|x| x["id"] != "name-focus");
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "a triggered state with no trigger",
                        both(with(good_states(), |v| {
                            v["states"][7]["trigger"] = Value::Null
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "neither captured nor skipped",
                        both(with(good_states(), |v| {
                            v["states"][8].as_object_mut().unwrap().remove("skip");
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "captured but never viewed",
                        both(with(good_states(), |v| {
                            v["states"][2].as_object_mut().unwrap().remove("viewed");
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "one capture for two elements, with no reason",
                        both(with(good_states(), |v| {
                            v["states"][1]
                                .as_object_mut()
                                .unwrap()
                                .remove("representative");
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "a transition with no intermediate state",
                        both(with(good_states(), |v| {
                            v["states"]
                                .as_array_mut()
                                .unwrap()
                                .retain(|x| x["kind"] != "intermediate");
                        })),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "review.resolution",
            reads: &["states", "findings"],
            rule: "Each finding's detail spans enough pixels at the density captured and the scale viewed; else it's inconclusive.",
            run: review_resolution,
            fixtures: || {
                let both = |st: Value, f: Value| ev(&[("states", st), ("findings", f)]);
                vec![
                    ("good", both(good_states(), good_findings()), None, "pass"),
                    (
                        "a 2 px call at density 1",
                        both(
                            with(good_states(), |v| v["states"][2]["dpr"] = json!(1)),
                            good_findings(),
                        ),
                        Some(json!(4)),
                        "fail",
                    ),
                    (
                        "a 2 px call looked at in a sixth-scale grid",
                        both(
                            with(good_states(), |v| v["states"][2]["viewed"] = json!([0.16])),
                            good_findings(),
                        ),
                        Some(json!(4)),
                        "fail",
                    ),
                    (
                        "a finding on a skipped state",
                        both(
                            good_states(),
                            with(good_findings(), |v| {
                                v["findings"][1]["state"] = json!("saving")
                            }),
                        ),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "review.findings",
            reads: &["context", "findings"],
            rule: "Every finding says whether it's visual, implementation, technical or a solution risk, its layer, and its expected result's source; fidelity cites a reference, and a blocker before release says why it can't wait.",
            run: review_findings,
            fixtures: || {
                let both = |f: Value| ev(&[("context", good_context()), ("findings", f)]);
                vec![
                    ("good", both(good_findings()), None, "pass"),
                    (
                        "unclassified",
                        both(with(good_findings(), |v| {
                            v["findings"][0]["class"] = json!("looks off")
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "expected from nowhere",
                        both(with(good_findings(), |v| {
                            v["findings"][1]["expected_from"] = json!([])
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "visual with no region",
                        both(with(good_findings(), |v| {
                            v["findings"][0].as_object_mut().unwrap().remove("region");
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "fidelity judged against no reference",
                        both(with(good_findings(), |v| {
                            v["findings"][0]["layer"] = json!("fidelity")
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "a blocker on work in progress, with no reason it can't wait",
                        both(with(good_findings(), |v| {
                            v["findings"][0]["severity"] = json!("blocker")
                        })),
                        None,
                        "fail",
                    ),
                ]
            },
        },
        Check {
            id: "review.expectations",
            reads: &["context", "states", "findings"],
            rule: "Every expectation is answered: met by captured states, an issue with its findings, or inconclusive with a reason; motion cites `vqa motion` evidence.",
            run: review_expectations,
            fixtures: || {
                let all3 = |f: Value| {
                    ev(&[
                        ("context", good_context()),
                        ("states", good_states()),
                        ("findings", f),
                    ])
                };
                vec![
                    ("good", all3(good_findings()), None, "pass"),
                    (
                        "an expectation passed by silence",
                        all3(with(good_findings(), |v| {
                            v["answers"].as_array_mut().unwrap().truncate(1)
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "met on a state no one captured",
                        all3(with(good_findings(), |v| {
                            v["answers"][1]["states"] = json!(["saving"])
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "an issue with no finding",
                        all3(with(good_findings(), |v| {
                            v["answers"][0]["findings"] = json!(["f9"])
                        })),
                        None,
                        "fail",
                    ),
                    (
                        "motion met from a still",
                        all3(with(good_findings(), |v| {
                            v["answers"][2].as_object_mut().unwrap().remove("motion");
                        })),
                        None,
                        "fail",
                    ),
                ]
            },
        },
    ];
    v.extend(steward::checks());
    v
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
