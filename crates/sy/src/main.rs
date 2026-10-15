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
  check <workspace> --layout <file> [--db <file>] [--json] [--all]
                        run the built-in checks; exits 1 on critical or high issues

Planned for Stage 1, not built yet:
  check --fix           propose fixes for what the checks found
  tool run <id> [run]   run a workspace tool from its manifest
  facts impact <fact>   what a change to a fact would touch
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
    let report = match sy_check::run(&ix) {
        Ok(r) => r,
        Err(e) => return (1, format!("sy check: {e}")),
    };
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
    fn unknown_commands_fail_with_code_2() {
        assert_eq!(run(&args(&["frobnicate"])).0, 2);
    }
}
