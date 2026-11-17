//! The X16 timing harness (Stage L item L6.2): a simulated person answers the script, and the
//! harness adds up *their* time, not the agent's.
//!
//! The person's time for each step is reading the question, thinking, typing the reply, and
//! waiting for the agent to say the next question ([`super::Timing`]). Agent work that doesn't
//! keep the person waiting isn't counted. The steps around the interview that the baseline needs
//! (choosing apps to wire, reading the setup, naming and writing it) are added at the script's own
//! estimates. The real X16 run, with a person and a live agent, is the owner's check.
//!
//! The harness drives the real step machine ([`super::next`]), so a vague answer gets its
//! follow-up here as it would in the app, and the follow-up's time counts.

use std::collections::BTreeMap;

use serde::Serialize;
use sy_source::catalog::Catalog;

use super::{Reply, Script, next, step_seconds};

/// A simulated person: their reply to each question and to its follow-up, and how fast they are.
#[derive(Debug, Clone)]
pub struct Person {
    pub name: String,
    /// Each question's reply, by id. A missing one is a skip.
    pub answers: BTreeMap<String, String>,
    /// The reply to a question's follow-up, by id; a short default when none is given.
    pub follow_ups: BTreeMap<String, String>,
    /// Their speed against the script's: 1.0 as modelled, 0.7 slower (every step takes 1/0.7).
    pub speed: f64,
}

/// One timed step.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Timed {
    pub step: String,
    pub follow_up: bool,
    pub seconds: f64,
}

/// What the harness found for one person.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Estimate {
    pub person: String,
    pub steps: Vec<Timed>,
    pub follow_ups: u32,
    /// The interview alone.
    pub interview_seconds: f64,
    /// The interview plus the steps around it: the baseline reached.
    pub total_seconds: f64,
    pub budget_seconds: f64,
    pub within: bool,
}

/// What a person types for a follow-up the simulation has no reply for.
const DEFAULT_FOLLOW_UP: &str = "Mostly the first one, day to day.";

/// Runs one simulated person through the script.
pub fn simulate(script: &Script, catalog: &Catalog, p: &Person) -> Estimate {
    let t = &script.timing;
    let speed = if p.speed > 0.0 { p.speed } else { 1.0 };
    let mut replies: Vec<Reply> = Vec::new();
    let mut steps = Vec::new();
    // Each step is asked once; a guard keeps a broken script from looping.
    for _ in 0..(script.questions.len() * 2 + 2) {
        let step = next(script, catalog, &replies);
        let Some(q) = step.question.clone() else {
            break;
        };
        let text = if step.follow_up {
            p.follow_ups
                .get(&q)
                .cloned()
                .unwrap_or_else(|| DEFAULT_FOLLOW_UP.to_owned())
        } else {
            p.answers
                .get(&q)
                .cloned()
                .unwrap_or_else(|| "skip".to_owned())
        };
        let seconds = step_seconds(t, &step.text, text.chars().count()) / speed;
        steps.push(Timed {
            step: q.clone(),
            follow_up: step.follow_up,
            seconds,
        });
        replies.push(Reply {
            question: q,
            follow_up: step.follow_up,
            text,
        });
    }
    let interview: f64 = steps.iter().map(|s| s.seconds).sum();
    let around: f64 = t.around.iter().map(|a| a.seconds / speed).sum();
    for a in &t.around {
        steps.push(Timed {
            step: a.step.clone(),
            follow_up: false,
            seconds: a.seconds / speed,
        });
    }
    let budget = script.budget_minutes as f64 * 60.0;
    let total = interview + around;
    Estimate {
        person: p.name.clone(),
        follow_ups: replies.iter().filter(|r| r.follow_up).count() as u32,
        steps,
        interview_seconds: interview,
        total_seconds: total,
        budget_seconds: budget,
        within: total <= budget,
    }
}

fn person(name: &str, speed: f64, answers: &[(&str, &str)], follow: &[(&str, &str)]) -> Person {
    Person {
        name: name.to_owned(),
        answers: answers
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        follow_ups: follow
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        speed,
    }
}

/// The simulated people X16's estimate is made from: a brief one, a typical one (J1's designer),
/// and a slow, wordy one whose vague answers draw every follow-up the script allows.
pub fn people() -> Vec<Person> {
    vec![
        person(
            "brief",
            1.0,
            &[
                ("use", "Email and planning"),
                ("apps", "ChatGPT"),
                ("ship", "Office manager, I send documents"),
                ("filing", "By project"),
                ("remember", "Keep answers short please"),
                ("never", "Send email or pay"),
                ("research", "skip"),
            ],
            &[("use", "Email mostly")],
        ),
        person(
            "typical",
            1.0,
            &[
                (
                    "use",
                    "Design system work in Figma, some coding, and lots of planning notes.",
                ),
                (
                    "apps",
                    "Claude Code and Cursor, sometimes ChatGPT in the browser.",
                ),
                (
                    "ship",
                    "Design lead. I ship small changes; engineers review my pull requests.",
                ),
                ("filing", "By project, with one inbox for loose notes."),
                (
                    "remember",
                    "Plain and direct. Tell me why when you make a decision.",
                ),
                (
                    "never",
                    "Never send email, delete files or push to main without asking.",
                ),
                (
                    "research",
                    "https://example.com/portfolio and https://example.org/talks",
                ),
            ],
            &[("use", "Design system work takes most of it.")],
        ),
        person(
            "slow and wordy",
            0.7,
            &[
                ("use", "Stuff"),
                (
                    "apps",
                    "The usual ones I suppose, whatever came with my laptop and the one my friend set up",
                ),
                ("ship", "Things"),
                (
                    "filing",
                    "Hmm, I'm honestly not sure, I have folders everywhere and I lose track of them all the time",
                ),
                (
                    "remember",
                    "That I prefer a friendly tone and that I'm often in a hurry between meetings, so be brief",
                ),
                ("never", "Anything that costs money"),
                ("research", "skip"),
            ],
            &[
                (
                    "use",
                    "Writing a weekly newsletter and answering customer email for my small shop",
                ),
                ("apps", "ChatGPT mostly"),
                (
                    "ship",
                    "I run the shop myself, and nobody reviews what I send out",
                ),
            ],
        ),
    ]
}

/// Every simulated person's estimate.
pub fn estimate(script: &Script, catalog: &Catalog) -> Vec<Estimate> {
    people()
        .iter()
        .map(|p| simulate(script, catalog, p))
        .collect()
}

/// The estimates as a plain table, minutes and seconds.
pub fn report(estimates: &[Estimate]) -> String {
    let mmss = |s: f64| {
        format!(
            "{}:{:02}",
            (s / 60.0) as u64,
            (s % 60.0).round() as u64 % 60
        )
    };
    let mut out =
        String::from("person | follow-ups | interview | to the baseline | budget | within\n");
    for e in estimates {
        out.push_str(&format!(
            "{} | {} | {} | {} | {} | {}\n",
            e.person,
            e.follow_ups,
            mmss(e.interview_seconds),
            mmss(e.total_seconds),
            mmss(e.budget_seconds),
            if e.within { "yes" } else { "no" }
        ));
    }
    out
}
