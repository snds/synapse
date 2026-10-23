//! Exit tests E2 and E5 against the routing oracle (docs/stage-0/routing-oracle-v0.md): every
//! request must get the same answer, field for field, as the workspace's Python routers gave on
//! the same snapshot, and each answer must take under 50 ms.
//!
//! The oracle holds Sean's trigger phrases, so it stays local and this test prints request IDs
//! only. Run it where the oracle and its snapshot exist:
//!   SY_ORACLE=<oracle.jsonl> cargo test --release -p sy-route --test oracle -- --ignored --nocapture
//! The snapshot is the `brain` the oracle's first line names; SY_ORACLE_BRAIN overrides it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sy_route::Router;

/// The oracle's answer fields, in the order they're reported.
const FIELDS: [&str; 9] = [
    "matched",
    "load",
    "suggest",
    "lenses",
    "route_lines",
    "route_hits",
    "unique",
    "any_layer0",
    "followthrough",
];

#[test]
#[ignore = "needs the local routing oracle and its snapshot"]
fn routing_oracle() {
    let path = std::env::var("SY_ORACLE").expect("set SY_ORACLE to the oracle .jsonl");
    let text = std::fs::read_to_string(&path).expect("read the oracle");
    let mut lines = text.lines();
    let header: Value = serde_json::from_str(lines.next().expect("a header line")).unwrap();
    let brain = std::env::var("SY_ORACLE_BRAIN")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(header["brain"].as_str().expect("brain path")));

    // Compare like with like: the snapshot's routing inputs must be the ones the oracle used.
    for (rel, want) in header["inputs"].as_object().expect("input fingerprints") {
        let Some(want) = want.as_str() else { continue };
        let bytes = std::fs::read(brain.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let hex: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let got = format!("sha256:{hex}");
        assert_eq!(got, want, "{rel} differs from the oracle's input");
    }

    let start = Instant::now();
    let router = Router::load(&brain);
    let load_time = start.elapsed();
    assert!(router.warnings.is_empty(), "{:?}", router.warnings);

    let mut total = 0;
    let mut identical = 0;
    let mut misses: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut slowest = Duration::ZERO;
    let mut all = Duration::ZERO;
    for line in lines {
        let rec: Value = serde_json::from_str(line).unwrap();
        let utterance = rec["utterance"].as_str().unwrap();
        let t = Instant::now();
        let route = router.route(utterance);
        let took = t.elapsed();
        slowest = slowest.max(took);
        all += took;

        let ls = &route.load_set;
        let h = &route.hints;
        let got: [Value; 9] = [
            json!(ls.matched),
            json!(ls.load),
            json!(ls.suggest),
            json!(ls.lenses),
            json!(h.lines),
            json!(h.hits),
            json!(h.unique),
            json!(h.any_layer0),
            json!(h.followthrough),
        ];
        let id = rec["id"].as_str().unwrap().to_owned();
        let mut same = true;
        // An oracle built before D133 may load a foundation late across chains: compare its load
        // with foundations moved first, the order the router now gives.
        let mut expect = rec["expect"].clone();
        if let Some(list) = expect["load"].as_array() {
            let names: Vec<String> = list
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            expect["load"] = json!(
                sy_route::foundations_first(&names, |s| router.tier(s) == Some("foundation"))
            );
        }
        for (field, got) in FIELDS.iter().zip(got) {
            if expect[field] != got {
                same = false;
                misses.entry(field).or_default().push(id.clone());
            }
        }
        total += 1;
        identical += usize::from(same);
    }

    println!(
        "E2: {identical} / {total} requests identical. Router loaded {} skills in {:.1} ms.",
        router.skill_count(),
        load_time.as_secs_f64() * 1000.0
    );
    println!(
        "E5: answers took {:.3} ms on average, {:.3} ms at most.",
        all.as_secs_f64() * 1000.0 / total.max(1) as f64,
        slowest.as_secs_f64() * 1000.0
    );
    for (field, ids) in &misses {
        println!(
            "  {field}: {} differ, e.g. {:?}",
            ids.len(),
            &ids[..ids.len().min(8)]
        );
    }
    assert_eq!(
        total,
        header["requests"].as_u64().unwrap() as usize,
        "every request replayed"
    );
    assert_eq!(identical, total, "E2: every answer identical");
    assert!(
        slowest < Duration::from_millis(50),
        "E5: each answer under 50 ms"
    );
}

/// Import C's baseline (Stage 3 item 4) against the same oracle: the engine builds the oracle's
/// request set, in its order, and answers each request as the oracle did.
#[test]
#[ignore = "needs the local routing oracle and its snapshot"]
fn the_baseline_is_the_oracle() {
    let path = std::env::var("SY_ORACLE").expect("set SY_ORACLE to the oracle .jsonl");
    let text = std::fs::read_to_string(&path).expect("read the oracle");
    let mut lines = text.lines();
    let header: Value = serde_json::from_str(lines.next().expect("a header line")).unwrap();
    let brain = std::env::var("SY_ORACLE_BRAIN")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(header["brain"].as_str().expect("brain path")));
    let rows: Vec<Value> = lines.map(|l| serde_json::from_str(l).unwrap()).collect();
    let edge: Vec<sy_route::baseline::EdgeCase> = rows
        .iter()
        .filter(|r| r["source"] == "edge-case")
        .map(|r| sy_route::baseline::EdgeCase {
            id: r["case_id"].as_str().unwrap_or("").to_owned(),
            utterance: r["utterance"].as_str().unwrap().to_owned(),
        })
        .collect();
    let b = sy_route::baseline::baseline(&brain, &edge);
    assert!(b.stable, "two runs agree");
    assert_eq!(b.rows.len(), rows.len(), "the same number of requests");
    let mut differ = Vec::new();
    for (mine, theirs) in b.rows.iter().zip(&rows) {
        let same_request = mine.request.utterance == theirs["utterance"].as_str().unwrap_or("")
            && mine.request.source == theirs["source"].as_str().unwrap_or("");
        let e = &theirs["expect"];
        let same_answer = json!(mine.expect.matched) == e["matched"]
            && json!(mine.expect.load) == e["load"]
            && json!(mine.expect.suggest) == e["suggest"]
            && json!(mine.expect.lenses) == e["lenses"]
            && json!(mine.expect.route_lines) == e["route_lines"]
            && json!(mine.expect.unique) == e["unique"]
            && json!(mine.expect.any_layer0) == e["any_layer0"]
            && json!(mine.expect.followthrough) == e["followthrough"];
        if !(same_request && same_answer) && differ.len() < 10 {
            differ.push(theirs["id"].as_str().unwrap_or("?").to_owned());
        }
    }
    println!(
        "baseline: {} requests, stable {}, {} differ: {:?}",
        b.rows.len(),
        b.stable,
        differ.len(),
        differ
    );
    assert!(
        differ.is_empty(),
        "requests differing from the oracle (IDs only): {differ:?}"
    );
}
