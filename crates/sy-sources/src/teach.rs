//! What the person's own words teach the router, kept on this device only (skill order spec,
//! sections 4 and 5): `routing-learned/<key>.events.jsonl`, and near-miss answers in
//! `routing-learned/<key>.json`. The nightly step turns events into changes; this only writes them.
//!
//! No request is ever kept. A missed one leaves codes of its word runs, and a run's words only once
//! two other chats had the same code.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha256;
use sy_route::integrations::Loaded;
use sy_route::learned::{Asked, Learned, VERSION};
use sy_route::order::{Lead, Said as Named};
use sy_route::words::{forms, words};

pub use sy_route::learned::Said;

/// Events older than this are deleted.
const KEEP_DAYS: i64 = 60;
/// Other chats that must share a run before its words are kept.
const OTHERS: usize = 2;

/// One line of the events file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub day: String,
    pub chat: String,
    pub kind: String,
    /// The integration's id.
    pub item: String,
    #[serde(default)]
    pub phrase: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub standing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Codes, never words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    /// The words of a code that two other chats had too.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
}

/// The request a new one may correct.
#[derive(Debug, Deserialize)]
pub struct Before {
    pub request: String,
    /// The integration and phrase pairs that led it.
    #[serde(default)]
    pub led: Vec<(String, String)>,
}

/// What the router says about the request before.
pub struct Earlier {
    /// The integrations and skills it named.
    pub said: Vec<Named>,
    /// The integration and phrase pairs in it that would lead on their own.
    pub held: Vec<(String, String)>,
}

/// One request's notes, saved together.
pub struct Now<'a> {
    pub device: &'a Path,
    pub root: &'a Path,
    pub day: &'a str,
    pub chat: Option<String>,
    pub employer: bool,
    /// Each with the runs it could teach, still as words.
    pub events: Vec<(Event, Vec<String>)>,
}

impl Now<'_> {
    fn note(&mut self, kind: &str, item: &str, phrase: Option<&str>) -> Event {
        Event {
            day: self.day.to_owned(),
            chat: self.chat.clone().unwrap_or_default(),
            kind: kind.to_owned(),
            item: item.to_owned(),
            phrase: phrase.map(str::to_owned),
            standing: false,
            to: None,
            runs: Vec::new(),
            words: BTreeMap::new(),
        }
    }

    /// What this request corrects about the last one, by fixed rules. Returns the pairs that step
    /// back for the rest of the chat.
    pub fn corrected(
        &mut self,
        request: &str,
        before: &Before,
        earlier: &Earlier,
        said: &[Named],
    ) -> Vec<(String, String)> {
        let standing = STANDING.iter().any(|p| has(request, p));
        let never = has(request, "never");
        let wanted: Vec<&Named> = said.iter().filter(|s| !s.refused && !never).collect();
        let mut aside = Vec::new();
        for (item, phrase) in &before.led {
            let its = said.iter().find(|s| s.item == *item);
            let other = wanted.iter().find(|s| s.item != *item);
            let mut e = match (its, other) {
                (Some(s), _) if s.refused || never => self.note("turned-down", item, Some(phrase)),
                (None, Some(o)) => {
                    let mut e = self.note("named-other", item, Some(phrase));
                    e.to = Some(o.item.clone());
                    e
                }
                _ => continue,
            };
            e.standing = standing;
            self.events.push((e, Vec::new()));
            aside.push((item.clone(), phrase.clone()));
        }
        for s in wanted.iter().filter(|s| s.integration) {
            if before.led.iter().all(|(item, _)| *item != s.item) {
                // It had the phrase and still didn't lead, so this speaks against what held it back.
                let had = earlier.held.iter().filter(|(item, _)| *item == s.item);
                let mut had: Vec<Option<&str>> = had.map(|(_, p)| Some(p.as_str())).collect();
                let known = !had.is_empty() || earlier.said.iter().any(|e| e.item == s.item);
                if had.is_empty() {
                    had.push(None);
                }
                // Only words no phrase covers can teach one. Nobody's work words are kept from an
                // employer's repo, not even as codes.
                let runs = if self.employer || known {
                    Vec::new()
                } else {
                    runs(&before.request)
                };
                for phrase in had {
                    let mut e = self.note("named-missed", &s.item, phrase);
                    e.standing = standing;
                    self.events.push((e, runs.clone()));
                }
            }
        }
        aside
    }

    /// Every integration that leads. A step-back is judged against how often it did.
    pub fn led(&mut self, leads: &[Lead], parts: &[Loaded]) {
        for l in leads {
            let its = |p: &Loaded| p.id.split(':').next() == Some(l.lead.as_str());
            if parts.iter().any(its) {
                let e = self.note("led", &l.lead, Some(&l.phrase));
                self.events.push((e, Vec::new()));
            }
        }
    }

    /// Adds the notes to the file, and drops what's too old. A chat with no id can't be counted, so
    /// nothing is kept for it.
    pub fn save(self) -> Result<(), String> {
        if self.chat.is_none() || self.events.is_empty() {
            return Ok(());
        }
        let files = Files::of(self.device, self.root)?;
        let _held = files.hold()?;
        let text = std::fs::read_to_string(&files.events).unwrap_or_default();
        let mut all: Vec<Event> = text
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .filter(|e: &Event| recent(&e.day, self.day))
            .collect();
        for (mut e, runs) in self.events {
            if !runs.is_empty() {
                let key = files.word_key()?;
                for run in runs {
                    let code = code(&key, &run)?;
                    let others: BTreeSet<&str> = all
                        .iter()
                        .filter(|o| o.item == e.item && o.chat != e.chat && o.runs.contains(&code))
                        .map(|o| o.chat.as_str())
                        .collect();
                    if others.len() >= OTHERS {
                        e.words.insert(code.clone(), run);
                    }
                    e.runs.push(code);
                }
            }
            // The same thing again in one chat on one day says nothing new.
            if !all.contains(&e) {
                all.push(e);
            }
        }
        let mut out = String::new();
        for e in &all {
            out.push_str(&serde_json::to_string(e).map_err(|e| e.to_string())?);
            out.push('\n');
        }
        files.replace(&files.events, out.as_bytes())
    }
}

/// Words that ask for a lasting change.
const STANDING: [&str; 3] = ["always", "never", "from now on"];

fn has(request: &str, phrase: &str) -> bool {
    !sy_route::words::find(&forms(phrase), &words(request)).is_empty()
}

fn recent(day: &str, today: &str) -> bool {
    let read = |d: &str| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok();
    match (read(day), read(today)) {
        (Some(d), Some(t)) => (t - d).num_days() <= KEEP_DAYS,
        _ => false,
    }
}

/// Every run of two to four words, as typed, in lowercase.
fn runs(request: &str) -> Vec<String> {
    let all: Vec<String> = words(request)
        .iter()
        .map(|w| request[w.start..w.end].to_lowercase())
        .collect();
    let of = |n: usize| all.windows(n).map(|w| w.join(" ")).collect::<Vec<_>>();
    let set: BTreeSet<String> = (2..=4).flat_map(of).collect();
    set.into_iter().collect()
}

/// The first 32 hex characters of the run's HMAC-SHA256.
fn code(key: &[u8], run: &str) -> Result<String, String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(|e| e.to_string())?;
    mac.update(run.as_bytes());
    let sum = mac.finalize().into_bytes();
    Ok(sum[..16].iter().map(|b| format!("{b:02x}")).collect())
}

/// Remembers a near-miss question, or its answer.
pub fn answered(
    device: &Path,
    root: &Path,
    term: &str,
    answer: Said,
    means: (String, String),
    chat: &str,
    day: &str,
) -> Result<(), String> {
    let files = Files::of(device, root)?;
    let _held = files.hold()?;
    let mut l = files.learned()?;
    let old = l.answers.iter().position(|a| forms(&a.term) == forms(term));
    let had = old.map(|n| l.answers.remove(n));
    // Showing the question again never takes back what the person said.
    if let Some(had) = had.clone().filter(|_| answer == Said::None) {
        l.answers.push(had);
    } else {
        l.answers.push(Asked {
            term: term.to_owned(),
            answer,
            means: matches!(answer, Said::Always | Said::Once).then_some(means),
            chat: Some(chat.to_owned()),
            asked: had.and_then(|h| h.asked).or(Some(day.to_owned())),
            shown: Some(day.to_owned()),
        });
    }
    let text = serde_json::to_vec_pretty(&l).map_err(|e| e.to_string())?;
    files.replace(&files.learned, &text)
}

/// The workspace's files on this device.
struct Files {
    dir: PathBuf,
    events: PathBuf,
    learned: PathBuf,
}

impl Files {
    fn of(device: &Path, root: &Path) -> Result<Files, String> {
        let dir = device.join("routing-learned");
        let key = sy_model::device::key(root);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Files {
            events: dir.join(format!("{key}.events.jsonl")),
            learned: dir.join(format!("{key}.json")),
            dir,
        })
    }

    /// One writer at a time. The lock goes when the file is dropped.
    fn hold(&self) -> Result<File, String> {
        let io = |e: std::io::Error| format!("{}: {e}", self.dir.display());
        let at = self.dir.join(".lock");
        let mut open = OpenOptions::new();
        // Windows won't lock a file opened only to append.
        open.create(true).read(true).append(true);
        let f = open.open(at).map_err(io)?;
        f.lock().map_err(io)?;
        Ok(f)
    }

    /// The learned file. One this version can't read is left alone, never written over.
    fn learned(&self) -> Result<Learned, String> {
        let Ok(text) = std::fs::read_to_string(&self.learned) else {
            return Ok(Learned {
                version: VERSION,
                ..Learned::default()
            });
        };
        let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if v["version"] != VERSION {
            return Err("a newer version keeps what's learned here. Update this app".to_owned());
        }
        serde_json::from_value(v).map_err(|e| e.to_string())
    }

    /// The key the codes are made with: made once, for this user only, and never sent anywhere.
    fn word_key(&self) -> Result<Vec<u8>, String> {
        let at = self.dir.join("word-key");
        if let Ok(key) = std::fs::read(&at)
            && key.len() == 32
        {
            return Ok(key);
        }
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|e| e.to_string())?;
        self.replace(&at, &key)?;
        Ok(key.to_vec())
    }

    /// Replaces a file in one step. Only the user can read it.
    fn replace(&self, at: &Path, bytes: &[u8]) -> Result<(), String> {
        let io = |e: std::io::Error| format!("{}: {e}", at.display());
        let name = at.file_name().unwrap_or_default().to_string_lossy();
        let tmp = self.dir.join(format!(".{name}.{}.tmp", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let mut open = OpenOptions::new();
        open.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        let mut f = open.open(&tmp).map_err(io)?;
        f.write_all(bytes).map_err(io)?;
        f.sync_all().map_err(io)?;
        drop(f);
        std::fs::rename(&tmp, at).map_err(io)
    }
}
