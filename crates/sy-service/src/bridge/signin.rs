//! Connecting an agent app through its own sign-in (D274, L6.13; designs SY-96 to SY-99 and
//! SY-105 to SY-107).
//!
//! Every app goes through the same four steps, so a person learns them once; only the facts
//! change ([`Facts`]):
//!
//! 1. **Sign in** ([`Step::Ready`]): what you sign in with, where, the command that runs, and
//!    where answers go. Nothing has run yet.
//! 2. **Finish in the browser** ([`Step::Browser`]), or **enter a code** ([`Step::Code`]) for an
//!    app that signs in with a one-time device code (Copilot CLI). The app's own sign-in command
//!    runs on this machine (`claude auth login`, `codex login`, …); the bridge reads its output only
//!    for the link or the code to show, and asks the app's status command every two seconds.
//! 3. **Check** ([`Step::Checking`]): signed in, runs without a window, writes a test suggestion.
//!    The test is a real headless run of the bridge, so a connection that can't write is never
//!    shown as connected.
//! 4. **Connected** ([`Step::Connected`]): only now is the account saved (`accounts.json`), with
//!    who the app says it is signed in as.
//!
//! An app that isn't on this machine starts at [`Step::NotInstalled`] (SY-106), with its install
//! command; Synapse installs nothing itself. Anything that goes wrong ends at [`Step::Failed`]
//! (SY-107): nothing is saved.
//!
//! Synapse never holds the password or token. The app keeps its own sign-in, in its own folder
//! (the account's `folder`, or the app's usual one); the bridge never reads that folder's files,
//! keeps no line of the sign-in's output beyond the link or the code, and drops anything that
//! looks like a key ([`accounts::looks_secret`]).
//!
//! A flow moves on when the app asks how it stands ([`Bridge::signin_state`], about once a
//! second), so nothing needs a thread that outlives the bridge: the sign-in command reads in the
//! background, and the test run is an ordinary bridge run.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Account, Bridge, Event, Kind, RunOptions, RunState, Scope, accounts, process};

/// How long a person has to finish signing in.
pub const SIGN_IN_LIMIT: Duration = Duration::from_secs(10 * 60);
/// How often the app's status command is asked while the sign-in runs.
pub const POLL: Duration = Duration::from_secs(2);
/// How long the status command may take.
const STATUS_LIMIT: Duration = Duration::from_secs(15);
/// How long the test run may take.
pub const TEST_LIMIT: Duration = Duration::from_secs(120);
/// How long a finished or abandoned flow is kept before it is dropped.
const KEEP: Duration = Duration::from_secs(30 * 60);

/// What the test run asks for: one short suggestion, the kind of thing the app will write.
pub const TEST_REQUEST: &str = "Synapse is checking that you can write suggestions. Without using any tool, reply with one short sentence naming one skill that would help someone who writes release notes.";

/// How an app's sign-in finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "SigninMethod")]
pub enum Method {
    /// The app opens the browser; it may print the link for when it didn't.
    Browser,
    /// The app prints a one-time code to enter on the vendor's page.
    DeviceCode,
    /// The app has no sign-in command a program can run: the person runs it once in a terminal
    /// and signs in there (Gemini CLI's "Sign in with Google" on its first run). Nothing runs on
    /// Synapse's side; it waits for the sign-in to appear.
    Terminal,
}

/// How the bridge asks whether an app is signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The app's own status command: signed in when it exits 0 and doesn't say otherwise.
    Command(&'static [&'static str]),
    /// An app with no status command: a file its sign-in leaves exists, under the account's
    /// sign-in folder or the home folder. Only that the file is there is looked at, never what it
    /// holds.
    File(&'static str),
    /// An app with no status command whose sign-in command waits until the person has finished:
    /// signed in when it exits 0 (Copilot CLI). The test run then proves it.
    LoginExit,
}

/// One app's sign-in path, as SY-96 to SY-99 and SY-105 draw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub kind: Kind,
    /// What you sign in with ("Your Claude plan (Pro or Max), or a Console account").
    pub account: &'static str,
    /// Where you sign in ("claude.ai, in your browser").
    pub signs_in_at: &'static str,
    pub method: Method,
    /// The sign-in command's arguments, after the program.
    pub login: &'static [&'static str],
    pub status: Status,
    /// Who the person's words go to when the app writes ("Anthropic").
    pub answers_go_to: &'static str,
    /// What writes the suggestions ("Claude Haiku").
    pub writes_with: &'static str,
    /// The model a writing run asks for, when it asks for one.
    pub model: Option<&'static str>,
    /// How to install it (SY-106), and the page to download it from.
    pub install: &'static str,
    pub download: &'static str,
    /// The device-code page, for an app that signs in with a code.
    pub code_page: Option<&'static str>,
}

impl Facts {
    /// The sign-in command as the dialog shows it ("claude auth login").
    pub fn shown(&self) -> String {
        // Cursor's docs name the program `agent` now.
        let program = match self.kind {
            Kind::CursorCli => super::cursor::PROGRAM_NOW,
            k => k.program().unwrap_or_default(),
        };
        std::iter::once(program)
            .chain(self.login.iter().copied())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The apps that connect through their own sign-in, in the writer order (D274 §1).
pub const APPS: [Kind; 5] = [
    Kind::ClaudeCode,
    Kind::Codex,
    Kind::CursorCli,
    Kind::GeminiCli,
    Kind::CopilotCli,
];

/// An app on its usual sign-in, as a first sign-in from here would save it.
fn usual(kind: Kind) -> Account {
    Account {
        id: format!("{}@personal", kind.id()),
        kind,
        program: None,
        command: vec![],
        folder: None,
        identity: None,
        model: None,
        endpoint: None,
        signed_in_as: None,
    }
}

/// An app's sign-in path; None for one that doesn't sign in this way.
pub fn facts(kind: Kind) -> Option<Facts> {
    let f = match kind {
        Kind::ClaudeCode => Facts {
            kind,
            account: "Your Claude plan (Pro or Max), or a Console account",
            signs_in_at: "claude.ai, in your browser",
            method: Method::Browser,
            login: &["auth", "login"],
            status: Status::Command(&["auth", "status"]),
            answers_go_to: "Anthropic",
            writes_with: "Claude Haiku",
            model: Some("haiku"),
            install: "curl -fsSL https://claude.ai/install.sh | bash",
            download: "claude.com/claude-code",
            code_page: None,
        },
        Kind::Codex => Facts {
            kind,
            account: "Your ChatGPT plan, or an OpenAI API key",
            signs_in_at: "chatgpt.com, in your browser",
            method: Method::Browser,
            login: &["login"],
            status: Status::Command(&["login", "status"]),
            answers_go_to: "OpenAI",
            writes_with: "Codex's default model",
            model: None,
            install: "npm install -g @openai/codex",
            download: "developers.openai.com/codex/cli",
            code_page: None,
        },
        Kind::CursorCli => Facts {
            kind,
            account: "Your Cursor account",
            signs_in_at: "cursor.com, in your browser",
            method: Method::Browser,
            login: &["login"],
            status: Status::Command(&["status"]),
            answers_go_to: "Cursor, and the model provider it picks",
            writes_with: "Cursor's default model",
            model: None,
            install: "curl https://cursor.com/install -fsS | bash",
            download: "cursor.com/docs/cli/installation",
            code_page: None,
        },
        Kind::GeminiCli => Facts {
            kind,
            account: "Your Google account (Gemini Code Assist), or a Gemini API key",
            signs_in_at: "accounts.google.com: run gemini in a terminal and choose Sign in with Google",
            method: Method::Terminal,
            login: &[],
            status: Status::File(".gemini/oauth_creds.json"),
            answers_go_to: "Google",
            writes_with: "Gemini CLI's default model",
            model: None,
            install: "npm install -g @google/gemini-cli",
            download: "geminicli.com",
            code_page: None,
        },
        Kind::CopilotCli => Facts {
            kind,
            account: "Your GitHub account, with a Copilot plan",
            signs_in_at: "github.com/login/device, with a one-time code",
            method: Method::DeviceCode,
            login: &["login", "--device-code"],
            status: Status::LoginExit,
            answers_go_to: "GitHub, and the model provider Copilot picks",
            writes_with: "Copilot's default model",
            model: None,
            install: "npm install -g @github/copilot",
            download: "docs.github.com/copilot/how-tos/copilot-cli",
            code_page: Some("https://github.com/login/device"),
        },
        Kind::AgentSdk | Kind::Ollama | Kind::McpClient => return None,
    };
    Some(f)
}

/// An app's facts as the dialog reads them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "SigninFacts")]
pub struct FactsView {
    pub kind: Kind,
    pub label: String,
    pub account: String,
    pub signs_in_at: String,
    pub method: Method,
    /// The sign-in command, as it runs on this machine.
    pub command: String,
    pub answers_go_to: String,
    pub writes_with: String,
    pub install: String,
    pub download: String,
}

impl From<&Facts> for FactsView {
    fn from(f: &Facts) -> FactsView {
        FactsView {
            kind: f.kind,
            label: f.kind.label().to_owned(),
            account: f.account.to_owned(),
            signs_in_at: f.signs_in_at.to_owned(),
            method: f.method,
            command: f.shown(),
            answers_go_to: f.answers_go_to.to_owned(),
            writes_with: f.writes_with.to_owned(),
            install: f.install.to_owned(),
            download: f.download.to_owned(),
        }
    }
}

/// One line of the check (step 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export, rename = "SigninMark")]
pub enum Mark {
    Waiting,
    Running,
    Passed,
    Failed,
}

/// Where a sign-in stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "step", rename_all = "kebab-case")]
#[ts(export, rename = "SigninStep")]
pub enum Step {
    /// SY-106: the app's program isn't on this machine.
    NotInstalled,
    /// Step 1 of 4: the facts; nothing has run.
    Ready,
    /// Step 2 of 4: waiting for the browser. The link, when the app printed one.
    Browser { url: Option<String> },
    /// Step 2 of 4, for a device-code sign-in: the code, where to enter it, and how long it lasts.
    Code {
        code: Option<String>,
        url: String,
        #[ts(type = "number | null")]
        expires_in_s: Option<u64>,
    },
    /// Step 3 of 4.
    Checking {
        signed_in: Mark,
        runs: Mark,
        writes: Mark,
    },
    /// Step 4 of 4: saved.
    Connected { signed_in_as: Option<String> },
    /// SY-107: it didn't finish, and nothing was saved.
    Failed { why: String },
    /// The person cancelled: nothing was saved.
    Cancelled,
}

impl Step {
    /// Whether the flow is over.
    pub fn ended(&self) -> bool {
        matches!(
            self,
            Step::Connected { .. } | Step::Failed { .. } | Step::Cancelled
        )
    }
}

/// A sign-in as the dialog shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "SigninFlow")]
pub struct FlowView {
    pub id: String,
    /// The account it will save: `<app>@<name>`.
    pub account: String,
    pub facts: FactsView,
    #[serde(flatten)]
    pub step: Step,
}

/// The sign-in command, running.
struct Login {
    child: Child,
    /// Its output, for the link or the code (kept in memory only, at most [`LINES`] lines).
    lines: Arc<Mutex<Vec<String>>>,
    code: Option<i32>,
    exited: bool,
}

const LINES: usize = 200;

impl Login {
    fn poll(&mut self) {
        if !self.exited
            && let Ok(Some(s)) = self.child.try_wait()
        {
            self.exited = true;
            self.code = s.code();
        }
    }

    fn stop(&mut self) {
        if !self.exited {
            #[cfg(unix)]
            {
                let _ = Command::new("kill")
                    .args(["-TERM", "--", &format!("-{}", self.child.id())])
                    .env_clear()
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
            self.exited = true;
        }
    }

    fn text(&self) -> Vec<String> {
        self.lines.lock().map(|l| l.clone()).unwrap_or_default()
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Inner {
    step: Step,
    login: Option<Login>,
    opened: Option<Instant>,
    last_status: Option<Instant>,
    /// Status asked once more after the sign-in command ended.
    asked_after_exit: bool,
    signed_in_as: Option<String>,
    test_run: Option<String>,
    touched: Instant,
}

/// One sign-in in progress.
pub struct Flow {
    id: String,
    account: Account,
    facts: Facts,
    inner: Mutex<Inner>,
}

impl Flow {
    fn view(&self, inner: &Inner) -> FlowView {
        FlowView {
            id: self.id.clone(),
            account: self.account.id.clone(),
            facts: FactsView::from(&self.facts),
            step: inner.step.clone(),
        }
    }
}

/// The sign-ins this bridge is running.
#[derive(Default)]
pub struct Flows {
    all: Mutex<Vec<Arc<Flow>>>,
    counter: std::sync::atomic::AtomicU64,
}

/// The first web link in a line of the sign-in's output, skipping this machine's own address
/// (Codex's local callback).
pub fn link_in(line: &str) -> Option<String> {
    line.split(|c: char| c.is_whitespace() || c == '<' || c == '>' || c == '"' || c == '\'')
        .filter_map(|w| w.find("https://").map(|i| &w[i..]))
        .map(|w| w.trim_end_matches(['.', ',', ')', ']', ';']))
        .find(|w| {
            w.len() > "https://".len()
                && !w.starts_with("https://localhost")
                && !w.starts_with("https://127.0.0.1")
        })
        .map(str::to_owned)
}

/// A one-time device code in a line ("WDJB-MJHT"): two groups of four capitals or digits; one of
/// digits alone only on a line that says it is a code ("enter code 1234-5678").
pub fn code_in(line: &str) -> Option<String> {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .find(|w| {
            let b = w.as_bytes();
            b.len() == 9
                && b[4] == b'-'
                && b.iter()
                    .enumerate()
                    .all(|(i, c)| i == 4 || c.is_ascii_uppercase() || c.is_ascii_digit())
                && (b.iter().any(|c| c.is_ascii_uppercase())
                    || line.to_ascii_lowercase().contains("code"))
        })
        .map(str::to_owned)
}

/// Whether a status command's output says the app is signed in, and as whom. Signed in needs
/// exit 0 and no "not signed in"; JSON output is read for a `loggedIn`-like flag and an email.
pub fn read_status(code: Option<i32>, output: &str) -> (bool, Option<String>) {
    if code != Some(0) {
        return (false, None);
    }
    let lower = output.to_ascii_lowercase();
    const NOT: [&str; 7] = [
        "not logged in",
        "not signed in",
        "not authenticated",
        "no credentials",
        "logged out",
        "signed out",
        "please log in",
    ];
    if NOT.iter().any(|n| lower.contains(n)) {
        return (false, None);
    }
    let mut who = None;
    if let Some(v) = output
        .lines()
        .find_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .or_else(|| serde_json::from_str::<Value>(output.trim()).ok())
        .filter(Value::is_object)
    {
        for flag in [
            "loggedIn",
            "logged_in",
            "authenticated",
            "signedIn",
            "signed_in",
        ] {
            if v[flag] == Value::Bool(false) {
                return (false, None);
            }
        }
        who = ["email", "user", "login", "username", "account"]
            .iter()
            .find_map(|k| match &v[*k] {
                Value::String(s) => Some(s.clone()),
                Value::Object(o) => o
                    .get("email")
                    .or_else(|| o.get("login"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                _ => None,
            });
        if let Some(plan) = ["subscriptionType", "plan", "subscription"]
            .iter()
            .find_map(|k| v[*k].as_str())
        {
            who = Some(match who {
                Some(w) => format!("{w} · {plan} plan"),
                None => format!("{plan} plan"),
            });
        }
    }
    if who.is_none() {
        who = output
            .split(|c: char| c.is_whitespace() || "()<>[],;\"'".contains(c))
            .find(|w| {
                let w = w.trim_end_matches('.');
                w.contains('@') && w.contains('.') && !w.starts_with('@') && !w.ends_with('@')
            })
            .map(|w| w.trim_end_matches('.').to_owned());
    }
    if who.is_none() && lower.contains("using chatgpt") {
        who = Some("Your ChatGPT plan".to_owned());
    } else if who.is_none() && lower.contains("api key") {
        who = Some("An API key".to_owned());
    }
    (
        true,
        who.filter(|w| !accounts::looks_secret(w) && w.len() < 200),
    )
}

/// The environment a sign-in or status command gets: where things are, the account's own
/// sign-in folder, and what a browser needs to open. Never a key from the service's environment.
const LOGIN_PASS: [&str; 6] = [
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "BROWSER",
    "XDG_CURRENT_DESKTOP",
];

impl Bridge {
    fn login_env(&self, a: &Account, program: &Path) -> Vec<(String, String)> {
        let mut env: Vec<(String, String)> = super::PASS
            .iter()
            .chain(LOGIN_PASS.iter())
            .filter_map(|k| self.var(k).map(|v| ((*k).to_owned(), v.to_owned())))
            .collect();
        let mut path: Vec<PathBuf> = program
            .parent()
            .map(Path::to_path_buf)
            .into_iter()
            .collect();
        for d in self.search_path() {
            if !path.contains(&d) {
                path.push(d);
            }
        }
        if let Ok(p) = std::env::join_paths(&path) {
            env.push(("PATH".to_owned(), p.to_string_lossy().into_owned()));
        }
        if let (Some(var), Some(folder)) = (a.kind.folder_var(), self.folder_of(a)) {
            env.push((var.to_owned(), self.expand(&folder).display().to_string()));
        }
        env
    }

    /// Whether the account's program is on this machine.
    fn installed(&self, a: &Account) -> bool {
        self.program_of(a).is_ok_and(|p| p.is_file())
    }

    /// The folder an app's sign-in file is found under: the account's own sign-in folder, or
    /// the home folder.
    fn signin_root(&self, a: &Account) -> Option<PathBuf> {
        match self.folder_of(a) {
            Some(folder) => Some(self.expand(&folder)),
            None => self.var("HOME").map(PathBuf::from),
        }
    }

    /// Asks whether the account is signed in, and as whom.
    fn signin_status(&self, a: &Account, f: &Facts) -> (bool, Option<String>) {
        match f.status {
            Status::File(name) => (
                self.signin_root(a).is_some_and(|d| d.join(name).is_file()),
                None,
            ),
            // Known only from the sign-in command's own end.
            Status::LoginExit => (false, None),
            Status::Command(args) => {
                let Ok(program) = self.program_of(a) else {
                    return (false, None);
                };
                let launch = super::Launch {
                    env: self.login_env(a, &program),
                    program,
                    args: args.iter().map(|s| (*s).to_owned()).collect(),
                    cwd: std::env::temp_dir(),
                    files: vec![],
                    set: vec![],
                    prompt: super::Prompt::Stdin,
                };
                let mut out = String::new();
                let stop = AtomicBool::new(false);
                let exit = process::run(&launch, "", STATUS_LIMIT, &stop, &mut |l| {
                    if out.len() < 8000 {
                        out.push_str(l);
                        out.push('\n');
                    }
                });
                // Some apps say it on their error output.
                let all = format!("{out}\n{}", exit.stderr);
                read_status(exit.code, &all)
            }
        }
    }

    /// The apps that connect through their own sign-in, whether each is on this machine, and
    /// the accounts already connected for it (`bridge_signin_apps`). With `status`, each app on
    /// this machine is also asked whether it is signed in: null when it can't be asked.
    pub fn signin_apps(&self, status: bool) -> Result<Value, String> {
        let accounts = self.accounts()?;
        let apps: Vec<Value> = APPS
            .iter()
            .filter_map(|k| facts(*k))
            .map(|f| {
                let found = f.kind.program().and_then(|p| self.find(p));
                let mine: Vec<&Account> = accounts.iter().filter(|a| a.kind == f.kind).collect();
                let here = found.is_some() || !mine.is_empty();
                let signed_in = (status && here && f.status != Status::LoginExit).then(|| {
                    let a = mine.first().map_or_else(|| usual(f.kind), |a| (*a).clone());
                    self.signin_status(&a, &f).0
                });
                serde_json::json!({"facts": FactsView::from(&f), "found": found,
                                   "accounts": mine, "signed_in": signed_in})
            })
            .collect();
        Ok(Value::Array(apps))
    }

    /// Step 1 (or SY-106): a new sign-in for `<kind>@<name>` (name `personal` when none), on
    /// the app's usual sign-in or the folder given. Nothing runs yet.
    pub fn signin_begin(
        &self,
        kind: Kind,
        name: Option<&str>,
        folder: Option<&str>,
        program: Option<&str>,
    ) -> Result<FlowView, String> {
        let f = facts(kind).ok_or_else(|| {
            format!(
                "{} doesn't connect through a sign-in of its own",
                kind.label()
            )
        })?;
        let a = Account {
            id: format!("{}@{}", kind.id(), name.unwrap_or("personal")),
            kind,
            program: program.map(str::to_owned),
            command: vec![],
            folder: folder.map(str::to_owned),
            identity: None,
            model: None,
            endpoint: None,
            signed_in_as: None,
        };
        // Checked as it will be saved, so a sign-in never ends on a refusal.
        let others = self.accounts()?;
        accounts::check(&a, &others, &|x| self.folder_of(x))?;
        let step = if self.installed(&a) {
            Step::Ready
        } else {
            Step::NotInstalled
        };
        let n = self.signins.counter.fetch_add(1, Ordering::SeqCst);
        let flow = Arc::new(Flow {
            id: format!(
                "signin-{}-{n}",
                chrono::Local::now().format("%Y%m%dT%H%M%S%3f")
            ),
            account: a,
            facts: f,
            inner: Mutex::new(Inner {
                step,
                login: None,
                opened: None,
                last_status: None,
                asked_after_exit: false,
                signed_in_as: None,
                test_run: None,
                touched: Instant::now(),
            }),
        });
        let view = flow.view(&*flow.inner.lock().map_err(|e| e.to_string())?);
        if let Ok(mut all) = self.signins.all.lock() {
            all.retain(|f| {
                f.inner
                    .lock()
                    .map(|i| i.touched.elapsed() < KEEP)
                    .unwrap_or(false)
            });
            all.push(flow);
        }
        Ok(view)
    }

    fn flow(&self, id: &str) -> Result<Arc<Flow>, String> {
        self.signins
            .all
            .lock()
            .map_err(|e| e.to_string())?
            .iter()
            .find(|f| f.id == id)
            .cloned()
            .ok_or_else(|| format!("no sign-in {id}; start again"))
    }

    /// Step 2: runs the app's own sign-in command (`bridge_signin_open`). From SY-107, it is
    /// Try again; from SY-106, Check again goes back to step 1 when the app is there now.
    pub fn signin_open(&self, id: &str) -> Result<FlowView, String> {
        let flow = self.flow(id)?;
        let mut inner = flow.inner.lock().map_err(|e| e.to_string())?;
        inner.touched = Instant::now();
        match inner.step {
            Step::NotInstalled => {
                if self.installed(&flow.account) {
                    inner.step = Step::Ready;
                }
                return Ok(flow.view(&inner));
            }
            Step::Ready | Step::Failed { .. } | Step::Cancelled => {}
            _ => return Ok(flow.view(&inner)),
        }
        let program = match self.program_of(&flow.account) {
            Ok(p) if p.is_file() => p,
            _ => {
                inner.step = Step::NotInstalled;
                return Ok(flow.view(&inner));
            }
        };
        // Already signed in (in this folder): straight to the check.
        let (signed_in, who) = self.signin_status(&flow.account, &flow.facts);
        inner.login = None;
        inner.test_run = None;
        inner.asked_after_exit = false;
        inner.opened = Some(Instant::now());
        inner.last_status = Some(Instant::now());
        if signed_in {
            inner.signed_in_as = who;
            self.begin_check(&flow, &mut inner);
            return Ok(flow.view(&inner));
        }
        if flow.facts.method == Method::Terminal {
            inner.step = Step::Browser { url: None };
            return Ok(flow.view(&inner));
        }
        let env = self.login_env(&flow.account, &program);
        let mut cmd = Command::new(&program);
        cmd.args(flow.facts.login)
            .env_clear()
            .envs(env)
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                inner.step = Step::Failed {
                    why: format!(
                        "{} didn't start: {e}. Nothing was saved.",
                        flow.facts.shown()
                    ),
                };
                return Ok(flow.view(&inner));
            }
        };
        let lines = Arc::new(Mutex::new(Vec::new()));
        let readers: [Option<Box<dyn std::io::Read + Send>>; 2] = [
            child
                .stdout
                .take()
                .map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
            child
                .stderr
                .take()
                .map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
        ];
        for r in readers.into_iter().flatten() {
            let sink = lines.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(r).lines() {
                    let Ok(line) = line else { break };
                    if let Ok(mut l) = sink.lock()
                        && l.len() < LINES
                    {
                        l.push(line);
                    }
                }
            });
        }
        inner.login = Some(Login {
            child,
            lines,
            code: None,
            exited: false,
        });
        inner.step = match flow.facts.method {
            Method::Browser | Method::Terminal => Step::Browser { url: None },
            Method::DeviceCode => Step::Code {
                code: None,
                url: flow.facts.code_page.unwrap_or_default().to_owned(),
                expires_in_s: Some(15 * 60),
            },
        };
        Ok(flow.view(&inner))
    }

    fn begin_check(&self, flow: &Flow, inner: &mut Inner) {
        if let Some(mut l) = inner.login.take() {
            l.stop();
        }
        inner.step = Step::Checking {
            signed_in: Mark::Passed,
            runs: Mark::Running,
            writes: Mark::Waiting,
        };
        let options = RunOptions {
            claude_model: flow
                .facts
                .model
                .filter(|_| flow.facts.kind == Kind::ClaudeCode),
            timeout: Some(TEST_LIMIT),
        };
        let mut a = flow.account.clone();
        if flow.facts.kind != Kind::ClaudeCode {
            a.model = flow.facts.model.map(str::to_owned).or(a.model);
        }
        let scope = Scope {
            item: None,
            label: Some("a test of this connection".to_owned()),
        };
        let context =
            "This is a short test of a new connection. Nothing in the workspace is needed.";
        match self.start_account(
            a,
            &self.signin_workspace(),
            TEST_REQUEST,
            scope,
            Some(context.to_owned()),
            options,
        ) {
            Ok(run) => inner.test_run = Some(run.id),
            Err(why) => {
                inner.step = Step::Failed {
                    why: format!("The test run didn't start: {why}. Nothing was saved."),
                };
            }
        }
    }

    /// The folder a test run's tools open on: an empty one of the bridge's own, so the test reads
    /// nothing of a workspace.
    fn signin_workspace(&self) -> PathBuf {
        let d = self.dir.join("signin-test");
        let _ = std::fs::create_dir_all(&d);
        d
    }

    /// Where a sign-in stands, moving it on (`bridge_signin_state`).
    pub fn signin_state(&self, id: &str) -> Result<FlowView, String> {
        let flow = self.flow(id)?;
        let mut inner = flow.inner.lock().map_err(|e| e.to_string())?;
        inner.touched = Instant::now();
        self.advance(&flow, &mut inner);
        Ok(flow.view(&inner))
    }

    fn advance(&self, flow: &Flow, inner: &mut Inner) {
        match &inner.step {
            Step::Browser { .. } | Step::Code { .. } => self.advance_login(flow, inner),
            Step::Checking { .. } => self.advance_check(flow, inner),
            _ => {}
        }
    }

    fn advance_login(&self, flow: &Flow, inner: &mut Inner) {
        // A sign-in in a terminal: nothing of ours runs, so only its status is asked.
        let (lines, exited, code) = match inner.login.as_mut() {
            Some(login) => {
                login.poll();
                (login.text(), login.exited, login.code)
            }
            None if flow.facts.method == Method::Terminal => (vec![], false, None),
            None => return,
        };
        match &mut inner.step {
            Step::Browser { url } if url.is_none() => {
                *url = lines.iter().find_map(|l| link_in(l));
            }
            Step::Code { code, url, .. } => {
                if code.is_none() {
                    *code = lines.iter().find_map(|l| code_in(l));
                }
                if let Some(page) = lines
                    .iter()
                    .filter_map(|l| link_in(l))
                    .find(|l| l.contains("/device") || l.contains("/login"))
                {
                    *url = page;
                }
            }
            _ => {}
        }
        let due = inner.last_status.is_none_or(|t| t.elapsed() >= POLL);
        if due || (exited && !inner.asked_after_exit) {
            if exited {
                inner.asked_after_exit = true;
            }
            inner.last_status = Some(Instant::now());
            let (signed_in, who) = match flow.facts.status {
                // The sign-in command's own end says it (Copilot CLI): who, from what it printed.
                Status::LoginExit => (
                    exited && code == Some(0),
                    read_status(Some(0), &lines.join("\n")).1,
                ),
                _ => self.signin_status(&flow.account, &flow.facts),
            };
            if signed_in {
                inner.signed_in_as = who;
                self.begin_check(flow, inner);
                return;
            }
            if exited {
                let said = lines
                    .iter()
                    .rev()
                    .map(|l| l.trim())
                    .find(|l| !l.is_empty() && !accounts::looks_secret(l) && link_in(l).is_none())
                    .map(|l| format!(" It said: {l}"))
                    .unwrap_or_default();
                let how = match code {
                    Some(0) | None => "ended".to_owned(),
                    Some(c) => format!("ended with code {c}"),
                };
                inner.login = None;
                inner.step = Step::Failed {
                    why: format!(
                        "{} {how} before you were signed in.{said} Nothing was saved.",
                        flow.facts.shown()
                    ),
                };
                return;
            }
        }
        if inner.opened.is_some_and(|t| t.elapsed() >= SIGN_IN_LIMIT) {
            inner.login = None;
            inner.step = Step::Failed {
                why: format!(
                    "The sign-in wasn't finished within {} minutes. Nothing was saved.",
                    SIGN_IN_LIMIT.as_secs() / 60
                ),
            };
        }
    }

    fn advance_check(&self, flow: &Flow, inner: &mut Inner) {
        let Some(run) = inner.test_run.as_deref().and_then(|r| self.run(r)) else {
            inner.step = Step::Failed {
                why: "The test run was lost. Nothing was saved.".to_owned(),
            };
            return;
        };
        let started = run
            .events
            .iter()
            .any(|e| !matches!(e, Event::Failed { .. }));
        let answer = run
            .answer
            .as_deref()
            .map(str::trim)
            .filter(|a| !a.is_empty());
        let runs = if started { Mark::Passed } else { Mark::Running };
        match run.state {
            RunState::Running => {
                inner.step = Step::Checking {
                    signed_in: Mark::Passed,
                    runs,
                    writes: if started {
                        Mark::Running
                    } else {
                        Mark::Waiting
                    },
                };
            }
            RunState::Done if answer.is_some() => {
                let mut a = flow.account.clone();
                a.signed_in_as = inner.signed_in_as.clone();
                inner.step = match self.connect(a) {
                    Ok(saved) => Step::Connected {
                        signed_in_as: saved.signed_in_as,
                    },
                    Err(why) => Step::Failed {
                        why: format!("It works, but it couldn't be saved: {why}"),
                    },
                };
            }
            _ => {
                let why = run
                    .events
                    .iter()
                    .rev()
                    .find_map(|e| match e {
                        Event::Failed { why } => Some(why.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "it gave no suggestion".to_owned());
                let what = if started {
                    "It runs without a window, but the test suggestion failed"
                } else {
                    "It didn't run without a window"
                };
                inner.step = Step::Failed {
                    why: format!("{what}: {why} Nothing was saved."),
                };
            }
        }
    }

    /// Stops a sign-in; nothing is saved (`bridge_signin_cancel`). Whether it was running.
    pub fn signin_cancel(&self, id: &str) -> Result<bool, String> {
        let flow = self.flow(id)?;
        let mut inner = flow.inner.lock().map_err(|e| e.to_string())?;
        let was = !inner.step.ended();
        if let Some(mut l) = inner.login.take() {
            l.stop();
        }
        if let Some(r) = inner.test_run.take() {
            self.stop(&r);
        }
        if was {
            inner.step = Step::Cancelled;
        }
        Ok(was)
    }
}

// ---- The writer order (D274 §1) ----

/// A connected agent app that can write suggestions with its own model and sign-in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export, rename = "BridgeWriter")]
pub struct Writer {
    /// The account it runs on.
    pub account: String,
    pub kind: Kind,
    pub label: String,
    /// What writes ("Claude Haiku").
    pub writes_with: String,
    /// Who the person's words go to.
    pub answers_go_to: String,
}

impl Writer {
    /// The run options a writing run on this account uses: Claude Code on Haiku; the others on
    /// the model their account names, or the app's default.
    pub fn options(&self, timeout: Duration) -> RunOptions {
        RunOptions {
            claude_model: (self.kind == Kind::ClaudeCode).then_some("haiku"),
            timeout: Some(timeout),
        }
    }
}

/// Who writes suggestions (D273 §3, widened by D274 §1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "by", rename_all = "kebab-case")]
#[ts(export, rename = "WriterChoice")]
pub enum Choice {
    /// The local writing model, chosen and ready.
    Local,
    /// A connected agent app, through its own sign-in.
    Agent(Writer),
    /// Matching only: no one writes.
    Matching,
}

/// The connected accounts that can write, in the writer order: Claude Code, Codex, Cursor's CLI,
/// Gemini CLI, Copilot CLI (each through its own sign-in), then the Agent SDK and Ollama; within
/// one app, in the order they were connected. An MCP client runs on its own and never writes.
pub fn writers(accounts: &[Account]) -> Vec<Writer> {
    let order = [
        Kind::ClaudeCode,
        Kind::Codex,
        Kind::CursorCli,
        Kind::GeminiCli,
        Kind::CopilotCli,
        Kind::AgentSdk,
        Kind::Ollama,
    ];
    order
        .iter()
        .flat_map(|k| accounts.iter().filter(move |a| a.kind == *k))
        .map(|a| {
            let f = facts(a.kind);
            let writes_with = match (&a.model, f) {
                (Some(m), _) if a.kind != Kind::ClaudeCode => m.clone(),
                (_, Some(f)) => f.writes_with.to_owned(),
                (None, None) => a.kind.label().to_owned(),
                (Some(_), None) => a.kind.label().to_owned(),
            };
            let answers_go_to = match (a.kind, f) {
                (_, Some(f)) => f.answers_go_to.to_owned(),
                (Kind::Ollama, None) => "This machine (Ollama)".to_owned(),
                _ => "Where your Agent SDK script sends them".to_owned(),
            };
            Writer {
                account: a.id.clone(),
                kind: a.kind,
                label: a.kind.label().to_owned(),
                writes_with,
                answers_go_to,
            }
        })
        .collect()
}

/// Who writes: the local writing model when it is chosen and ready; else the first connected
/// agent app; else matching only.
pub fn choose(local_ready: bool, writers: &[Writer]) -> Choice {
    if local_ready {
        return Choice::Local;
    }
    writers
        .first()
        .cloned()
        .map_or(Choice::Matching, Choice::Agent)
}

#[cfg(all(test, unix))]
#[path = "signin_tests.rs"]
mod tests;
