//! `sy-sources mcp <workspace>`: the engine's methods as MCP tools, over stdio, one JSON-RPC
//! message per line.
//!
//! - Each method is a tool, with its parameters as the input schema.
//! - **Annotations say what each does:** a method that reads is `readOnlyHint`; one that saves a
//!   proposal is neither read-only nor destructive, since it writes nothing in the workspace;
//!   `apply` and `undo` are `destructiveHint`, and an agent host asks the
//!   person before running them.
//! - **The answers are JSON text**, so an agent reads the same facts the command line prints
//!   with `--json`.

use std::io::{BufRead, Write};

use serde_json::{Map, Value, json};

use crate::{Effect, Engine, METHODS, Method};

/// One method's tool description.
fn tool(m: &Method) -> Value {
    let mut props = Map::new();
    let mut required = Vec::new();
    for (name, kind, needed, about) in m.params {
        let schema = if *kind == "array" {
            json!({"type": "array", "items": {"type": "string"}, "description": about})
        } else {
            json!({"type": kind, "description": about})
        };
        props.insert((*name).to_owned(), schema);
        if *needed {
            required.push(*name);
        }
    }
    json!({
        "name": m.name,
        "description": m.about,
        "inputSchema": {"type": "object", "properties": props, "required": required},
        "annotations": {
            "readOnlyHint": m.effect == Effect::Reads,
            "destructiveHint": m.effect == Effect::Writes,
            "idempotentHint": m.effect == Effect::Reads,
            "openWorldHint": matches!(m.name, "sources_offered" | "sources_look" | "sources_reach" | "sources_connect" | "integrations_gallery" | "integrations_scan" | "integrations_add" | "integrations_check" | "integrations_copies" | "integrations_update" | "adopt_preview" | "adopt_propose" | "sources_check" | "sources_refetch" | "sources_disconnect"),
        },
    })
}

/// Every tool.
pub fn tools() -> Vec<Value> {
    METHODS.iter().map(tool).collect()
}

/// One JSON-RPC message's answer; none for a notification.
pub fn handle(engine: &Engine, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned()?;
    let method = msg["method"].as_str().unwrap_or("");
    let result = match method {
        "initialize" => json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "sy-sources", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "The workspace's skill sources: what is connected and adopted, and every change to them. Each change is saved as a proposal that writes nothing; a person reads it and applies it (apply). Don't edit sources.lock or adopted files yourself.",
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or("");
            let args = match &msg["params"]["arguments"] {
                Value::Null => json!({}),
                a => a.clone(),
            };
            let (text, is_error) = match crate::method(name) {
                None => (format!("no tool {name}"), true),
                Some(_) => match engine.call(name, &args) {
                    Ok(v) => (serde_json::to_string_pretty(&v).unwrap_or_default(), false),
                    Err(e) => (e, true),
                },
            };
            json!({"content": [{"type": "text", "text": text}], "isError": is_error})
        }
        _ => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32601, "message": format!("no method {method}")},
            }));
        }
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Serves until the input ends.
pub fn serve(engine: &Engine, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(engine, &msg),
            Err(e) => Some(json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": {"code": -32700, "message": e.to_string()},
            })),
        };
        if let Some(r) = reply {
            writeln!(output, "{r}")?;
            output.flush()?;
        }
    }
    Ok(())
}
