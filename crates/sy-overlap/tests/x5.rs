//! Exit test X5 (Stage L item L2.7): on three planted, overlapping skill repos, overlap finds at
//! least 90% of the planted duplicates, with no more than 10% false clusters.
//!
//! The corpus and its answer key are in `corpus/overlap`. Run on its own with
//! `cargo test -p sy-overlap --test x5 -- --nocapture` to see the scorecard.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;
use sy_index::sources::SourceIndex;
use sy_model::schema::Schemas;
use sy_model::sources::{Source, SourceKind, SourcesLock};
use sy_overlap::{Cluster, EvidenceMap, Kind, Options, Outcome, detect, load};

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/overlap")
}

fn source(id: &str, rank: u32) -> Source {
    Source {
        id: id.to_owned(),
        kind: SourceKind::GitRepo,
        location: format!("corpus/overlap/{id}"),
        git_ref: None,
        enabled: true,
        muted: false,
        rank,
        rank_by_kind: None,
        categories: None,
        items: None,
        listener: None,
        connected: None,
        note: None,
    }
}

type Set = BTreeSet<String>;

fn members(v: &Value) -> Set {
    v["members"]
        .as_array()
        .expect("members")
        .iter()
        .map(|m| m.as_str().expect("a member").to_owned())
        .collect()
}

fn of(c: &Cluster) -> Set {
    c.overlap
        .members
        .iter()
        .map(|m| format!("{}:{}", m.item.source, m.item.path))
        .collect()
}

#[test]
fn x5_planted_overlaps() {
    let root = corpus();
    let key: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("answer-key.json")).expect("the answer key"),
    )
    .expect("the answer key is JSON");

    let mut lock = SourcesLock::default();
    let mut listings = Vec::new();
    let mut candidates = Vec::new();
    for s in key["sources"].as_array().expect("sources") {
        let id = s["id"].as_str().expect("id");
        let rank = u32::try_from(s["rank"].as_u64().expect("rank")).expect("a small rank");
        let folder = load::folder(id, &root.join(s["folder"].as_str().expect("folder")));
        assert!(folder.notes.is_empty(), "{id}: {:?}", folder.notes);
        lock.sources.push(source(id, rank));
        listings.push((id.to_owned(), folder.listed));
        candidates.extend(folder.candidates);
    }
    let index = SourceIndex::build(&lock, listings);
    let report = detect(
        &candidates,
        &index,
        &EvidenceMap::new(),
        &Options::new("2026-11-16T12:00:00Z"),
    );
    assert!(report.notes.is_empty(), "{:?}", report.notes);

    // Every cluster is a valid `overlap` record.
    let schemas = Schemas::load().expect("schemas");
    for c in &report.clusters {
        let v = serde_json::to_value(&c.overlap).expect("serialises");
        schemas
            .validate("overlap", &v)
            .unwrap_or_else(|e| panic!("{}: {e:?}", c.overlap.id));
    }

    let planted = key["planted"].as_array().expect("planted");
    let found: Vec<(Set, &Cluster)> = report.clusters.iter().map(|c| (of(c), c)).collect();
    let mut hits = 0;
    let mut wrong = Vec::new();
    println!("\nX5 scorecard (corpus/overlap)\n");
    for p in planted {
        let want = members(p);
        let id = p["id"].as_str().expect("id");
        match found.iter().find(|(m, _)| *m == want) {
            Some((_, c)) => {
                hits += 1;
                let kind = match p["kind"].as_str() {
                    Some("conflicting-rules") => Kind::ConflictingRules,
                    _ => Kind::Duplicate,
                };
                let outcome = c.overlap.recommendation.outcome;
                let expect = match p.get("expect").and_then(Value::as_str) {
                    Some("split-triggers") => Some(Outcome::SplitTriggers),
                    Some("keep-first") => Some(Outcome::KeepFirst),
                    Some("combine") => Some(Outcome::Combine),
                    Some("retire") => Some(Outcome::Retire),
                    _ => None,
                };
                // A planted duplicate must not be told it only looks alike, and a planted
                // look-alike must be.
                let outcome_ok = match expect {
                    Some(e) => outcome == e,
                    None => outcome != Outcome::SplitTriggers,
                };
                if c.overlap.kind != kind || !outcome_ok {
                    wrong.push(format!(
                        "{id}: {:?} {:?} (want {kind:?} {expect:?})",
                        c.overlap.kind, outcome
                    ));
                }
                let signals: Vec<String> = c
                    .overlap
                    .signals
                    .iter()
                    .map(|s| format!("{} {:.2}", s.signal.as_str(), s.score))
                    .collect();
                println!(
                    "  found  {id}  {:?} {:?}  [{}]",
                    c.overlap.kind,
                    outcome,
                    signals.join(", ")
                );
            }
            None => println!("  missed {id}  {:?}", want),
        }
    }
    let planted_sets: Vec<Set> = planted.iter().map(members).collect();
    let false_clusters: Vec<&Set> = found
        .iter()
        .map(|(m, _)| m)
        .filter(|m| !planted_sets.contains(m))
        .collect();
    for f in &false_clusters {
        println!("  false  {f:?}");
    }
    let mut near = Vec::new();
    for n in key["near_misses"].as_array().expect("near_misses") {
        let pair = members(n);
        if found.iter().any(|(m, _)| pair.is_subset(m)) {
            near.push(n["id"].as_str().expect("id").to_owned());
        }
    }

    let recall = hits as f64 / planted.len() as f64;
    let false_rate = if found.is_empty() {
        0.0
    } else {
        false_clusters.len() as f64 / found.len() as f64
    };
    println!(
        "\n  recall {hits}/{} = {recall:.2}; false clusters {}/{} = {false_rate:.2}; near-misses clustered: {near:?}; wrong kind or outcome: {wrong:?}\n",
        planted.len(),
        false_clusters.len(),
        found.len()
    );
    assert!(recall >= 0.9, "X5: recall {recall:.2} is under 0.90");
    assert!(
        false_rate <= 0.1,
        "X5: false clusters {false_rate:.2} are over 0.10"
    );
    assert!(wrong.is_empty(), "wrong kind or outcome: {wrong:?}");
}

/// The same corpus gives the same clusters, ids and order every run.
#[test]
fn x5_is_repeatable() {
    let root = corpus();
    let run = || {
        let mut lock = SourcesLock::default();
        let mut listings = Vec::new();
        let mut candidates = Vec::new();
        for (rank, id) in ["team-handbook", "dev-practices", "doc-tools"]
            .into_iter()
            .enumerate()
        {
            let f = load::folder(id, &root.join(id));
            lock.sources
                .push(source(id, u32::try_from(rank + 1).expect("small")));
            listings.push((id.to_owned(), f.listed));
            candidates.extend(f.candidates);
        }
        let index = SourceIndex::build(&lock, listings);
        let r = detect(
            &candidates,
            &index,
            &BTreeMap::new(),
            &Options::new("2026-11-16T12:00:00Z"),
        );
        serde_json::to_string(&r).expect("serialises")
    };
    assert_eq!(run(), run());
}
