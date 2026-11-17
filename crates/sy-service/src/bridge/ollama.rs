//! Ollama: a model on this machine, with Synapse's tools.
//!
//! Ollama doesn't speak MCP, so the bridge holds the conversation itself: it sends the chat to
//! Ollama's `/api/chat` with Synapse's tools as functions, runs each tool call through the same
//! tool surface the MCP server serves (so the tags, the bounds and the proposal-only writes hold),
//! and sends the results back, for at most [`ROUNDS`] rounds.
//!
//! Ollama runs on this machine with no account, so it takes no identity and the bridge sends no
//! credential: only loopback endpoints, no proxy, and no header but the content type.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::{Event, ToolHost};

/// The most rounds of tool calls before the run stops.
pub const ROUNDS: usize = 8;
pub const DEFAULT_ENDPOINT: &str = "http://127.0.0.1:11434";

/// Whether an endpoint is plain HTTP on this machine.
pub fn is_local(endpoint: &str) -> bool {
    let Some(rest) = endpoint.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    let host = match host.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => host,
    };
    matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

/// Synapse's tools as Ollama's functions.
pub fn tools() -> Value {
    Value::Array(
        crate::mcp::catalog::specs()
            .iter()
            .map(|s| {
                let mut params = json!({"type": "object", "properties": s.props});
                if !s.required.is_empty() {
                    params["required"] = json!(s.required);
                }
                json!({"type": "function", "function": {
                    "name": s.name, "description": s.description, "parameters": params}})
            })
            .collect(),
    )
}

fn post(endpoint: &str, body: &Value, timeout: Duration) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .proxy(None)
        .http_status_as_error(false)
        .build()
        .into();
    let url = format!("{}/api/chat", endpoint.trim_end_matches('/'));
    let mut resp = agent
        .post(&url)
        .send_json(body)
        .map_err(|e| format!("Ollama at {endpoint} didn't answer: {e}"))?;
    let status = resp.status().as_u16();
    let v: Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Ollama's answer didn't read: {e}"))?;
    if status != 200 {
        return Err(format!(
            "Ollama said {status}: {}",
            v["error"].as_str().unwrap_or("no reason given")
        ));
    }
    Ok(v)
}

/// One chat, to the end or to [`ROUNDS`]. Every step is told to `emit`.
#[allow(clippy::too_many_arguments)]
pub fn chat(
    endpoint: &str,
    model: &str,
    system: &str,
    prompt: &str,
    host: &dyn ToolHost,
    stop: &AtomicBool,
    timeout: Duration,
    emit: &mut dyn FnMut(Event),
) {
    let mut messages = vec![
        json!({"role": "system", "content": system}),
        json!({"role": "user", "content": prompt}),
    ];
    let tools = tools();
    emit(Event::Started {
        session: None,
        tools: crate::mcp::catalog::specs()
            .iter()
            .map(|s| s.name.to_owned())
            .collect(),
    });
    let mut tokens = 0u64;
    for _ in 0..ROUNDS {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let body = json!({"model": model, "messages": messages, "tools": tools, "stream": false});
        let v = match post(endpoint, &body, timeout) {
            Ok(v) => v,
            Err(why) => return emit(Event::Failed { why }),
        };
        tokens += ["prompt_eval_count", "eval_count"]
            .iter()
            .filter_map(|k| v[k].as_u64())
            .sum::<u64>();
        let message = v["message"].clone();
        let calls = message["tool_calls"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let text = message["content"].as_str().unwrap_or_default().to_owned();
        if calls.is_empty() {
            if !text.trim().is_empty() {
                emit(Event::Text { text: text.clone() });
            }
            return emit(Event::Done {
                answer: text,
                cost_usd: None,
                tokens: Some(tokens),
            });
        }
        if !text.trim().is_empty() {
            emit(Event::Text { text });
        }
        messages.push(message);
        for call in calls {
            let name = call["function"]["name"].as_str().unwrap_or_default();
            // Some models send the arguments as a JSON string, others as an object.
            let args = match &call["function"]["arguments"] {
                Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
                other => other.clone(),
            };
            emit(Event::Tool {
                name: name.to_owned(),
            });
            let (out, is_error) = host.call(name, &args);
            let content = if is_error {
                format!("Error: {out}")
            } else {
                out
            };
            messages.push(json!({"role": "tool", "tool_name": name, "content": content}));
        }
    }
    emit(Event::Failed {
        why: format!("stopped after {ROUNDS} rounds of tool calls"),
    });
}
