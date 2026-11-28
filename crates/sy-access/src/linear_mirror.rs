//! Warpcore's Linear mirror route (Warpcore T3.2, `docs/linear/mirror.md` there; L8.12 here): five
//! named calls that the access process turns into fixed GraphQL requests with the Linear app token
//! (L8.11). The token never leaves this process (Warpcore TX16), and the calls can do only this:
//!
//! - `ensure_issue`: find the issue carrying a `Warpcore task: <uuid>` marker in the team, or file it.
//! - `open_session`: open the app's agent session on such an issue, with links back to Warpcore.
//! - `activity`: post a thought, elicitation, response or error to such a session.
//! - `plan`: set such a session's plan.
//! - `status`: move such an issue to one of the team's Agent states.
//!
//! "Such" is checked on every call: an issue (or a session's issue) without the marker, or in another
//! team, is refused, so the route can't touch the rest of the workspace. Nothing here reads issues
//! back for Warpcore. There is no free-form query.
//!
//! Not yet proven against Linear: the agent session mutations' input shapes follow Linear's agent
//! docs; the tests answer for Linear by hand.

use crate::signin::Secret;
use serde_json::{Value, json};
use zeroize::Zeroize;

/// Linear's GraphQL endpoint, unless `services.toml` names `linear-graphql`.
pub const GRAPHQL_URL: &str = "https://api.linear.app/graphql";
/// The team the mirror files in, unless the identity's policy names `site`.
pub const TEAM: &str = "SEA";
/// The marker every mirrored issue carries in its description.
pub const MARKER: &str = "Warpcore task: ";

const MAX_TEXT: usize = 4_000;
const MAX_TITLE: usize = 200;
const MAX_STEPS: usize = 50;
const MAX_LINKS: usize = 4;

/// Sends one GraphQL request with the token and gives back Linear's answer.
pub trait GraphQl {
    fn post(&self, url: &str, token: &Secret, body: &Value) -> Result<(u16, Value), String>;
}

/// HTTPS through `ureq`, checking certificates against the system's trust store.
pub struct Https;

impl GraphQl for Https {
    fn post(&self, url: &str, token: &Secret, body: &Value) -> Result<(u16, Value), String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(10)))
            .user_agent("sy-access")
            .build()
            .into();
        let mut auth = format!("Bearer {}", token.expose());
        let r = agent
            .post(url)
            .header("Authorization", &auth)
            .header("Content-Type", "application/json")
            .send(body.to_string());
        auth.zeroize();
        let mut r = r.map_err(|e| format!("couldn't reach Linear ({e})"))?;
        let status = r.status().as_u16();
        let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
        Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
    }
}

/// The Agent statuses, and the state each is in the team.
pub const STATUSES: [(&str, &str); 5] = [
    ("todo", "Agent Todo"),
    ("working", "Agent Working"),
    ("needs_input", "Agent Needs Input"),
    ("review", "Agent Review"),
    ("done", "Agent Done"),
];

const KINDS: [&str; 4] = ["thought", "elicitation", "response", "error"];
const STEP_STATES: [&str; 4] = ["pending", "inProgress", "completed", "canceled"];

/// One checked call. Unknown fields, unknown values and oversized text are refused here, before
/// anything reaches Linear.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    EnsureIssue {
        marker: String,
        title: String,
        description: String,
        status: String,
    },
    OpenSession {
        issue_id: String,
        links: Vec<(String, String)>,
    },
    Activity {
        session_id: String,
        kind: String,
        body: String,
        ephemeral: bool,
    },
    Plan {
        session_id: String,
        steps: Vec<(String, String)>,
    },
    Status {
        issue_id: String,
        status: String,
    },
    /// Whether the app is signed in, and when its token runs out (Warpcore audit G1). Read from
    /// the access process's own record: nothing goes to Linear, and no token or scope comes back.
    SignIn,
}

fn field<'a>(p: &'a Value, k: &str) -> Result<&'a str, String> {
    p.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{k} is needed"))
}

fn short(s: &str, max: usize, what: &str) -> Result<String, String> {
    if s.chars().count() > max {
        return Err(format!("{what} is longer than {max} characters"));
    }
    Ok(s.to_owned())
}

fn id_like(s: &str, what: &str) -> Result<String, String> {
    if s.is_empty() || s.len() > 64 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("{what} isn't an id"));
    }
    Ok(s.to_owned())
}

fn one_of(s: &str, allowed: &[&str], what: &str) -> Result<String, String> {
    if !allowed.contains(&s) {
        return Err(format!("{what} must be one of {}", allowed.join(", ")));
    }
    Ok(s.to_owned())
}

fn only(p: &Value, keys: &[&str]) -> Result<(), String> {
    let Some(o) = p.as_object() else {
        return Err("params are an object".into());
    };
    if let Some(k) = o.keys().find(|k| !keys.contains(&k.as_str())) {
        return Err(format!("{k} isn't a field of this call"));
    }
    Ok(())
}

/// A marker is `Warpcore task: ` and a UUID, nothing else.
pub fn marker_ok(m: &str) -> bool {
    m.strip_prefix(MARKER).is_some_and(|u| {
        u.len() == 36
            && u.chars().enumerate().all(|(i, c)| {
                if [8, 13, 18, 23].contains(&i) {
                    c == '-'
                } else {
                    c.is_ascii_hexdigit()
                }
            })
    })
}

impl Call {
    pub fn parse(name: &str, p: &Value) -> Result<Self, String> {
        let statuses: Vec<&str> = STATUSES.iter().map(|(s, _)| *s).collect();
        match name {
            "ensure_issue" => {
                only(p, &["marker", "title", "description", "status"])?;
                let marker = field(p, "marker")?;
                if !marker_ok(marker) {
                    return Err("marker must be \"Warpcore task: <uuid>\"".into());
                }
                let description = short(field(p, "description")?, MAX_TEXT, "description")?;
                if !description.contains(marker) {
                    return Err("the description must carry the marker".into());
                }
                Ok(Self::EnsureIssue {
                    marker: marker.to_owned(),
                    title: short(field(p, "title")?, MAX_TITLE, "title")?,
                    description,
                    status: one_of(field(p, "status")?, &statuses, "status")?,
                })
            }
            "open_session" => {
                only(p, &["issue_id", "links"])?;
                let mut links = vec![];
                for l in p
                    .get("links")
                    .and_then(Value::as_array)
                    .map_or(&[][..], Vec::as_slice)
                {
                    let url = field(l, "url")?;
                    if !url.starts_with("https://") {
                        return Err("a link is https".into());
                    }
                    links.push((
                        short(field(l, "label")?, 60, "label")?,
                        short(url, 500, "url")?,
                    ));
                }
                if links.len() > MAX_LINKS {
                    return Err(format!("at most {MAX_LINKS} links"));
                }
                Ok(Self::OpenSession {
                    issue_id: id_like(field(p, "issue_id")?, "issue_id")?,
                    links,
                })
            }
            "activity" => {
                only(p, &["agent_session_id", "kind", "body", "ephemeral"])?;
                Ok(Self::Activity {
                    session_id: id_like(field(p, "agent_session_id")?, "agent_session_id")?,
                    kind: one_of(field(p, "kind")?, &KINDS, "kind")?,
                    body: short(field(p, "body")?, MAX_TEXT, "body")?,
                    ephemeral: p.get("ephemeral").and_then(Value::as_bool).unwrap_or(false),
                })
            }
            "plan" => {
                only(p, &["agent_session_id", "steps"])?;
                let mut steps = vec![];
                for s in p
                    .get("steps")
                    .and_then(Value::as_array)
                    .ok_or("steps is needed")?
                {
                    steps.push((
                        short(field(s, "content")?, 300, "a step")?,
                        one_of(field(s, "status")?, &STEP_STATES, "a step's status")?,
                    ));
                }
                if steps.len() > MAX_STEPS {
                    return Err(format!("at most {MAX_STEPS} steps"));
                }
                Ok(Self::Plan {
                    session_id: id_like(field(p, "agent_session_id")?, "agent_session_id")?,
                    steps,
                })
            }
            "status" => {
                only(p, &["issue_id", "status"])?;
                Ok(Self::Status {
                    issue_id: id_like(field(p, "issue_id")?, "issue_id")?,
                    status: one_of(field(p, "status")?, &statuses, "status")?,
                })
            }
            "signin" => {
                only(p, &[])?;
                Ok(Self::SignIn)
            }
            other => Err(format!("{other} isn't a call the mirror route has")),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::EnsureIssue { .. } => "ensure_issue",
            Self::OpenSession { .. } => "open_session",
            Self::Activity { .. } => "activity",
            Self::Plan { .. } => "plan",
            Self::Status { .. } => "status",
            Self::SignIn => "signin",
        }
    }
}

/// One request and its data, or Linear's first error in plain words.
fn ask(
    gql: &dyn GraphQl,
    url: &str,
    token: &Secret,
    query: &str,
    vars: Value,
) -> Result<Value, String> {
    let (status, v) = gql.post(url, token, &json!({"query": query, "variables": vars}))?;
    if status == 401 {
        return Err("Linear refused the app token; sign in again with sy-access signin linear-app --linear-app <client id>".into());
    }
    if status == 429 {
        return Err("Linear's rate limit: try again later".into());
    }
    if let Some(e) = v["errors"].as_array().and_then(|e| e.first()) {
        return Err(format!(
            "Linear: {}",
            e["message"].as_str().unwrap_or("an error with no message")
        ));
    }
    if status != 200 {
        return Err(format!("Linear answered {status}"));
    }
    Ok(v["data"].clone())
}

/// The team's id and its state ids, by Agent status.
fn team(
    gql: &dyn GraphQl,
    url: &str,
    token: &Secret,
    key: &str,
) -> Result<(String, Vec<(String, String)>), String> {
    let d = ask(
        gql,
        url,
        token,
        "query($key:String!){teams(filter:{key:{eq:$key}}){nodes{id states{nodes{id name type}}}}}",
        json!({"key": key}),
    )?;
    let t = &d["teams"]["nodes"][0];
    let id = t["id"]
        .as_str()
        .ok_or(format!("Linear has no team {key} the app can see"))?;
    let states = t["states"]["nodes"].as_array().cloned().unwrap_or_default();
    let mut out = vec![];
    for (status, name) in STATUSES {
        let by_name = states.iter().find(|s| s["name"].as_str() == Some(name));
        // The completed one may be named otherwise: the first completed state starting "Agent".
        let found = by_name.or_else(|| {
            (status == "done").then(|| {
                states.iter().find(|s| {
                    s["type"].as_str() == Some("completed")
                        && s["name"].as_str().is_some_and(|n| n.starts_with("Agent"))
                })
            })?
        });
        let Some(sid) = found.and_then(|s| s["id"].as_str()) else {
            return Err(format!("team {key} has no \"{name}\" state"));
        };
        out.push((status.to_owned(), sid.to_owned()));
    }
    Ok((id.to_owned(), out))
}

fn state_of(states: &[(String, String)], status: &str) -> Result<String, String> {
    states
        .iter()
        .find(|(s, _)| s == status)
        .map(|(_, id)| id.clone())
        .ok_or_else(|| format!("no state for {status}"))
}

/// Refuses an issue that isn't one of the mirror's: no marker, or another team.
fn check_issue(v: &Value, key: &str) -> Result<(), String> {
    let mirrored = v["description"]
        .as_str()
        .is_some_and(|d| d.contains(MARKER));
    if !mirrored || v["team"]["key"].as_str() != Some(key) {
        return Err("that issue isn't one the mirror filed".into());
    }
    Ok(())
}

fn issue_guard(
    gql: &dyn GraphQl,
    url: &str,
    token: &Secret,
    key: &str,
    id: &str,
) -> Result<(), String> {
    let d = ask(
        gql,
        url,
        token,
        "query($id:String!){issue(id:$id){description team{key}}}",
        json!({"id": id}),
    )?;
    check_issue(&d["issue"], key)
}

fn session_guard(
    gql: &dyn GraphQl,
    url: &str,
    token: &Secret,
    key: &str,
    id: &str,
) -> Result<(), String> {
    let d = ask(
        gql,
        url,
        token,
        "query($id:String!){agentSession(id:$id){issue{description team{key}}}}",
        json!({"id": id}),
    )?;
    check_issue(&d["agentSession"]["issue"], key)
}

/// Runs one call for team `key` and gives back its answer for Warpcore: ids and a URL, never
/// anything read from other issues.
pub fn run(
    gql: &dyn GraphQl,
    url: &str,
    token: &Secret,
    key: &str,
    call: &Call,
) -> Result<Value, String> {
    match call {
        Call::EnsureIssue {
            marker,
            title,
            description,
            status,
        } => {
            let found = ask(
                gql,
                url,
                token,
                "query($key:String!,$m:String!){issues(first:1,filter:{team:{key:{eq:$key}},description:{contains:$m}}){nodes{id url}}}",
                json!({"key": key, "m": marker}),
            )?;
            let hit = &found["issues"]["nodes"][0];
            if let Some(id) = hit["id"].as_str() {
                return Ok(json!({"issue_id": id, "url": hit["url"]}));
            }
            let (team_id, states) = team(gql, url, token, key)?;
            let d = ask(
                gql,
                url,
                token,
                "mutation($i:IssueCreateInput!){issueCreate(input:$i){success issue{id url}}}",
                json!({"i": {"teamId": team_id, "title": title, "description": description, "stateId": state_of(&states, status)?}}),
            )?;
            let issue = &d["issueCreate"]["issue"];
            let id = issue["id"].as_str().ok_or("Linear didn't file the issue")?;
            Ok(json!({"issue_id": id, "url": issue["url"]}))
        }
        Call::OpenSession { issue_id, links } => {
            issue_guard(gql, url, token, key, issue_id)?;
            let d = ask(
                gql,
                url,
                token,
                "mutation($i:AgentSessionCreateOnIssue!){agentSessionCreateOnIssue(input:$i){success agentSession{id}}}",
                json!({"i": {"issueId": issue_id}}),
            )?;
            let id = d["agentSessionCreateOnIssue"]["agentSession"]["id"]
                .as_str()
                .ok_or("Linear didn't open the agent session")?
                .to_owned();
            if !links.is_empty() {
                let urls: Vec<Value> = links
                    .iter()
                    .map(|(l, u)| json!({"label": l, "url": u}))
                    .collect();
                ask(
                    gql,
                    url,
                    token,
                    "mutation($id:String!,$i:AgentSessionUpdateInput!){agentSessionUpdate(id:$id,input:$i){success}}",
                    json!({"id": id, "i": {"externalUrls": urls}}),
                )?;
            }
            Ok(json!({"agent_session_id": id}))
        }
        Call::Activity {
            session_id,
            kind,
            body,
            ephemeral,
        } => {
            session_guard(gql, url, token, key, session_id)?;
            ask(
                gql,
                url,
                token,
                "mutation($i:AgentActivityCreateInput!){agentActivityCreate(input:$i){success}}",
                json!({"i": {"agentSessionId": session_id, "content": {"type": kind, "body": body}, "ephemeral": ephemeral}}),
            )?;
            Ok(json!({}))
        }
        Call::Plan { session_id, steps } => {
            session_guard(gql, url, token, key, session_id)?;
            let plan: Vec<Value> = steps
                .iter()
                .map(|(c, s)| json!({"content": c, "status": s}))
                .collect();
            ask(
                gql,
                url,
                token,
                "mutation($id:String!,$i:AgentSessionUpdateInput!){agentSessionUpdate(id:$id,input:$i){success}}",
                json!({"id": session_id, "i": {"plan": plan}}),
            )?;
            Ok(json!({}))
        }
        Call::Status { issue_id, status } => {
            issue_guard(gql, url, token, key, issue_id)?;
            let (_, states) = team(gql, url, token, key)?;
            ask(
                gql,
                url,
                token,
                "mutation($id:String!,$i:IssueUpdateInput!){issueUpdate(id:$id,input:$i){success}}",
                json!({"id": issue_id, "i": {"stateId": state_of(&states, status)?}}),
            )?;
            Ok(json!({}))
        }
        // The daemon answers this one from its token record before a token is needed.
        Call::SignIn => Err("signin is answered by the access process, not Linear".into()),
    }
}
