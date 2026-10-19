//! The scorecard (Stage 3 item 7): how an output workspace compares with its source, as the
//! [measurement](../../../docs/plan/05-measurement.md) metrics 1–8 and 13 define it. Every gate
//! says what it measured, its target, and, when it fails, the first files, edges or requests that
//! differed.
//!
//! | Gate | Measures | Target |
//! |---|---|---|
//! | 1 Coverage | source files that landed in the output, or were excluded with a reason | 100% accounted for, 99% mapped |
//! | 2 Edge fidelity | the source's edges found in the output (recall), and the output's found in the source (precision) | recall 99% hard, 97% soft |
//! | 3 Structural validity | critical and high issues from every check on the output | 0 |
//! | 4 Routing | the baseline's load sets, exactly; no foundation later than the source put it | 95% exact, 0 late |
//! | 5 Close-out | the baseline's lens sets, exactly | 95% |
//! | 6 Token cost | the session floor, and the median, 95th-percentile and largest load set | no rise above 5% |
//! | 7 Determinism | the source planned twice | identical |
//! | 8 Idempotence | the output planned again, and the mechanical fixes the checks would propose | 0 |
//! | 13 Review load | a scan's proposals per 100 files | tracked |

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sy_index::Index;
use sy_route::Router;
use sy_route::baseline::Row;

use crate::Plan;

/// How many differing items a failed gate lists.
const EXAMPLES: usize = 20;
/// The files every session reads first, where they exist.
const FLOOR: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gate {
    /// The measurement metric's number.
    pub metric: u32,
    pub name: String,
    /// What was measured, in words with the numbers.
    pub value: String,
    pub target: String,
    /// `None` when the gate is tracked rather than passed, or had nothing to measure.
    pub passed: Option<bool>,
    /// The first files, edges or requests that differed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scorecard {
    pub source: String,
    pub output: String,
    pub source_dialect: String,
    pub output_dialect: String,
    pub gates: Vec<Gate>,
}

impl Scorecard {
    /// Every gate that passes or fails passes.
    pub fn passed(&self) -> bool {
        self.gates.iter().all(|g| g.passed != Some(false))
    }

    pub fn gate(&self, metric: u32) -> Option<&Gate> {
        self.gates.iter().find(|g| g.metric == metric)
    }

    /// The readable page.
    pub fn markdown(&self) -> String {
        let mut s = format!(
            "# Scorecard\n\n- **Source:** `{}` ({})\n- **Output:** `{}` ({})\n- **Result:** {}\n\n| # | Gate | Value | Target | |\n|---|---|---|---|---|\n",
            self.source,
            self.source_dialect,
            self.output,
            self.output_dialect,
            if self.passed() {
                "every gate passes"
            } else {
                "a gate fails"
            }
        );
        for g in &self.gates {
            let mark = match g.passed {
                Some(true) => "pass",
                Some(false) => "**fail**",
                None => "tracked",
            };
            s.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                g.metric, g.name, g.value, g.target, mark
            ));
        }
        for g in self
            .gates
            .iter()
            .filter(|g| !g.examples.is_empty() || g.note.is_some())
        {
            s.push_str(&format!("\n## {} {}\n\n", g.metric, g.name));
            if let Some(n) = &g.note {
                s.push_str(&format!("{n}\n\n"));
            }
            for e in &g.examples {
                s.push_str(&format!("- `{e}`\n"));
            }
        }
        s
    }
}

/// What a score compares.
pub struct Inputs<'a> {
    pub source: &'a Path,
    pub output: &'a Path,
    pub source_dialect: &'a str,
    pub output_dialect: &'a str,
    /// The plan the output was written from, for its exclusions and moves.
    pub plan: Option<&'a Plan>,
    /// The source's baseline; without one, the source is asked now.
    pub baseline: Option<&'a [Row]>,
    /// A scan's folder, for the review load.
    pub scan: Option<&'a Path>,
}

fn pct(n: usize, d: usize) -> f64 {
    if d == 0 { 1.0 } else { n as f64 / d as f64 }
}

fn share(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

fn index(root: &Path, dialect: &str) -> Result<Index, String> {
    let layout = crate::dialect::layout(dialect)?;
    let mut ix = Index::open_in_memory(root, layout).map_err(|e| e.to_string())?;
    ix.refresh().map_err(|e| e.to_string())?;
    Ok(ix)
}

fn file_hash(p: &Path) -> Option<String> {
    std::fs::read(p)
        .ok()
        .map(|b| blake3::hash(&b).to_hex().to_string())
}

/// Each source file's place in the output: by the plan, by the same path, or by the same bytes.
fn mapping(
    inp: &Inputs,
    src_files: &[String],
    out_files: &BTreeSet<String>,
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(plan) = inp.plan {
        for f in &plan.files {
            if f.source.kind == "import" {
                map.insert(f.source.reference.clone(), f.path.clone());
            }
        }
    }
    let mut by_hash: Option<BTreeMap<String, String>> = None;
    for f in src_files {
        if map.contains_key(f) {
            continue;
        }
        if out_files.contains(f) {
            map.insert(f.clone(), f.clone());
            continue;
        }
        let hashes = by_hash.get_or_insert_with(|| {
            out_files
                .iter()
                .filter_map(|o| file_hash(&inp.output.join(o)).map(|h| (h, o.clone())))
                .collect()
        });
        if let Some(o) = file_hash(&inp.source.join(f)).and_then(|h| hashes.get(&h)) {
            map.insert(f.clone(), o.clone());
        }
    }
    map
}

fn coverage(inp: &Inputs, src_files: &[String], map: &BTreeMap<String, String>) -> Gate {
    let excluded: BTreeSet<&str> = inp
        .plan
        .map(|p| p.excluded.iter().map(|e| e.path.as_str()).collect())
        .unwrap_or_default();
    let landed = src_files.iter().filter(|f| map.contains_key(*f)).count();
    let left_out: Vec<&String> = src_files
        .iter()
        .filter(|f| !map.contains_key(*f) && !excluded.contains(f.as_str()))
        .collect();
    let accounted = pct(src_files.len() - left_out.len(), src_files.len());
    let mapped = pct(landed, src_files.len());
    Gate {
        metric: 1,
        name: "Coverage".to_owned(),
        value: format!(
            "{} accounted for, {} mapped ({landed} of {} files)",
            share(accounted),
            share(mapped),
            src_files.len()
        ),
        target: "100% accounted for, 99% mapped".to_owned(),
        passed: Some(left_out.is_empty() && mapped >= 0.99),
        examples: left_out
            .iter()
            .take(EXAMPLES)
            .map(|f| format!("not in the output: {f}"))
            .collect(),
        note: None,
    }
}

type Edge = (String, String, String);

fn edges(ix: &Index) -> Result<Vec<Edge>, String> {
    Ok(ix
        .edges()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|e| (e.source, e.kind, e.target))
        .collect())
}

fn soft(kind: &str) -> bool {
    matches!(kind, "link" | "embed")
}

fn edge_fidelity(src: &[Edge], out: &[Edge], map: &BTreeMap<String, String>) -> Gate {
    let moved = |p: &str| map.get(p).cloned().unwrap_or_else(|| p.to_owned());
    let want: BTreeSet<Edge> = src
        .iter()
        .map(|(s, k, t)| (moved(s), k.clone(), moved(t)))
        .collect();
    let have: BTreeSet<Edge> = out.iter().cloned().collect();
    let recall = |is_soft: bool| {
        let all: Vec<&Edge> = want.iter().filter(|e| soft(&e.1) == is_soft).collect();
        pct(all.iter().filter(|e| have.contains(**e)).count(), all.len())
    };
    let (hard, softr) = (recall(false), recall(true));
    let precision = pct(
        have.iter().filter(|e| want.contains(*e)).count(),
        have.len(),
    );
    let missing: Vec<String> = want
        .iter()
        .filter(|e| !have.contains(*e))
        .take(EXAMPLES)
        .map(|(s, k, t)| format!("lost: {s} -{k}-> {t}"))
        .collect();
    let extra: Vec<String> = have
        .iter()
        .filter(|e| !want.contains(*e))
        .take(EXAMPLES.saturating_sub(missing.len()))
        .map(|(s, k, t)| format!("new: {s} -{k}-> {t}"))
        .collect();
    let passed = hard >= 0.99 && softr >= 0.97;
    Gate {
        metric: 2,
        name: "Edge fidelity".to_owned(),
        value: format!(
            "recall {} hard, {} soft; precision {} ({} edges in the source, {} in the output)",
            share(hard),
            share(softr),
            share(precision),
            want.len(),
            have.len()
        ),
        target: "recall 99% hard, 97% soft".to_owned(),
        passed: Some(passed),
        examples: if passed {
            Vec::new()
        } else {
            missing.into_iter().chain(extra).collect()
        },
        note: None,
    }
}

fn errors(ix: &Index) -> Result<Vec<sy_check::Issue>, String> {
    Ok(sy_check::run(ix)?
        .issues
        .into_iter()
        .filter(|i| i.severity <= sy_check::Severity::High)
        .collect())
}

fn validity(
    src: &[sy_check::Issue],
    out: &[sy_check::Issue],
    map: &BTreeMap<String, String>,
) -> Gate {
    let key = |check: &str, node: &str| format!("{check} {node}");
    let before: BTreeSet<String> = src
        .iter()
        .flat_map(|i| {
            i.nodes
                .iter()
                .map(move |n| key(&i.check, map.get(n).map_or(n.as_str(), String::as_str)))
        })
        .collect();
    let found: Vec<String> = out
        .iter()
        .flat_map(|i| i.nodes.iter().map(move |n| key(&i.check, n)))
        .collect();
    let inherited = found.iter().filter(|k| before.contains(*k)).count();
    Gate {
        metric: 3,
        name: "Structural validity".to_owned(),
        value: format!("{} critical or high issues in the output, {inherited} of them already in the source", found.len()),
        target: "0".to_owned(),
        passed: Some(found.is_empty()),
        examples: found.iter().filter(|k| !before.contains(*k)).chain(found.iter().filter(|k| before.contains(*k))).take(EXAMPLES).cloned().collect(),
        note: (inherited > 0).then(|| {
            "An import that only copies keeps the source's own errors; Import's fixes are meant to clear them.".to_owned()
        }),
    }
}

fn routing(rows: &[Row], output: &Path) -> (Gate, Gate) {
    let router = Router::load(output);
    let e = sy_route::baseline::compare(rows, output, &|s| router.tier(s) == Some("foundation"));
    if rows.is_empty() {
        let none = |metric, name: &str| Gate {
            metric,
            name: name.to_owned(),
            value: "no requests: the source has no router of its own".to_owned(),
            target: "95%".to_owned(),
            passed: None,
            examples: Vec::new(),
            note: None,
        };
        return (none(4, "Routing"), none(5, "Close-out"));
    }
    let load_ok = e.load_share() >= 0.95 && e.foundations_out_of_order == 0;
    let r = Gate {
        metric: 4,
        name: "Routing".to_owned(),
        value: format!(
            "{} of {} load sets the same ({}); {} with a foundation later than the source put it",
            e.load_exact,
            e.requests,
            share(e.load_share()),
            e.foundations_out_of_order
        ),
        target: "95% exact, 0 late".to_owned(),
        passed: Some(load_ok),
        examples: if load_ok {
            Vec::new()
        } else {
            e.differing
                .iter()
                .map(|id| format!("request {id}"))
                .collect()
        },
        note: (e.baseline_foundations_late > 0).then(|| {
            format!(
                "The source itself loads a foundation after another skill in {} requests.",
                e.baseline_foundations_late
            )
        }),
    };
    let lens_ok = e.lens_share() >= 0.95;
    let c = Gate {
        metric: 5,
        name: "Close-out".to_owned(),
        value: format!(
            "{} of {} lens sets the same ({})",
            e.lenses_exact,
            e.requests,
            share(e.lens_share())
        ),
        target: "95%".to_owned(),
        passed: Some(lens_ok),
        examples: if lens_ok {
            Vec::new()
        } else {
            e.differing
                .iter()
                .map(|id| format!("request {id}"))
                .collect()
        },
        note: None,
    };
    (r, c)
}

/// Tokens, roughly: a quarter of the bytes.
fn tokens_of(root: &Path, rel: &str) -> u64 {
    std::fs::metadata(root.join(rel))
        .map(|m| m.len() / 4)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Cost {
    floor: u64,
    median: u64,
    p95: u64,
    max: u64,
}

fn cost(root: &Path, rows: &[Row]) -> Cost {
    let router = Router::load(root);
    let mut sets: Vec<u64> = rows
        .iter()
        .map(|r| {
            router
                .load_set(&r.request.utterance)
                .paths
                .iter()
                .map(|p| tokens_of(root, p))
                .sum()
        })
        .collect();
    sets.sort_unstable();
    let at = |q: f64| {
        if sets.is_empty() {
            0
        } else {
            sets[((sets.len() - 1) as f64 * q).round() as usize]
        }
    };
    Cost {
        floor: FLOOR.iter().map(|f| tokens_of(root, f)).sum(),
        median: at(0.5),
        p95: at(0.95),
        max: at(1.0),
    }
}

fn token_cost(src: Cost, out: Cost) -> Gate {
    let rise = |a: u64, b: u64| {
        if a == 0 {
            if b == 0 { 0.0 } else { 1.0 }
        } else {
            b as f64 / a as f64 - 1.0
        }
    };
    let parts = [
        ("floor", src.floor, out.floor),
        ("median", src.median, out.median),
        ("p95", src.p95, out.p95),
        ("largest", src.max, out.max),
    ];
    let over: Vec<String> = parts
        .iter()
        .filter(|(_, a, b)| rise(*a, *b) > 0.05)
        .map(|(n, a, b)| format!("{n}: {a} → {b} tokens ({:+.1}%)", rise(*a, *b) * 100.0))
        .collect();
    Gate {
        metric: 6,
        name: "Token cost".to_owned(),
        value: parts
            .iter()
            .map(|(n, a, b)| format!("{n} {a} → {b}"))
            .collect::<Vec<_>>()
            .join(", "),
        target: "no rise above 5%".to_owned(),
        passed: Some(over.is_empty()),
        examples: over,
        note: Some(
            "Tokens are a quarter of the bytes; load sets are the baseline's requests.".to_owned(),
        ),
    }
}

fn plan_of(root: &Path, dialect: &str) -> Result<Plan, String> {
    let name = root
        .file_name()
        .map_or("workspace".to_owned(), |n| n.to_string_lossy().into_owned());
    crate::from_folder(root, crate::dialect::layout(dialect)?, &name, dialect).map(crate::normalize)
}

fn determinism(inp: &Inputs) -> Result<Gate, String> {
    let a = serde_json::to_string(&plan_of(inp.source, inp.source_dialect)?)
        .map_err(|e| e.to_string())?;
    let b = serde_json::to_string(&plan_of(inp.source, inp.source_dialect)?)
        .map_err(|e| e.to_string())?;
    Ok(Gate {
        metric: 7,
        name: "Determinism".to_owned(),
        value: if a == b {
            "the source planned twice: identical".to_owned()
        } else {
            "the source planned twice: different".to_owned()
        },
        target: "identical".to_owned(),
        passed: Some(a == b),
        examples: Vec::new(),
        note: None,
    })
}

/// Files each mechanical fix covers, by check.
fn mechanical(ix: &Index) -> Result<BTreeMap<String, usize>, String> {
    let mut m = BTreeMap::new();
    for i in sy_check::run(ix)?
        .issues
        .into_iter()
        .filter(|i| i.fix_kind == "mechanical")
    {
        *m.entry(i.check).or_default() += i.count.max(1);
    }
    Ok(m)
}

/// Importing the output again: the plan's changes, and the mechanical fixes the checks propose
/// on the output beyond those they already propose on the source (a copy keeps the source's own).
fn idempotence(inp: &Inputs, src_ix: &Index, out_ix: &Index) -> Result<Gate, String> {
    let again = plan_of(inp.output, inp.output_dialect)?;
    let changes: Vec<String> = crate::diff(&again, Some(inp.output), inp.output)?
        .into_iter()
        .filter(|d| d.state != crate::State::Same)
        .map(|d| format!("{:?}: {}", d.state, d.path))
        .collect();
    let before = mechanical(src_ix)?;
    let after = mechanical(out_ix)?;
    let new: Vec<String> = after
        .iter()
        .filter_map(|(check, n)| {
            let had = before.get(check).copied().unwrap_or(0);
            (*n > had).then(|| format!("{check}: {} more files than in the source", n - had))
        })
        .collect();
    let kept: usize = after
        .iter()
        .map(|(c, n)| (*n).min(before.get(c).copied().unwrap_or(0)))
        .sum();
    let n = changes.len() + new.len();
    Ok(Gate {
        metric: 8,
        name: "Idempotence".to_owned(),
        value: format!("{} plan changes and {} new mechanical fixes on importing the output again", changes.len(), new.len()),
        target: "0".to_owned(),
        passed: Some(n == 0),
        examples: changes.into_iter().chain(new).take(EXAMPLES).collect(),
        note: (kept > 0).then(|| format!("The output keeps the source's own mechanical fixes, on {kept} files: a copy doesn't apply them.")),
    })
}

fn review_load(scan: Option<&Path>, files: usize) -> Gate {
    let found = scan.and_then(|d| std::fs::read_to_string(d.join("findings-all.jsonl")).ok());
    let (value, passed) = match found {
        Some(t) => {
            let n = t.lines().filter(|l| !l.trim().is_empty()).count();
            (
                format!(
                    "{n} proposals, {:.1} per 100 files; none reviewed yet",
                    n as f64 * 100.0 / files.max(1) as f64
                ),
                None,
            )
        }
        None => ("no scan given".to_owned(), None),
    };
    Gate {
        metric: 13,
        name: "Review load".to_owned(),
        value,
        target: "tracked; acceptance should rise".to_owned(),
        passed,
        examples: Vec::new(),
        note: None,
    }
}

/// The scorecard for an output against its source.
pub fn score(inp: &Inputs) -> Result<Scorecard, String> {
    let src_files = crate::folder_files(inp.source);
    let out_list = crate::folder_files(inp.output);
    let out_files: BTreeSet<String> = out_list.iter().cloned().collect();
    let map = mapping(inp, &src_files, &out_files);
    let src_ix = index(inp.source, inp.source_dialect)?;
    let out_ix = index(inp.output, inp.output_dialect)?;
    let computed;
    let rows: &[Row] = match inp.baseline {
        Some(r) => r,
        None => {
            computed = sy_route::baseline::baseline(inp.source, &[]).rows;
            &computed
        }
    };
    let (r4, r5) = routing(rows, inp.output);
    let gates = vec![
        coverage(inp, &src_files, &map),
        edge_fidelity(&edges(&src_ix)?, &edges(&out_ix)?, &map),
        validity(&errors(&src_ix)?, &errors(&out_ix)?, &map),
        r4,
        r5,
        token_cost(cost(inp.source, rows), cost(inp.output, rows)),
        determinism(inp)?,
        idempotence(inp, &src_ix, &out_ix)?,
        review_load(inp.scan, out_list.len()),
    ];
    Ok(Scorecard {
        source: inp.source.display().to_string(),
        output: inp.output.display().to_string(),
        source_dialect: inp.source_dialect.to_owned(),
        output_dialect: inp.output_dialect.to_owned(),
        gates,
    })
}

/// A copy-only import of `source`: planned, then written into `dest` (new or empty).
pub fn copy_import(source: &Path, dialect: &str, dest: &Path) -> Result<Plan, String> {
    let plan = plan_of(source, dialect)?;
    crate::write(&plan, Some(source), dest)?;
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn workspace() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        write(r, "AGENTS.md", "# Contract\n\nRead [notes](notes/a.md).\n");
        write(r, "notes/a.md", "# A\n\nSee [[b]].\n");
        write(r, "notes/b.md", "# B\n");
        d
    }

    #[test]
    fn a_copy_import_passes_every_gate_it_can_measure() {
        let src = workspace();
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("copy");
        let plan = copy_import(src.path(), "agents-md", &dest).unwrap();
        let card = score(&Inputs {
            source: src.path(),
            output: &dest,
            source_dialect: "agents-md",
            output_dialect: "agents-md",
            plan: Some(&plan),
            baseline: None,
            scan: None,
        })
        .unwrap();
        assert!(card.passed(), "{}", card.markdown());
        assert_eq!(
            card.gate(1).unwrap().value,
            "100.0% accounted for, 100.0% mapped (3 of 3 files)"
        );
        assert_eq!(
            card.gate(4).unwrap().passed,
            None,
            "no router, nothing to compare"
        );
        assert_eq!(card.gates.len(), 9);
        assert!(card.markdown().contains("| 7 | Determinism |"));
    }

    #[test]
    fn a_lost_file_and_a_lost_link_fail_their_gates_with_examples() {
        let src = workspace();
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("copy");
        let plan = copy_import(src.path(), "agents-md", &dest).unwrap();
        std::fs::remove_file(dest.join("notes/b.md")).unwrap();
        write(&dest, "notes/a.md", "# A\n\nNo links now.\n");
        let card = score(&Inputs {
            source: src.path(),
            output: &dest,
            source_dialect: "agents-md",
            output_dialect: "agents-md",
            plan: None,
            baseline: None,
            scan: None,
        })
        .unwrap();
        assert!(!card.passed());
        let c = card.gate(1).unwrap();
        assert_eq!(c.passed, Some(false));
        assert_eq!(c.examples, ["not in the output: notes/b.md"]);
        let e = card.gate(2).unwrap();
        assert_eq!(e.passed, Some(false), "{e:?}");
        assert!(
            e.examples
                .iter()
                .any(|x| x.starts_with("lost: notes/a.md -link->")),
            "{:?}",
            e.examples
        );
        // The plan of the damaged output, made again, still matches it: the damage was the copy's.
        assert_eq!(card.gate(8).unwrap().value.split(' ').next(), Some("0"));
        drop(plan);
    }

    #[test]
    fn a_moved_file_is_found_by_its_bytes() {
        let src = workspace();
        let out = tempfile::tempdir().unwrap();
        let dest = out.path().join("copy");
        copy_import(src.path(), "agents-md", &dest).unwrap();
        std::fs::create_dir_all(dest.join("archive")).unwrap();
        std::fs::rename(dest.join("notes/b.md"), dest.join("archive/b.md")).unwrap();
        let inp = Inputs {
            source: src.path(),
            output: &dest,
            source_dialect: "agents-md",
            output_dialect: "agents-md",
            plan: None,
            baseline: None,
            scan: None,
        };
        let files = crate::folder_files(src.path());
        let out_files: BTreeSet<String> = crate::folder_files(&dest).into_iter().collect();
        let map = mapping(&inp, &files, &out_files);
        assert_eq!(map["notes/b.md"], "archive/b.md");
        assert_eq!(score(&inp).unwrap().gate(1).unwrap().passed, Some(true));
    }

    #[test]
    fn token_cost_flags_a_rise_over_five_percent() {
        let a = Cost {
            floor: 1000,
            median: 100,
            p95: 200,
            max: 300,
        };
        assert_eq!(token_cost(a, a).passed, Some(true));
        let b = Cost { floor: 1060, ..a };
        let g = token_cost(a, b);
        assert_eq!(g.passed, Some(false));
        assert_eq!(g.examples, ["floor: 1000 → 1060 tokens (+6.0%)"]);
    }
}
