//! `sy-sources`: the sources engine on the command line, and as an MCP server. See the crate's
//! notes; `sy-sources --help` lists the commands.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};
use sy_sources::{Engine, METHODS};

const HELP: &str = "sy-sources: the skill sources engine, on its own.

Every change is saved as a proposal and writes nothing until you apply it.

  sy-sources list <workspace>                         connected sources and adopted items
  sy-sources items <workspace> <source>               what a source offers
  sy-sources look <workspace> <location> [--ref R]
                                                      what is inside, before connecting it
  sy-sources connect <workspace> <location> [--kind K] [--ref R]
  sy-sources adopt <workspace> <source> <item> [--link] [--place P]
                                                      shows the gate; add --hash H [--consent A,B]
                                                      to propose it
  sy-sources park|unpark|archive|restore|purge|refetch <workspace> <source> <item>
  sy-sources forget <workspace> <source> <item> <name>
  sy-sources disconnect <workspace> <source> [--linked snapshot|archive]
  sy-sources listen <workspace> [--all]               check sources for updates now
  sy-sources drift <workspace>                        adopted items against their pins, offline
  sy-sources export <workspace> [--formats skills-lock,marketplace,apm]
  sy-sources scan <workspace> [--no-claude]           read origin back for an existing workspace
  sy-sources proposals <workspace>
  sy-sources apply <workspace> <id>
  sy-sources undo <workspace> <id>
  sy-sources call <workspace> <method> [<json>]       any method, as Synapse's service names it
  sy-sources methods                                  every method, with what it does
  sy-sources mcp <workspace>                          serve the methods as MCP tools on stdio

Add --json to any command for its full answer.";

/// The value of `--name`, if given.
fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// The arguments that aren't flags or flag values.
fn positionals(args: &[String]) -> Vec<&str> {
    const VALUED: [&str; 8] = [
        "--kind",
        "--ref",
        "--place",
        "--hash",
        "--consent",
        "--linked",
        "--formats",
        "--name",
    ];
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
        } else if VALUED.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with("--") {
            out.push(a.as_str());
        }
    }
    out
}

fn list_flag(args: &[String], name: &str) -> Option<Value> {
    flag(args, name).map(|v| {
        json!(
            v.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        )
    })
}

/// The method and its parameters for one command line.
fn request(cmd: &str, pos: &[&str], args: &[String]) -> Result<(String, Value), String> {
    let need = |n: usize, what: &str| -> Result<(), String> {
        if pos.len() < n {
            Err(format!(
                "sy-sources {cmd}: name {what}. Run 'sy-sources --help'."
            ))
        } else {
            Ok(())
        }
    };
    let has = |f: &str| args.iter().any(|a| a == f);
    let mut p = serde_json::Map::new();
    let method = match cmd {
        "list" => "sources_lock",
        "drift" => "sources_drift",
        "proposals" => "proposals",
        "items" => {
            need(2, "the source")?;
            p.insert("source".into(), pos[1].into());
            "sources_offered"
        }
        "look" => {
            need(2, "the location")?;
            p.insert("location".into(), pos[1].into());
            if let Some(v) = flag(args, "--ref") {
                p.insert("ref".into(), v.into());
            }
            "sources_look"
        }
        "connect" => {
            need(2, "the location")?;
            p.insert("location".into(), pos[1].into());
            for k in ["kind", "ref"] {
                if let Some(v) = flag(args, &format!("--{k}")) {
                    p.insert(k.into(), v.into());
                }
            }
            "sources_connect"
        }
        "adopt" => {
            need(3, "the source and the item")?;
            p.insert("source".into(), pos[1].into());
            p.insert("item".into(), pos[2].into());
            p.insert("link".into(), has("--link").into());
            if let Some(v) = flag(args, "--place") {
                p.insert("place".into(), v.into());
            }
            match flag(args, "--hash") {
                Some(h) => {
                    p.insert("hash".into(), h.into());
                    if let Some(c) = list_flag(args, "--consent") {
                        p.insert("consent".into(), c);
                    }
                    "adopt_propose"
                }
                None => "adopt_preview",
            }
        }
        "park" | "unpark" | "archive" | "restore" | "purge" | "refetch" | "forget" => {
            need(3, "the source and the item")?;
            p.insert("source".into(), pos[1].into());
            p.insert("item".into(), pos[2].into());
            if cmd == "forget" {
                need(4, "the item's name, typed, to forget it")?;
                p.insert("name".into(), pos[3].into());
            }
            match cmd {
                "park" => "sources_park",
                "unpark" => "sources_unpark",
                "archive" => "sources_archive",
                "restore" => "sources_restore",
                "purge" => "sources_delete",
                "refetch" => "sources_refetch",
                _ => "sources_forget",
            }
        }
        "disconnect" => {
            need(2, "the source")?;
            p.insert("source".into(), pos[1].into());
            if let Some(v) = flag(args, "--linked") {
                p.insert("linked".into(), v.into());
            }
            "sources_disconnect"
        }
        "listen" => {
            p.insert("all".into(), has("--all").into());
            "sources_check"
        }
        "export" => {
            if let Some(f) = list_flag(args, "--formats") {
                p.insert("formats".into(), f);
            }
            "sources_export"
        }
        "scan" => {
            p.insert("claude".into(), (!has("--no-claude")).into());
            "sources_scan"
        }
        "apply" | "undo" => {
            need(2, "the proposal's id")?;
            p.insert("id".into(), pos[1].into());
            if cmd == "apply" { "apply" } else { "undo" }
        }
        "call" => {
            need(2, "the method")?;
            let params = match pos.get(2) {
                Some(t) => serde_json::from_str(t).map_err(|e| format!("sy-sources call: {e}"))?,
                None => json!({}),
            };
            return Ok((pos[1].to_owned(), params));
        }
        other => {
            return Err(format!(
                "sy-sources: no command {other}. Run 'sy-sources --help'."
            ));
        }
    };
    Ok((method.to_owned(), Value::Object(p)))
}

/// A short answer for a person: what was saved, and how to apply it.
fn plain(ws: &str, v: &Value) -> String {
    if let Some(p) = v.get("proposal").filter(|p| p.is_object()) {
        let id = p["id"].as_str().unwrap_or("");
        let title = p["title"].as_str().unwrap_or("");
        return match p["state"].as_str() {
            Some("proposed") => format!(
                "Saved for review: {title} ({id}).\n{}\nNothing is written until you run: sy-sources apply {ws} {id}",
                p["why"].as_str().unwrap_or("")
            ),
            Some(state) => format!("{title} ({id}): {state}."),
            None => String::new(),
        };
    }
    if v.get("proposal").is_some_and(Value::is_null) {
        return "Nothing to change.".to_owned();
    }
    serde_json::to_string_pretty(v).unwrap_or_default()
}

fn run(args: &[String]) -> Result<String, String> {
    let json_out = args.iter().any(|a| a == "--json");
    let Some(cmd) = args.first().map(String::as_str) else {
        return Ok(HELP.to_owned());
    };
    match cmd {
        "-h" | "--help" | "help" => return Ok(HELP.to_owned()),
        "-V" | "--version" => return Ok(format!("sy-sources {}", env!("CARGO_PKG_VERSION"))),
        "methods" => {
            let rows: Vec<Value> = METHODS
                .iter()
                .map(|m| json!({"name": m.name, "about": m.about, "effect": format!("{:?}", m.effect).to_lowercase()}))
                .collect();
            return Ok(serde_json::to_string_pretty(&rows).unwrap_or_default());
        }
        _ => {}
    }
    let rest = &args[1..];
    let pos = positionals(rest);
    let Some(ws) = pos.first().copied() else {
        return Err(format!(
            "sy-sources {cmd}: name the workspace folder. Run 'sy-sources --help'."
        ));
    };
    let engine = Engine::open(Path::new(ws))?;
    if cmd == "mcp" {
        sy_sources::mcp::serve(&engine, std::io::stdin().lock(), std::io::stdout().lock())
            .map_err(|e| format!("sy-sources mcp: {e}"))?;
        return Ok(String::new());
    }
    let (method, params) = request(cmd, &pos, rest)?;
    let v = engine.call(&method, &params)?;
    Ok(if json_out {
        serde_json::to_string_pretty(&v).unwrap_or_default()
    } else {
        plain(ws, &v)
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(out) => {
            if !out.is_empty() {
                println!("{out}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}
