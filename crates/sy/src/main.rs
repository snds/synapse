//! The `sy` command line (docs/plan/02-architecture.md §5). Stage 1 item 9 adds the commands;
//! for now it reports its version and the planned commands.

use std::process::ExitCode;

const USAGE: &str = "\
Usage: sy <command>

Commands:
  index <workspace> --layout <file> [--db <file>] [--json]
                        bring the index up to date (only changed files are read)
  route <workspace> \"<request>\" [--json]
                        the skills a request loads (foundations first), and its hints
  check <workspace> --layout <file> [--db <file>] [--json] [--all] [--tools]
                        run the built-in checks; exits 1 on critical or high issues.
                        --tools also runs each checking tool's read-only, offline run
  tool list <workspace> --layout <file> [--json]
                        the workspace's tools, from their tool.json manifests
  tool run <workspace> <tool> [<run>] --layout <file> [--param name=value]...
           [--allow-write] [--json]
                        run one of them. A run that writes needs --allow-write. Tools
                        run only from workspaces you name here, which count as yours (D80)

  names <repo> [--vault <dir>] [--json] [--write] [--rename <new>] [--apply-slots]
                        the name ledger (D37, D43): every place the app's name appears, against
                        brand/name-ledger.json; --write refreshes it, --rename prints the impact,
                        --apply-slots sets every name slot in the repo through the writer

  facts <workspace> --layout <file> get|impact <node-id>.<field> [--json]
                        a fact's value from its home, or what a change to it would touch:
                        its slots, the views that show it, and plain-text mentions

Planned for Stage 1, not built yet:
  check --fix           propose fixes for what the checks found
  propose / apply       write through reviewed proposals

Options:
  --version   print the version
  --help      print this help";

/// Runs the command line and returns (exit code, text for stdout or stderr).
fn run(args: &[String]) -> (u8, String) {
    match args.first().map(String::as_str) {
        Some("index") => index(&args[1..]),
        Some("route") => route(&args[1..]),
        Some("check") => check(&args[1..]),
        Some("tool") => tool(&args[1..]),
        Some("names") => names(&args[1..]),
        Some("facts") => facts(&args[1..]),
        Some("--version") | Some("-V") => (
            0,
            format!(
                "sy {} (model {})",
                env!("CARGO_PKG_VERSION"),
                sy_model::MODEL_VERSION
            ),
        ),
        None | Some("--help") | Some("-h") => (0, USAGE.to_owned()),
        Some(other) => (
            2,
            format!("sy: '{other}' isn't available yet. Run 'sy --help' for the plan."),
        ),
    }
}

/// The value after `--name`, if given.
fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

/// `sy index <workspace> --layout <file> [--db <file>] [--json]`. The index lives in the app's data
/// folder unless --db names another file. The layout comes from --layout until workspaces carry a
/// workspace.json.
/// Opens the index for `<workspace> --layout <file> [--db <file>]`, as `index` and `check` take
/// them. The error is (exit code, message), prefixed with the command's name.
fn open_index(
    cmd: &str,
    args: &[String],
) -> Result<(sy_index::Index, std::path::PathBuf), (u8, String)> {
    let Some(root) = args.first().filter(|a| !a.starts_with("--")) else {
        return Err((
            2,
            format!("sy {cmd}: name the workspace folder. Run 'sy --help'."),
        ));
    };
    let root = std::path::Path::new(root);
    let Some(layout_file) = flag(args, "--layout") else {
        return Err((
            2,
            format!(
                "sy {cmd}: --layout <file> is required until workspaces carry a workspace.json"
            ),
        ));
    };
    let layout = std::fs::read_to_string(layout_file)
        .map_err(|e| e.to_string())
        .and_then(|t| sy_model::layout::Layout::from_json(&t))
        .map_err(|e| {
            (
                2,
                format!("sy {cmd}: can't read the layout {layout_file}: {e}"),
            )
        })?;
    let db = match flag(args, "--db") {
        Some(p) => std::path::PathBuf::from(p),
        None => sy_index::Index::default_path(root).ok_or_else(|| {
            (
                2,
                format!("sy {cmd}: can't find the folder {}", root.display()),
            )
        })?,
    };
    let ix = sy_index::Index::open(&db, root, layout).map_err(|e| (1, format!("sy {cmd}: {e}")))?;
    Ok((ix, db))
}

fn index(args: &[String]) -> (u8, String) {
    let (mut ix, db) = match open_index("index", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let result = (|| -> sy_index::index::Result<_> {
        let report = ix.refresh()?;
        let coverage = ix.coverage()?;
        let invalid = ix.invalid_frontmatter()?;
        let nested = ix.nested_repos()?;
        Ok((report, coverage, invalid, nested))
    })();
    let (r, c, invalid, nested) = match result {
        Ok(x) => x,
        Err(e) => return (1, format!("sy index: {e}")),
    };
    if args.iter().any(|a| a == "--json") {
        let json = format!(
            "{{\"db\":{:?},\"seen\":{},\"parsed\":{},\"unchanged\":{},\"removed\":{},\"moved\":{},\"millis\":{},\"files\":{},\"typed\":{},\"excluded\":{},\"unknown\":{},\"frontmatter\":{},\"frontmatter_invalid\":{},\"edges\":{},\"links\":{},\"nested_repos\":{}}}",
            db.display().to_string(),
            r.seen,
            r.parsed,
            r.unchanged,
            r.removed,
            r.moved.len(),
            r.millis,
            c.files,
            c.typed,
            c.excluded,
            c.unknown,
            c.markdown_with_frontmatter,
            c.frontmatter_invalid,
            c.edges,
            c.links,
            c.nested_repos
        );
        return (0, json);
    }
    let mut out = format!(
        "Indexed {} files in {} ms: {} read, {} unchanged, {} removed, {} moved.\n\
         Coverage: {} typed, {} excluded, {} unknown ({:.1}% accounted for).\n\
         Frontmatter: {} files, {} invalid. Edges: {}. Links: {}.\nIndex: {}",
        r.seen,
        r.millis,
        r.parsed,
        r.unchanged,
        r.removed,
        r.moved.len(),
        c.typed,
        c.excluded,
        c.unknown,
        100.0 * (c.typed + c.excluded) as f64 / c.files.max(1) as f64,
        c.markdown_with_frontmatter,
        c.frontmatter_invalid,
        c.edges,
        c.links,
        db.display()
    );
    for (path, why) in invalid {
        out.push_str(&format!("\n  invalid frontmatter: {path}: {why}"));
    }
    for path in nested {
        out.push_str(&format!("\n  nested repository, not indexed (a separate project; it belongs in Projects): {path}"));
    }
    (0, out)
}

/// `sy check <workspace> --layout <file> [--db <file>] [--json] [--all]`: refreshes the index,
/// then runs the built-in checks. Exits 1 when a critical or high issue is found.
fn check(args: &[String]) -> (u8, String) {
    let (mut ix, _) = match open_index("check", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if let Err(e) = ix.refresh() {
        return (1, format!("sy check: {e}"));
    }
    let mut report = match sy_check::run(&ix) {
        Ok(r) => r,
        Err(e) => return (1, format!("sy check: {e}")),
    };
    if args.iter().any(|a| a == "--tools") {
        let policy = sy_check::tools::Policy {
            allow_write: false,
            trusted: true,
        };
        match sy_check::run_tools(&ix, policy) {
            Ok((issues, _)) => {
                report.issues.extend(issues);
                report.issues.sort_by(|a, b| {
                    (a.severity, &a.check, &a.nodes).cmp(&(b.severity, &b.check, &b.nodes))
                });
            }
            Err(e) => return (1, format!("sy check: {e}")),
        }
    }
    let blocking = report
        .issues
        .iter()
        .any(|i| i.severity <= sy_check::Severity::High);
    let code = u8::from(blocking);
    if args.iter().any(|a| a == "--json") {
        let json = match serde_json::to_string_pretty(&report) {
            Ok(json) => json,
            Err(e) => return (1, format!("sy check: {e}")),
        };
        if code != 0 {
            println!("{json}");
            return (code, "sy check: found critical or high issues".to_owned());
        }
        return (0, json);
    }
    let mut counts = std::collections::BTreeMap::new();
    for i in &report.issues {
        *counts.entry(i.severity).or_insert(0usize) += 1;
    }
    let summary: Vec<String> = counts
        .iter()
        .map(|(s, n)| format!("{n} {s:?}").to_lowercase())
        .collect();
    let mut out = format!(
        "Checked {} files: {}.{}",
        report.files,
        if summary.is_empty() {
            "no issues".to_owned()
        } else {
            summary.join(", ")
        },
        if report.migrated {
            ""
        } else {
            " Not migrated yet: model v1 rules are grouped as \"migration pending\" (D88)."
        }
    );
    let all = args.iter().any(|a| a == "--all");
    let limit = if all { usize::MAX } else { 40 };
    for i in report.issues.iter().take(limit) {
        let place = match i.nodes.as_slice() {
            [one] => one.clone(),
            many => format!(
                "{} files, e.g. {}",
                i.count,
                many.first().cloned().unwrap_or_default()
            ),
        };
        out.push_str(&format!(
            "\n  {:?} {} {place}: {}",
            i.severity, i.check, i.summary
        ));
    }
    if report.issues.len() > limit {
        out.push_str(&format!(
            "\n  … {} more (--all shows every issue)",
            report.issues.len() - limit
        ));
    }
    // A failing check exits 1, with the report on stdout so it can still be read or piped.
    if code != 0 {
        println!("{out}");
        return (code, "sy check: found critical or high issues".to_owned());
    }
    (0, out)
}

/// The arguments that aren't flags or flag values.
fn positionals<'a>(args: &'a [String], with_value: &[&str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
        } else if with_value.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with("--") {
            out.push(a.as_str());
        }
    }
    out
}

/// The tools in a refreshed index, with issues for manifests that don't parse.
fn load_tools(
    cmd: &str,
    args: &[String],
) -> Result<(sy_check::Snapshot, Vec<sy_check::tools::Tool>), (u8, String)> {
    let (mut ix, _) = open_index(cmd, args)?;
    ix.refresh().map_err(|e| (1, format!("sy {cmd}: {e}")))?;
    let snap = sy_check::Snapshot::read(&ix).map_err(|e| (1, format!("sy {cmd}: {e}")))?;
    let schemas = sy_model::schema::Schemas::load().map_err(|e| (1, format!("sy {cmd}: {e}")))?;
    let (tools, broken) = sy_check::tools::discover(&snap, &schemas);
    for b in &broken {
        eprintln!("warning: {}: {}", b.nodes[0], b.summary);
    }
    Ok((snap, tools))
}

/// `sy tool list|run …`
fn tool(args: &[String]) -> (u8, String) {
    match args.first().map(String::as_str) {
        Some("list") => tool_list(&args[1..]),
        Some("run") => tool_run(&args[1..]),
        _ => (
            2,
            "sy tool: use 'tool list <workspace> --layout <file>' or 'tool run <workspace> <tool> [<run>] --layout <file>'. Run 'sy --help'.".to_owned(),
        ),
    }
}

fn tool_list(args: &[String]) -> (u8, String) {
    let (_, tools) = match load_tools("tool list", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let json = args.iter().any(|a| a == "--json");
    let mut rows = Vec::new();
    let mut out = format!("{} tools with manifests.", tools.len());
    for t in &tools {
        let m = &t.manifest;
        let runs: Vec<serde_json::Value> = t
            .runs()
            .into_iter()
            .filter_map(|r| {
                let (safety, network, output, timeout) = t.traits(r)?;
                Some(serde_json::json!({"run": r, "safety": safety, "network": network, "output": output, "timeout_s": timeout}))
            })
            .collect();
        out.push_str(&format!("\n\n{}  ({})", m.name, t.entry_path));
        if !m.implements.is_empty() {
            out.push_str(&format!("\n  implements: {}", m.implements.join(", ")));
        }
        for r in &runs {
            out.push_str(&format!(
                "\n  {:<15} {}, {}, {}",
                r["run"].as_str().unwrap_or(""),
                r["safety"].as_str().unwrap_or(""),
                if r["network"] == true {
                    "network"
                } else {
                    "offline"
                },
                r["output"].as_str().unwrap_or("")
            ));
        }
        rows.push(serde_json::json!({"name": m.name, "manifest": t.manifest_path, "entry": t.entry_path, "implements": m.implements, "runs": runs}));
    }
    if json {
        return (0, serde_json::to_string_pretty(&rows).unwrap_or_default());
    }
    (0, out)
}

fn tool_run(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--layout", "--db", "--param"]);
    let [_, name, rest @ ..] = pos.as_slice() else {
        return (
            2,
            "sy tool run: name the workspace and the tool. Run 'sy --help'.".to_owned(),
        );
    };
    let run = rest.first().copied();
    let mut values = std::collections::BTreeMap::new();
    for (i, a) in args.iter().enumerate() {
        if a == "--param" {
            let Some((k, v)) = args.get(i + 1).and_then(|kv| kv.split_once('=')) else {
                return (2, "sy tool run: --param takes name=value".to_owned());
            };
            values.insert(k.to_owned(), v.to_owned());
        }
    }
    let (snap, tools) = match load_tools("tool run", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    let Some(t) = tools.iter().find(|t| t.manifest.name == *name) else {
        let names: Vec<&str> = tools.iter().map(|t| t.manifest.name.as_str()).collect();
        return (
            2,
            format!(
                "sy tool run: no tool named '{name}'. Tools: {}",
                names.join(", ")
            ),
        );
    };
    let plan = match t.plan(run, &values) {
        Ok(p) => p,
        Err(e) => return (2, format!("sy tool run: {e}")),
    };
    let policy = sy_check::tools::Policy {
        allow_write: args.iter().any(|a| a == "--allow-write"),
        trusted: true,
    };
    let result = match sy_check::tools::execute(&snap.root, &plan, policy) {
        Ok(r) => r,
        Err(e) => return (2, format!("sy tool run: {e}")),
    };
    let code = u8::from(!result.passed);
    let text = if args.iter().any(|a| a == "--json") {
        serde_json::to_string_pretty(&result).unwrap_or_default()
    } else {
        let mut out = format!(
            "{} {}: {}, {}. {} in {} ms.",
            plan.tool,
            plan.run,
            match plan.safety {
                sy_check::tools::Safety::ReadOnly => "read-only",
                sy_check::tools::Safety::WritesWorkspace => "writes the workspace",
                sy_check::tools::Safety::WritesOutside => "writes outside the workspace",
            },
            if plan.network {
                "uses the network"
            } else {
                "offline"
            },
            if result.timed_out {
                format!("Stopped at its {} s timeout", plan.timeout_s)
            } else {
                match result.exit_code {
                    Some(c) => format!("Exit {c}"),
                    None => "Ended without an exit code".to_owned(),
                }
            },
            result.millis
        );
        if !result.stdout.trim().is_empty() {
            out.push_str(&format!("\n{}", result.stdout.trim_end()));
        }
        if !result.passed && !result.stderr.trim().is_empty() {
            out.push_str(&format!("\n{}", result.stderr.trim_end()));
        }
        out
    };
    if code != 0 {
        println!("{text}");
        return (
            code,
            format!("sy tool run: {} {} failed", plan.tool, plan.run),
        );
    }
    (0, text)
}

/// `sy names <repo> [--vault <dir>] [--json] [--write] [--rename <new>]`: the name ledger, as
/// `scripts/name-ledger.py` runs it (E7). The repo holds `brand/brand.json` and the ledger.
fn names(args: &[String]) -> (u8, String) {
    use sy_check::names;
    let pos = positionals(args, &["--vault", "--rename"]);
    let Some(repo) = pos.first() else {
        return (
            2,
            "sy names: name the repo that holds brand/. Run 'sy --help'.".to_owned(),
        );
    };
    let repo = std::path::Path::new(repo);
    let read = |p: std::path::PathBuf| {
        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))
    };
    let brand: serde_json::Value = match read(repo.join("brand/brand.json"))
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(v) => v,
        Err(e) => return (2, format!("sy names: {e}")),
    };
    let ledger: names::Ledger = match read(repo.join("brand/name-ledger.json")) {
        Ok(t) => match serde_json::from_str(&t) {
            Ok(l) => l,
            Err(e) => return (2, format!("sy names: brand/name-ledger.json: {e}")),
        },
        Err(_) => names::Ledger::default(),
    };
    let terms = names::Terms {
        current: brand["name"].as_str().unwrap_or_default().to_owned(),
        former: brand["former_names"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["name"].as_str().map(str::to_owned))
            .collect(),
    };
    let fact = format!("{}.name", brand["id"].as_str().unwrap_or_default());
    let mut roots = vec![("repo", repo.to_path_buf())];
    if let Some(v) = flag(args, "--vault") {
        roots.push(("vault", std::path::PathBuf::from(v)));
    }
    let mut results = std::collections::BTreeMap::new();
    for (name, root) in &roots {
        let Some(files) = sy_check::git_tracked(root) else {
            return (
                2,
                format!(
                    "sy names: {} isn't a git repository (the ledger scans tracked files)",
                    root.display()
                ),
            );
        };
        results.extend(names::scan(
            name,
            root,
            &files,
            &terms,
            &fact,
            &ledger.pinned_paths,
        ));
    }
    if args.iter().any(|a| a == "--json") {
        let flat: std::collections::BTreeMap<String, &names::FileHits> = results
            .iter()
            .map(|((r, p), h)| (format!("{r}:{p}"), h))
            .collect();
        return (0, serde_json::to_string_pretty(&flat).unwrap_or_default());
    }
    if args.iter().any(|a| a == "--apply-slots") {
        // As name-ledger.py does: the repo's Markdown slots only, now as one proposal.
        let Some(files) = sy_check::git_tracked(repo) else {
            return (2, "sy names: the repo isn't a git repository".to_owned());
        };
        let md: Vec<String> = files.into_iter().filter(|f| f.ends_with(".md")).collect();
        let (node, field) = fact.split_once('.').unwrap_or((fact.as_str(), "name"));
        let changes = match sy_write::set_slots(repo, &md, node, field, &terms.current) {
            Ok(c) => c,
            Err(e) => return (1, format!("sy names: {e}")),
        };
        if changes.is_empty() {
            return (0, "slots updated in 0 file(s)".to_owned());
        }
        let proposal = sy_write::Proposal {
            title: format!("Set every {fact} slot to {:?}", terms.current),
            why: "name ledger: slot drift".to_owned(),
            changes,
        };
        print!("{}", proposal.diff());
        return match sy_write::apply(repo, &proposal, sy_write::proposal::QUIET) {
            Ok(done) => (
                0,
                format!("slots updated in {} file(s)", done.written.len()),
            ),
            Err(e) => (1, format!("sy names: nothing written: {e}")),
        };
    }
    if let Some(new) = flag(args, "--rename") {
        return (
            0,
            names::rename_review(&results, &ledger, &terms, new)
                .trim_end()
                .to_owned(),
        );
    }
    if args.iter().any(|a| a == "--write") {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let out = names::rewrite(&results, &ledger, roots.len() > 1, &today);
        let path = repo.join("brand/name-ledger.json");
        return match std::fs::write(&path, names::ledger_json(&out)) {
            Ok(()) => (
                0,
                format!("wrote brand/name-ledger.json: {} files", out.files.len()),
            ),
            Err(e) => (1, format!("sy names: {e}")),
        };
    }
    let root_names: Vec<&str> = roots.iter().map(|(n, _)| *n).collect();
    let v = names::check(&results, &ledger, &root_names, &terms);
    let mut sorted_roots = root_names.clone();
    sorted_roots.sort_unstable();
    let former: Vec<String> = terms.former.iter().map(|f| names::py_str(f)).collect();
    let mut out = format!(
        "fact {fact} = {}; former [{}]; scanned {}\n{} files with appearances; totals {}",
        names::py_str(&terms.current),
        former.join(", "),
        sorted_roots.join(", "),
        v.files,
        names::py_counts(&v.totals)
    );
    for (label, items) in [
        ("ERROR", &v.errors),
        ("WARN", &v.warnings),
        ("INFO", &v.info),
    ] {
        for line in items {
            out.push_str(&format!("\n{label} {line}"));
        }
    }
    if !v.info.is_empty() {
        out.push_str("\nCounts changed: run --write to refresh the ledger after review.");
    }
    if v.errors.is_empty() {
        out.push_str("\nname ledger: OK");
        (0, out)
    } else {
        println!("{out}");
        (1, format!("name ledger: {} error(s)", v.errors.len()))
    }
}

/// `sy facts <workspace> --layout <file> get|impact <node-id>.<field> [--json]`.
fn facts(args: &[String]) -> (u8, String) {
    let pos = positionals(args, &["--layout", "--db"]);
    let (Some(verb), Some(fact)) = (pos.get(1), pos.get(2)) else {
        return (2, "sy facts: use 'facts <workspace> --layout <file> get|impact <node-id>.<field>'. Run 'sy --help'.".to_owned());
    };
    let Some((node, field)) = fact.split_once('.') else {
        return (2, format!("sy facts: {fact} isn't <node-id>.<field>"));
    };
    let (mut ix, _) = match open_index("facts", args) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if let Err(e) = ix.refresh() {
        return (1, format!("sy facts: {e}"));
    }
    let snap = match sy_check::Snapshot::read(&ix) {
        Ok(s) => s,
        Err(e) => return (1, format!("sy facts: {e}")),
    };
    let json = args.iter().any(|a| a == "--json");
    match *verb {
        "get" => match sy_check::facts::resolve(&snap, node, field) {
            Ok(r) if json => (0, serde_json::to_string_pretty(&r).unwrap_or_default()),
            Ok(r) => (0, format!("{}\n  home: {} ({})", r.value, r.path, r.home)),
            Err(e) => (1, format!("sy facts: {e}")),
        },
        "impact" => match sy_check::facts::impact(&snap, node, field) {
            Ok(i) if json => (0, serde_json::to_string_pretty(&i).unwrap_or_default()),
            Ok(i) => {
                let mut out = format!(
                    "# Impact review: {}\n\nHome: {} ({}) = {:?}\n",
                    i.fact, i.home.path, i.home.home, i.home.value
                );
                out.push_str(&format!(
                    "\n## Slots ({}): updated automatically\n",
                    i.slots.len()
                ));
                for (p, line, text, current) in &i.slots {
                    out.push_str(&format!(
                        "- {p}:{line} {:?}{}\n",
                        text,
                        if *current { "" } else { " (already drifted)" }
                    ));
                }
                out.push_str(&format!("\n## Views ({}): regenerated\n", i.views.len()));
                for (p, line, id) in &i.views {
                    out.push_str(&format!("- {p}:{line} {id}\n"));
                }
                out.push_str(&format!(
                    "\n## Mentions ({}): proposed edits, reviewed file by file\n",
                    i.mentions.len()
                ));
                for (p, n) in &i.mentions {
                    out.push_str(&format!("- {p} ({n})\n"));
                }
                (0, out.trim_end().to_owned())
            }
            Err(e) => (1, format!("sy facts: {e}")),
        },
        other => (2, format!("sy facts: '{other}' isn't get or impact")),
    }
}

/// `sy route <workspace> "<request>" [--json]`: what the request loads, and the Layer 0 hints.
fn route(args: &[String]) -> (u8, String) {
    let positional: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let [root, request] = positional[..] else {
        return (
            2,
            "sy route: name the workspace folder and the request. Run 'sy --help'.".to_owned(),
        );
    };
    let start = std::time::Instant::now();
    let router = sy_route::Router::load(std::path::Path::new(root));
    let loaded = start.elapsed();
    let route = router.route(request);
    let answered = start.elapsed() - loaded;
    if args.iter().any(|a| a == "--json") {
        return match serde_json::to_string_pretty(&route) {
            Ok(json) => (0, json),
            Err(e) => (1, format!("sy route: {e}")),
        };
    }
    let mut out = String::new();
    for w in &router.warnings {
        out.push_str(&format!("warning: {w}\n"));
    }
    let ls = &route.load_set;
    if ls.load.is_empty() {
        out.push_str("Loads no skills.\n");
    } else {
        out.push_str("Loads, foundations first:\n");
        for (i, name) in ls.load.iter().enumerate() {
            let why = if ls.matched.contains(name) {
                ""
            } else {
                " (prerequisite)"
            };
            out.push_str(&format!("  {}. {name}{why}\n", i + 1));
        }
    }
    if !ls.suggest.is_empty() {
        out.push_str(&format!("Related, not loaded: {}\n", ls.suggest.join(", ")));
    }
    if !ls.lenses.is_empty() {
        out.push_str(&format!(
            "After the work, check with: {}\n",
            ls.lenses.join(", ")
        ));
    }
    let lines: Vec<&String> = route
        .hints
        .lines
        .iter()
        .chain(&route.hints.followthrough)
        .collect();
    if lines.is_empty() {
        out.push_str("No hints.\n");
    } else {
        out.push_str("Hints:\n");
        for line in lines {
            out.push_str(&format!("{line}\n"));
        }
    }
    out.push_str(&format!(
        "Read {} skills in {:.1} ms; answered in {:.2} ms.",
        router.skill_count(),
        loaded.as_secs_f64() * 1000.0,
        answered.as_secs_f64() * 1000.0
    ));
    (0, out)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (code, text) = run(&args);
    if code == 0 {
        println!("{text}");
    } else {
        eprintln!("{text}");
    }
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::run;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn version_names_the_model() {
        let (code, out) = run(&args(&["--version"]));
        assert_eq!(code, 0);
        assert!(
            out.starts_with("sy 0.1.0") && out.contains("model 1.0"),
            "{out}"
        );
    }

    #[test]
    fn no_arguments_prints_help() {
        assert_eq!(run(&[]).0, 0);
    }

    #[test]
    fn index_needs_a_folder_and_a_layout() {
        assert_eq!(run(&args(&["index"])).0, 2);
        assert_eq!(run(&args(&["index", "."])).0, 2);
    }

    #[test]
    fn route_needs_a_folder_and_a_request() {
        assert_eq!(run(&args(&["route"])).0, 2);
        assert_eq!(run(&args(&["route", "."])).0, 2);
        let (code, out) = run(&args(&["route", "/nonexistent-workspace", "audit this"]));
        assert_eq!(code, 0);
        assert!(
            out.contains("Loads no skills") && out.contains("warning"),
            "{out}"
        );
    }

    #[test]
    fn check_needs_a_folder_and_a_layout() {
        assert_eq!(run(&args(&["check"])).0, 2);
        assert_eq!(run(&args(&["check", "."])).0, 2);
    }

    #[test]
    fn tool_needs_a_subcommand_and_names() {
        assert_eq!(run(&args(&["tool"])).0, 2);
        assert_eq!(run(&args(&["tool", "run", "."])).0, 2);
    }

    #[test]
    fn unknown_commands_fail_with_code_2() {
        assert_eq!(run(&args(&["frobnicate"])).0, 2);
    }
}
