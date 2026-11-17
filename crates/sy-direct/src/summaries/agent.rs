//! Summaries an agent writes, when a person asks (plan 18 §3.1, §5.2).
//!
//! Synapse runs no model of its own. A person asks for better words than the draft; the app starts
//! their agent through the bridge (L1.2) with [`Ask::prompt`], scoped to the folder. The agent
//! reads the items through Synapse's tools and answers with JSON. [`take`] turns that answer into a
//! proposal like any other: the person reviews the diff before anything is written.
//!
//! - **The hashes are Synapse's, never the agent's.** Each summary records the hash its item had
//!   when the person asked. If the item changed during the run, the new summary reads as stale at
//!   once, as it should.
//! - **The answer is data.** Only the items asked about are taken. Each L0 and L1 is checked
//!   against the schema's limits; one that breaks them is left out, with a note, and the item
//!   keeps its draft.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sy_index::IndexItem;
use sy_write::Proposal;

use super::draft::one_line;
use super::{L0_MAX, L1_MAX, SELF, Words, change_for, folder_hash, folders, join, proposal};

/// One item an agent is asked to summarise, with its hash when asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// Its name in the folder; `.` for the folder.
    pub item: String,
    /// Its path in the workspace.
    pub path: String,
    pub kind: String,
    pub hash: String,
}

/// A request for summaries: the folder, the items, and the prompt the agent gets. It is kept
/// beside the run, so its answer can be taken after a restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub folder: String,
    pub items: Vec<Asked>,
    pub prompt: String,
}

/// What [`take`] made of an answer.
#[derive(Debug, Clone, Default)]
pub struct Taken {
    /// None when the file would not change.
    pub proposal: Option<Proposal>,
    /// The items whose words came from the agent.
    pub used: Vec<String>,
    /// What was left out, and why.
    pub notes: Vec<String>,
}

/// Asks for summaries of `only` in `folder` (every item and the folder itself when none).
pub fn ask(items: &[IndexItem], folder: &str, only: Option<&[String]>) -> Result<Ask, String> {
    let f = folders(items);
    let members = f
        .folders
        .get(folder)
        .ok_or_else(|| format!("{folder} holds no item to summarise"))?;
    let mut asked = Vec::new();
    let wants = |i: &str| only.is_none_or(|o| o.iter().any(|x| x == i));
    if wants(SELF) {
        asked.push(Asked {
            item: SELF.to_owned(),
            path: folder.to_owned(),
            kind: "folder".to_owned(),
            hash: folder_hash(members),
        });
    }
    for m in members.iter().filter(|m| wants(&m.item)) {
        asked.push(Asked {
            item: m.item.clone(),
            path: m.path.clone(),
            kind: m.kind.as_str().to_owned(),
            hash: m.hash.clone().unwrap_or_default(),
        });
    }
    if let Some(o) = only {
        let known: BTreeSet<&str> = asked.iter().map(|a| a.item.as_str()).collect();
        if let Some(x) = o.iter().find(|x| !known.contains(x.as_str())) {
            return Err(format!("{} isn't an item in {folder}", join(folder, x)));
        }
    }
    if asked.is_empty() {
        return Err(format!("nothing in {folder} to summarise"));
    }
    let list: String = asked
        .iter()
        .map(|a| format!("- `{}`: the {} at `{}`\n", a.item, a.kind, a.path))
        .collect();
    let prompt = format!(
        "Write summaries for these items in the folder `{folder}`. Read each one first (use `read`; for a folder, read the items in it).\n\n{list}\nFor each item write:\n- l0: one line an agent reads first, at most {L0_MAX} characters, no line break. Say what it is for.\n- l1: a short paragraph, at most {L1_MAX} characters. Say what it covers and when to open it.\n\nWrite in plain words. Don't propose any change. Answer with only this JSON, no other text:\n{{\"summaries\": [{{\"item\": \"<the name above>\", \"l0\": \"...\", \"l1\": \"...\"}}]}}\n"
    );
    Ok(Ask {
        folder: folder.to_owned(),
        items: asked,
        prompt,
    })
}

/// The JSON in an agent's answer: a fenced block, else the outermost braces or brackets.
fn json_in(answer: &str) -> Option<Value> {
    let fenced = answer.split("```").skip(1).step_by(2).find_map(|block| {
        let body = block.split_once('\n').map_or(block, |(first, rest)| {
            if first.trim().chars().all(|c| c.is_ascii_alphanumeric()) {
                rest
            } else {
                block
            }
        });
        serde_json::from_str(body.trim()).ok()
    });
    fenced.or_else(|| {
        ['{', '[']
            .into_iter()
            .filter_map(|open| {
                let close = if open == '{' { '}' } else { ']' };
                let a = answer.find(open)?;
                let b = answer.rfind(close)?;
                (b > a)
                    .then(|| serde_json::from_str(&answer[a..=b]).ok())
                    .flatten()
            })
            .next()
    })
}

/// The agent's words for each item, checked: only items asked about, within the limits.
fn words(ask: &Ask, answer: &str) -> (BTreeMap<String, Words>, Vec<String>) {
    let mut notes = Vec::new();
    let Some(v) = json_in(answer) else {
        notes.push("the agent's answer holds no JSON; nothing was taken".to_owned());
        return (BTreeMap::new(), notes);
    };
    let list = v
        .get("summaries")
        .cloned()
        .unwrap_or(v)
        .as_array()
        .cloned()
        .unwrap_or_default();
    let hashes: BTreeMap<&str, &str> = ask
        .items
        .iter()
        .map(|a| (a.item.as_str(), a.hash.as_str()))
        .collect();
    let mut out = BTreeMap::new();
    for e in list {
        let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or_default();
        let item = s("item").trim();
        let Some(hash) = hashes.get(item) else {
            notes.push(format!("{item:?} wasn't asked about; left out"));
            continue;
        };
        let l0 = one_line(s("l0"));
        let l1: String = s("l1")
            .trim()
            .chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .collect();
        let n0 = l0.chars().count();
        let n1 = l1.chars().count();
        if l0.is_empty() || n0 > L0_MAX {
            notes.push(format!(
                "{item}: its L0 is {n0} characters, not 1 to {L0_MAX}; it keeps its draft"
            ));
        } else if l1.is_empty() || n1 > L1_MAX {
            notes.push(format!(
                "{item}: its L1 is {n1} characters, not 1 to {L1_MAX}; it keeps its draft"
            ));
        } else if hash.is_empty() {
            notes.push(format!(
                "{item}: it had no hash when asked; it keeps its draft"
            ));
        } else if out
            .insert(
                item.to_owned(),
                Words {
                    l0,
                    l1,
                    hash: (*hash).to_owned(),
                },
            )
            .is_some()
        {
            notes.push(format!("{item} was answered twice; the last is kept"));
        }
    }
    for a in &ask.items {
        if !out.contains_key(&a.item) && !notes.iter().any(|n| n.starts_with(&a.item)) {
            notes.push(format!("{}: no answer; it keeps its draft", a.item));
        }
    }
    (out, notes)
}

/// Turns an agent's answer to `ask` into a proposal for the folder's file. Items not answered,
/// and answers that break the rules, keep the usual treatment: fresh entries stay, stale and
/// missing ones are drafted.
pub fn take(
    root: &Path,
    items: &[IndexItem],
    ask: &Ask,
    answer: &str,
    now: &str,
) -> Result<Taken, String> {
    let (given, mut notes) = words(ask, answer);
    let f = folders(items);
    let members = f.folders.get(&ask.folder).map_or(&[][..], Vec::as_slice);
    if members.is_empty() {
        return Err(format!("{} holds no item now", ask.folder));
    }
    let present: BTreeSet<&str> = members
        .iter()
        .map(|m| m.item.as_str())
        .chain([SELF])
        .collect();
    let given: BTreeMap<String, Words> = given
        .into_iter()
        .filter(|(item, _)| {
            let here = present.contains(item.as_str());
            if !here {
                notes.push(format!("{item} is gone from {}; left out", ask.folder));
            }
            here
        })
        .collect();
    let used = given.keys().cloned().collect();
    let change = change_for(root, &ask.folder, members, &given, now)?;
    Ok(Taken {
        proposal: proposal(
            change.into_iter().collect(),
            "the words come from your agent",
        ),
        used,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask() -> Ask {
        Ask {
            folder: "notes".into(),
            items: vec![Asked {
                item: "a.md".into(),
                path: "notes/a.md".into(),
                kind: "knowledge".into(),
                hash: format!("sha256:{}", "a".repeat(64)),
            }],
            prompt: String::new(),
        }
    }

    #[test]
    fn json_is_found_fenced_bare_or_in_prose() {
        let want = r#"{"summaries":[{"item":"a.md","l0":"A.","l1":"Aa."}]}"#;
        for answer in [
            want.to_owned(),
            format!("Here you go:\n```json\n{want}\n```\nDone."),
            format!("Sure. {want} Hope that helps."),
        ] {
            let (w, notes) = words(&ask(), &answer);
            assert_eq!(w["a.md"].l0, "A.", "{answer}: {notes:?}");
        }
    }

    #[test]
    fn answers_outside_the_ask_or_the_limits_are_left_out() {
        let answer = format!(
            r#"{{"summaries":[{{"item":"../../etc","l0":"x","l1":"y"}},{{"item":"a.md","l0":"{}","l1":"ok"}}]}}"#,
            "x".repeat(201)
        );
        let (w, notes) = words(&ask(), &answer);
        assert!(w.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("wasn't asked")),
            "{notes:?}"
        );
        assert!(
            notes.iter().any(|n| n.contains("201 characters")),
            "{notes:?}"
        );
        let (w, notes) = words(&ask(), "I couldn't read it.");
        assert!(w.is_empty());
        assert!(notes[0].contains("no JSON"));
    }
}
