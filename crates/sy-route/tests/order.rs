//! The shared skill-order cases, copied from the reference workspace's
//! `09-tools/fixtures/skill_order/`: its Python router passes the same ones. Change a case there
//! first, together with the spec.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sy_route::lead_line;
use sy_route::order::{
    Answer, Caller, CanAsk, How, Integration, Order, Part, Phrase, Skill, order,
};
use sy_route::words::forms;

fn cases() -> Value {
    serde_json::from_str(include_str!("skill_order/order.json")).unwrap()
}

fn strings(v: &Value) -> Vec<String> {
    let all = v.as_array().into_iter().flatten();
    all.map(|s| s.as_str().unwrap().to_owned()).collect()
}

fn pairs(v: &Value) -> Vec<(String, String)> {
    let all = v.as_array().into_iter().flatten().map(strings);
    all.map(|p| (p[0].clone(), p[1].clone())).collect()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}

fn skill(name: &str, v: &Value, all: &Value) -> Skill {
    fn chain(name: &str, all: &Value, out: &mut Vec<String>) {
        for r in strings(&all[name]["requires"]) {
            chain(&r, all, out);
        }
        if !out.iter().any(|n| n == name) {
            out.push(name.to_owned());
        }
    }
    let mut steps = Vec::new();
    chain(name, all, &mut steps);
    Skill {
        name: name.to_owned(),
        triggers: strings(&v["triggers"]),
        chain: steps,
        foundation: v["tier"] == "foundation",
        governed_by: strings(&v["governed_by"]),
        linked: v["linked"] == true,
    }
}

/// Whether the case leaves a part usable. [`sy_route::integrations`] has its own tests of how that
/// is read from the lock and the device's file.
fn usable(s: &Value, key: &str) -> bool {
    let d = &s["device_parts"][key];
    let paused = d["file"] == "current" && !matches!(d["says"].as_str(), None | Some("usable"));
    s["part_not_usable"][key].is_null() && d["held"].is_null() && d["copy"] != "differs" && !paused
}

fn on_here(s: &Value, id: &str) -> bool {
    let w = &s["where"][id];
    let everywhere = json!("all");
    let projects = if w.is_null() {
        &everywhere
    } else {
        &w["projects"]
    };
    let outside = w.is_null() || w["outside"] == true;
    match s["project"].as_str().unwrap_or("store") {
        "outside" => outside,
        "unknown" => outside && projects == "all",
        p => projects == "all" || strings(projects).iter().any(|x| x == p),
    }
}

fn integration(id: &str, v: &Value, s: &Value) -> Integration {
    let mut phrases: Vec<Phrase> = Vec::new();
    for p in v["phrases"].as_array().unwrap() {
        let said = forms(p["text"].as_str().unwrap());
        let by_hand = s["strength"][id].as_object().into_iter().flatten();
        let mut by_hand = by_hand.filter(|(t, _)| forms(t) == said);
        let hand = by_hand.next().and_then(|(_, v)| v.as_str());
        phrases.push(Phrase {
            text: text(&p["text"]),
            strong: hand.unwrap_or(p["strength"].as_str().unwrap()) == "strong",
            by_hand: hand.is_some(),
            parts: strings(&p["parts"]),
            stands_for: None,
        });
    }
    for (kind, strong) in [("synonyms", true), ("weak_synonyms", false)] {
        for (term, of) in s[kind][id].as_object().into_iter().flatten() {
            phrases.push(Phrase {
                text: term.clone(),
                strong,
                by_hand: true,
                parts: Vec::new(),
                stands_for: Some(text(of)),
            });
        }
    }
    let names = v["names"].as_object().unwrap().iter();
    let parts = v["parts"].as_object().unwrap().iter();
    Integration {
        id: id.to_owned(),
        lead_when_fits: s["lead_when_fits"][id] != false,
        names: names.map(|(n, p)| (n.clone(), strings(p))).collect(),
        everyday: v["name_is_everyday_word"] == true,
        phrases,
        not_for: strings(&v["not_for"]),
        covers: strings(&v["covers"]),
        parts: parts
            .filter(|(p, _)| usable(s, &format!("{id}:{p}")))
            .map(|(p, k)| Part {
                id: p.clone(),
                skill: k == "skill",
            })
            .collect(),
    }
}

fn caller(s: &Value) -> Caller {
    let learned = s["learned"].as_array().into_iter().flatten();
    let answers = s["answers"].as_array().into_iter().flatten();
    Caller {
        chat: None,
        limits: false,
        set_aside: pairs(&s["set_aside"]),
        stepped_back: learned
            .filter(|l| l["change"] == "step-back" && l["state"] == "confirmed")
            .map(|l| (text(&l["item"]), text(&l["phrase"])))
            .collect(),
        answers: answers
            .map(|a| {
                let means = a["answer"] == "always" || a["this_chat"] == true;
                let of = strings(&a["for"]);
                Answer {
                    term: text(&a["term"]),
                    means: means.then(|| (of[0].clone(), of[1].clone())),
                }
            })
            .collect(),
        can_ask: match s["can_ask"].as_str() {
            Some("line") => CanAsk::Line,
            Some("none") => CanAsk::None,
            _ => CanAsk::Card,
        },
        asked: s["asked_in_chat"] == true,
        employer: s["employer_repo"] == true,
    }
}

fn answer(o: &Order) -> Value {
    let leads = o.leads.iter();
    json!({
        "load": o.load,
        "leads": leads.map(|l| json!({"phrase": l.phrase, "lead": l.lead})).collect::<Vec<_>>(),
        "backup": o.backup,
        "checks": o.checks,
        "bans_from": o.bans_from,
        "suggest": o.suggest,
        "ask": o.ask.as_ref().map(|a| json!({
            "term": a.term,
            "phrase": a.phrase,
            "integrations": a.integrations,
            "how": match a.how { How::Card => "card", How::Line => "line", How::List => "list" },
        })),
    })
}

#[test]
fn the_shared_cases() {
    let all = cases();
    let mut wrong = BTreeMap::new();
    let n = all["cases"].as_array().unwrap().len();
    assert_eq!(n, 136);
    for c in all["cases"].as_array().unwrap() {
        let s = &c["settings"];
        let mut ws = all["workspace"]["skills"].clone();
        for (k, v) in s["extra_skills"].as_object().into_iter().flatten() {
            ws[k] = v.clone();
        }
        let skills: Vec<Skill> = ws
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| skill(k, v, &ws))
            .collect();
        let integrations: Vec<Integration> = strings(&s["on"])
            .iter()
            .filter(|id| s["not_live"][id.as_str()].is_null() && on_here(s, id))
            .map(|id| integration(id, &all["integrations"][id], s))
            .collect();
        let stack = if s["stack"].is_null() {
            &all["defaults"]["stack"]
        } else {
            &s["stack"]
        };
        let stack: Vec<Vec<String>> = stack.as_array().unwrap().iter().map(strings).collect();
        let request = c["request"].as_str().unwrap();
        let o = order(request, &skills, &integrations, &stack, &caller(s));
        let mut got = answer(&o);
        // Some cases also give the exact line for each lead.
        if !c["expect"]["lines"].is_null() {
            let name = |id| {
                let names = all["integrations"][id]["names"].as_object();
                let first = names.and_then(|n| n.keys().next());
                first.map_or(id, String::as_str)
            };
            let lines: Vec<String> = o.leads.iter().map(|l| lead_line(l, name)).collect();
            got["lines"] = json!(lines);
        }
        let mut want = c["expect"].clone();
        want.as_object_mut().unwrap().remove("layer_zero");
        if got != want {
            wrong.insert(
                text(&c["id"]),
                format!("{request}\n  got  {got}\n  want {want}"),
            );
        }
    }
    let shown: Vec<String> = wrong.iter().map(|(k, v)| format!("{k}: {v}")).collect();
    assert!(
        wrong.is_empty(),
        "{} of {n}\n{}",
        wrong.len(),
        shown.join("\n")
    );
}

#[test]
fn the_shared_word_forms() {
    for w in cases()["word_forms"].as_array().unwrap() {
        let same = forms(w["a"].as_str().unwrap()) == forms(w["b"].as_str().unwrap());
        assert_eq!(same, w["same"] == true, "{w}");
    }
}
