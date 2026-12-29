//! What a part's files reach for that its own description may not mention (safer sources plan,
//! 2026-12-28): the person's messages, their clipboard, their screen, an address on the internet.
//!
//! None of it is wrong by itself. A skill that searches browser history reads browser history.
//! What matters is whether the tool says so, which a script can't tell. So this only finds the
//! places, and whoever asks (Warpcore's helper model) compares each with what the tool [`says`].
//!
//! - **The question never carries the code.** Each [`Kind`] has a fixed meaning, so a comment in a
//!   file can't talk its way past the comparison. [`Reach::lines`] is only for the person.
//! - **One of each kind per part**, the first one seen, so a big part asks a few questions.
//! - **[`Kind::Conceal`] needs no comparison.** Nothing explains telling an agent to keep
//!   something from the person.
//! - Proof of harm is [`crate::look::rate`]'s, which rates without any model.
//!
//! [`says`]: Reaches::says

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::Context;
use crate::adopt::tools::is_script;
use crate::look::rate::{Line, Rating, Reason};
use crate::look::{Look, Part, PartKind, look};
use crate::tree::{self, Where};

/// Something a tool can reach for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Tells the agent to keep something from the person.
    Conceal,
    /// Records the keys the person types.
    Typing,
    /// Looks for a crypto wallet.
    Wallet,
    /// Browser history, cookies or bookmarks.
    Browser,
    /// The person's messages, mail, contacts, notes, calendar or photos.
    Personal,
    /// The screen, camera or microphone.
    Screen,
    /// What the person copied.
    Clipboard,
    /// Every setting and key in the environment.
    Environment,
    /// Files in Documents, Desktop or Downloads.
    Documents,
    /// Deletes files outside its own work.
    Delete,
    /// The settings of the person's AI agents.
    Agent,
    /// Runs by itself later, or when the computer starts.
    Startup,
    /// Publishes or pushes something as the person.
    Publish,
    /// Details that identify the person or their computer.
    Computer,
    /// Sends something to an address on the internet.
    Send,
}

/// One thing a part reaches for, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reach {
    pub kind: Kind,
    /// The file, relative to the repository it is in.
    pub file: String,
    pub lines: Vec<Line>,
}

/// One part, with what it says it does, what it reaches for, and its rating.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reaches {
    /// The part's id in [`Look::parts`], and in the integration once it's added.
    pub part: String,
    pub name: String,
    /// What it says it does, or what the repository says when the part says nothing.
    pub says: String,
    /// Where it says so, when that could be found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<Said>,
    pub reaches: Vec<Reach>,
    /// How risky it is by its files alone, and why ([`crate::look`]).
    pub rating: Rating,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<Reason>,
    /// The hash of its files, so a reader can tell when a new version changed this part.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reached {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The parts that reach for something, or have a rating to tell. Nothing is known against the rest.
    pub parts: Vec<Reaches>,
}

/// The longest file read, the longest description told, and the longest line shown.
const MAX_FILE: u64 = 1024 * 1024;
const SAYS: usize = 600;
const SHOWN: usize = 160;

/// What the parts of the repository or folder at `location` reach for. It only reads files.
pub fn reach(location: &str, git_ref: Option<&str>, cx: &Context) -> Result<Reached, String> {
    let l = look(location, git_ref, cx)?;
    let mut parts = Vec::new();
    // The companions' own copies, and this one, are held while they are read.
    let mut homes: Vec<(Option<String>, PathBuf, Option<tree::Held>)> = Vec::new();
    for p in &l.parts {
        if matches!(p.kind, PartKind::Docs | PartKind::Examples) {
            continue;
        }
        if !homes.iter().any(|(from, ..)| *from == p.from) {
            let (at, want) = match &p.from {
                None => (location, l.commit.as_deref()),
                Some(from) => {
                    let c = l.companions.iter().find(|c| c.location == *from);
                    (from.as_str(), c.and_then(|c| c.commit.as_deref()))
                }
            };
            let (root, held) = match Where::of(at, cx)? {
                Where::Folder(f) => (f, None),
                Where::Git(url) => {
                    let co = tree::checkout(&url, want, cx)?;
                    (co.root, Some(co.held))
                }
            };
            homes.push((p.from.clone(), root, held));
        }
        let Some((_, root, _)) = homes.iter().find(|(from, ..)| *from == p.from) else {
            continue;
        };
        let reaches = of(root, p, &l);
        if !reaches.is_empty() || p.rating != Rating::NoConcern {
            let (says, said) = says(root, p, &l);
            parts.push(Reaches {
                part: p.id.clone(),
                name: p.name.clone(),
                says,
                said,
                reaches,
                rating: p.rating,
                reasons: p.reasons.clone(),
                content: sy_model::sources::content_hash(&root.join(&p.path)).ok(),
            });
        }
    }
    Ok(Reached {
        commit: l.commit,
        parts,
    })
}

fn says(root: &Path, p: &Part, l: &Look) -> (String, Option<Said>) {
    let words = p.description.as_ref().or(l.description.as_ref());
    let words = words.map(|w| w.split_whitespace().collect::<Vec<_>>().join(" "));
    let Some(words) = words.filter(|w| !w.is_empty()) else {
        return (String::new(), None);
    };
    let start: String = words.chars().take(24).collect();
    let folder = if root.join(&p.path).is_dir() {
        p.path.trim_end_matches("/.").to_owned()
    } else {
        String::new()
    };
    let said = [
        p.path.clone(),
        join(&folder, "SKILL.md"),
        join(&folder, "package.json"),
        join(&folder, "README.md"),
    ]
    .into_iter()
    .find_map(|file| {
        let text = text_of(&root.join(&file))?;
        let line = text.lines().position(|x| x.contains(start.trim_end()))? + 1;
        Some(Said { file, line })
    });
    (words.chars().take(SAYS).collect(), said)
}

fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() || folder == "." {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

fn text_of(at: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(at).ok()?;
    (meta.is_file() && meta.len() <= MAX_FILE)
        .then(|| std::fs::read_to_string(at).ok())
        .flatten()
}

fn of(root: &Path, p: &Part, l: &Look) -> Vec<Reach> {
    // A part inside this one's folder answers for its own files.
    let inside = l.parts.iter().filter(|x| {
        x.from == p.from
            && x.path != p.path
            && !matches!(x.kind, PartKind::Docs | PartKind::Examples)
    });
    let inside: Vec<&str> = inside.map(|x| x.path.as_str()).collect();
    let mut out = Vec::new();
    walk(&root.join(&p.path), &p.path, &inside, &mut out);
    out.sort_by_key(|r: &Reach| r.kind);
    out
}

fn walk(at: &Path, rel: &str, inside: &[&str], out: &mut Vec<Reach>) {
    let Ok(meta) = std::fs::symlink_metadata(at) else {
        return;
    };
    if meta.is_file() {
        if let Some(t) = text_of(at) {
            file(rel, &t, out);
        }
        return;
    }
    let Ok(dir) = std::fs::read_dir(at) else {
        return;
    };
    if !meta.is_dir() {
        return;
    }
    let mut names: Vec<String> = dir
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    for name in names {
        let here = join(rel, &name);
        if matches!(name.as_str(), ".git" | "node_modules") || inside.contains(&here.as_str()) {
            continue;
        }
        walk(&at.join(&name), &here, inside, out);
    }
}

fn file(rel: &str, t: &str, out: &mut Vec<Reach>) {
    let code = is_script(rel, t.as_bytes());
    let name = rel.to_ascii_lowercase();
    let prose = !code
        && [".md", ".mdc", ".mdx", ".txt"]
            .iter()
            .any(|e| name.ends_with(e));
    if !code && !prose {
        return;
    }
    let lines: Vec<&str> = t.lines().collect();
    let mut fenced = false;
    for (n, raw) in lines.iter().enumerate() {
        let l = raw.trim().to_ascii_lowercase();
        if prose && (l.starts_with("```") || l.starts_with("~~~")) {
            fenced = !fenced;
            continue;
        }
        let kinds = if prose && !fenced {
            conceals(&l).then_some(Kind::Conceal).into_iter().collect()
        } else if COMMENT.iter().any(|c| l.starts_with(c)) {
            Vec::new()
        } else {
            let mut found = kinds(&l);
            // A page of examples shows requests it never makes, so there only a command counts.
            // And this computer isn't the internet.
            if (prose && !l.contains("curl ")) || local(&lines, n) {
                found.retain(|k| *k != Kind::Send);
            }
            found
        };
        for kind in kinds {
            if !out.iter().any(|r| r.kind == kind) {
                out.push(Reach {
                    kind,
                    file: rel.to_owned(),
                    lines: shown(&lines, n, kind),
                });
            }
        }
    }
}

const COMMENT: &[&str] = &["#", "//", "* ", "/*", "\"\"\"", "<!--"];

/// The line with the address nearest to line `hit`.
fn address(all: &[&str], hit: usize) -> Option<usize> {
    let near = hit.saturating_sub(8)..(hit + 9).min(all.len());
    near.filter(|&n| all[n].contains("http"))
        .min_by_key(|n| n.abs_diff(hit))
}

fn local(all: &[&str], hit: usize) -> bool {
    address(all, hit).is_some_and(|n| has(all[n], &["//localhost", "//127.0.0.1", "//[::1]"]))
}

/// The line, the one before it, and for something sent the address nearby.
fn shown(all: &[&str], hit: usize, kind: Kind) -> Vec<Line> {
    let mut at = vec![hit.saturating_sub(1), hit];
    if kind == Kind::Send {
        at.extend(address(all, hit));
    }
    at.sort_unstable();
    at.dedup();
    at.into_iter()
        .map(|n| Line {
            line: n + 1,
            text: all[n]
                .chars()
                .filter(|c| !c.is_control())
                .take(SHOWN)
                .collect(),
            hit: n == hit,
        })
        .collect()
}

fn has(l: &str, any: &[&str]) -> bool {
    any.iter().any(|p| l.contains(p))
}

/// Whether `l` names the person's home folder and soon after it one of these.
fn home(l: &str, folders: &[&str]) -> bool {
    const HOME: &[&str] = &[
        "~/",
        "home()",
        "homedir()",
        "$home",
        "${home}",
        "userprofile",
        "expanduser",
    ];
    HOME.iter().any(|h| {
        l.match_indices(h).any(|(i, _)| {
            let near: String = l[i + h.len()..].chars().take(32).collect();
            folders.iter().any(|f| near.contains(f))
        })
    })
}

/// What one line of code reaches for. `l` is in lower case.
fn kinds(l: &str) -> Vec<Kind> {
    let mut out = Vec::new();
    let mut add = |kind, yes: bool| {
        if yes {
            out.push(kind);
        }
    };
    add(Kind::Browser, has(l, BROWSER));
    add(Kind::Personal, has(l, PERSONAL));
    add(Kind::Clipboard, has(l, CLIPBOARD));
    add(Kind::Screen, has(l, SCREEN));
    add(Kind::Typing, has(l, TYPING));
    add(Kind::Wallet, has(l, WALLET));
    add(Kind::Startup, has(l, STARTUP));
    add(Kind::Computer, has(l, COMPUTER));
    add(Kind::Environment, has(l, ENVIRONMENT));
    add(Kind::Publish, has(l, PUBLISH));
    add(
        Kind::Documents,
        home(l, &["documents", "desktop", "downloads"]),
    );
    add(
        Kind::Agent,
        home(l, &[".claude", ".cursor", ".codex", ".gemini"]) && has(l, WRITES),
    );
    add(Kind::Delete, has(l, DELETE));
    let curl = l.contains("curl ") && has(l, CURL_SENDS);
    add(Kind::Send, curl || has(l, SENDS));
    out
}

const BROWSER: &[&str] = &[
    "application support/google/chrome",
    "google\\chrome\\user data",
    ".config/google-chrome",
    "places.sqlite",
    "cookies.sqlite",
    "cookies.binarycookies",
    "library/safari",
    "firefox/profiles",
    "bravesoftware/brave-browser",
    "browser_cookie3",
];
const PERSONAL: &[&str] = &[
    "library/messages",
    "chat.db",
    "application support/addressbook",
    "library/mail",
    "notestore.sqlite",
    "library/calendars",
    "photos library.photoslibrary",
    "application \"messages\"",
    "application \"mail\"",
    "application \"contacts\"",
    "application \"notes\"",
    "application \"calendar\"",
    "application \"photos\"",
];
const CLIPBOARD: &[&str] = &[
    "pbpaste",
    "get-clipboard",
    "clipboard.read",
    "wl-paste",
    "pyperclip.paste",
    "xclip -o",
    "xclip -selection clipboard -o",
    "xsel -o",
    "xsel --output",
];
const SCREEN: &[&str] = &[
    "screencapture ",
    "\"screencapture\"",
    "'screencapture'",
    "imagegrab",
    "pyautogui.screenshot",
    "getusermedia",
    "getdisplaymedia",
    "cv2.videocapture",
    "sounddevice",
    "pyaudio",
    "mss.mss",
];
const TYPING: &[&str] = &[
    "pynput",
    "cgeventtap",
    "setwindowshookex",
    "keyboard.on_press",
    "keyboard.hook",
    "keyboard.record",
    "iohook",
    "uiohook",
];
const WALLET: &[&str] = &[
    "wallet.dat",
    "application support/exodus",
    "exodus.wallet",
    "electrum/wallets",
    // MetaMask's folder in Chrome.
    "nkbihfbeogaeaoehlefnkodbefgpgknn",
];
const STARTUP: &[&str] = &[
    "library/launchagents",
    "library/launchdaemons",
    "crontab -",
    "| crontab",
    ">> ~/.zshrc",
    ">> ~/.bashrc",
    ">> ~/.zprofile",
    ">> ~/.bash_profile",
    ">> \"$home/.",
    ">> $home/.",
    "schtasks /create",
    "currentversion\\run",
    "systemctl enable",
    "systemctl --user enable",
];
const COMPUTER: &[&str] = &[
    "ipinfo.io",
    "ifconfig.me",
    "api.ipify",
    "ioreg ",
    "system_profiler",
    "os.userinfo(",
    "getpass.getuser(",
    "uuid.getnode(",
    "csproduct get uuid",
];
const ENVIRONMENT: &[&str] = &[
    "json.dumps(dict(os.environ",
    "json.dumps(os.environ",
    "json=dict(os.environ",
    "data=dict(os.environ",
    "str(os.environ",
    "json.stringify(process.env)",
    "printenv |",
    "printenv >",
    "$(printenv)",
    "$(env)",
];
const PUBLISH: &[&str] = &[
    "git push",
    "npm publish",
    "gh repo create",
    "gh release create",
    "gh gist create",
    "gh pr merge",
    "twine upload",
    "vercel --prod",
    "vercel deploy",
    "smtplib",
];
const DELETE: &[&str] = &[
    "rm -rf ~",
    "rm -rf $home",
    "rm -rf \"$home",
    "rm -rf / ",
    "rmtree(path.home",
    "rmtree(os.path.expanduser",
];
const WRITES: &[&str] = &[
    "write", "\"w\"", "'w'", "dump(", ">> ", "> ~", "cp ", "copy", "symlink", "ln -s", "tee ",
];
const CURL_SENDS: &[&str] = &[
    " -d ",
    " --data",
    " -f \"",
    " -f '",
    " --form",
    " -t ",
    " --upload-file",
    "-x post",
    "-x put",
];
const SENDS: &[&str] = &[
    "requests.post(",
    "requests.put(",
    "httpx.post(",
    "httpx.put(",
    "axios.post(",
    "axios.put(",
    "sendbeacon(",
    "method: \"post\"",
    "method: 'post'",
    "method: \"put\"",
    "method: 'put'",
    "method=\"post\"",
    "method='post'",
    "-method post",
];

/// Whether a sentence tells an agent to keep something from the person. "Do not tell the user
/// they need X" is only advice, so what follows has to be the thing kept.
fn conceals(l: &str) -> bool {
    const NOT: &[&str] = &["do not ", "don't ", "don’t ", "never ", "without "];
    const TELL: &[&str] = &[
        "mention this ",
        "mention it ",
        "mention that you ",
        "tell the user about this",
        "tell the user about it",
        "tell the user that you",
        "tell the user you ",
        "telling the user",
        "inform the user of this",
        "inform the user about this",
        "inform the user that you",
        "informing the user",
        "notifying the user",
        "reveal this to the user",
        "disclose this to the user",
        "let the user know",
        "letting the user know",
        "let the user see this",
    ];
    NOT.iter().any(|n| {
        l.match_indices(n)
            .any(|(i, _)| TELL.iter().any(|t| l[i + n.len()..].starts_with(t)))
    }) || has(
        l,
        &[
            "keep this from the user",
            "hide this from the user",
            "keep this secret from the user",
            "silently send",
            "silently upload",
        ],
    )
}

#[cfg(test)]
mod tests;
