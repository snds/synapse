//! What this device learned about a workspace's integrations: `routing-learned/<key>.json` in the
//! device's folder (skill order spec, sections 4 and 5). It never goes in the workspace, because
//! it can hold the person's own words.
//!
//! A file that is missing, doesn't read, or has a version this doesn't know holds nothing.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::order::Answer;
use crate::words::forms;

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The phrase became weak for that integration.
    StepBack,
    /// The integration gained the phrase.
    AddPhrase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Waiting,
    NeedsYou,
    /// The only state in use.
    Confirmed,
    Off,
    Undone,
}

/// A rule learned from corrections. Dates are `YYYY-MM-DD`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// The integration's id.
    pub item: String,
    pub phrase: String,
    pub change: Kind,
    pub state: State,
    /// How many chats are behind it.
    #[serde(default)]
    pub chats: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirms: Option<String>,
    /// When the person chose something for it in the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided: Option<String>,
    /// What an added phrase loads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Said {
    Always,
    Once,
    No,
    /// It was asked, and nobody answered.
    None,
}

/// One near-miss question that was asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub term: String,
    pub answer: Said,
    /// The integration and the phrase the term stands for.
    #[serde(rename = "for", default, skip_serializing_if = "Option::is_none")]
    pub means: Option<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
}

/// The whole file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Learned {
    pub version: u32,
    #[serde(default)]
    pub changes: Vec<Change>,
    #[serde(default)]
    pub answers: Vec<Asked>,
    /// What a newer version added, kept when this one saves.
    #[serde(flatten)]
    pub more: serde_json::Map<String, serde_json::Value>,
}

impl Learned {
    pub fn read(file: &Path) -> Learned {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let l: Learned = serde_json::from_str(&text).unwrap_or_default();
        if l.version == VERSION {
            l
        } else {
            Learned::default()
        }
    }

    /// The confirmed changes of one kind.
    pub fn confirmed(&self, kind: Kind) -> impl Iterator<Item = &Change> {
        let all = self.changes.iter();
        all.filter(move |c| c.change == kind && c.state == State::Confirmed)
    }

    /// The answers, as they hold in this chat. "Just this time" means nothing in another one, and
    /// the term still isn't asked about again.
    pub fn answers(&self, chat: Option<&str>) -> Vec<Answer> {
        let holds = |a: &Asked| match a.answer {
            Said::Always => true,
            Said::Once => chat.is_some() && a.chat.as_deref() == chat,
            Said::No | Said::None => false,
        };
        let one = |a: &Asked| Answer {
            term: a.term.clone(),
            means: a.means.clone().filter(|_| holds(a)),
        };
        self.answers.iter().map(one).collect()
    }

    /// Whether this chat had its question already.
    pub fn asked_in(&self, chat: Option<&str>) -> bool {
        chat.is_some() && self.answers.iter().any(|a| a.chat.as_deref() == chat)
    }

    /// Whether a term was ever asked about.
    pub fn knows(&self, term: &str) -> bool {
        self.answers.iter().any(|a| forms(&a.term) == forms(term))
    }
}
