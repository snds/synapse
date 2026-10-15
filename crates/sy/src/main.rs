//! The `sy` command line (docs/plan/02-architecture.md §5). Stage 1 item 9 adds the commands;
//! for now it reports its version and the planned commands.

use std::process::ExitCode;

const USAGE: &str = "\
Usage: sy <command>

Commands:
  index <workspace> --layout <file> [--db <file>] [--json]
                        bring the index up to date (only changed files are read)

Planned for Stage 1, not built yet:
  check [--fix]         run every check and list issues
  route \"<request>\"     the ordered load set for a request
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
fn index(args: &[String]) -> (u8, String) {
    let Some(root) = args.first().filter(|a| !a.starts_with("--")) else {
        return (
            2,
            "sy index: name the workspace folder. Run 'sy --help'.".to_owned(),
        );
    };
    let root = std::path::Path::new(root);
    let Some(layout_file) = flag(args, "--layout") else {
        return (
            2,
            "sy index: --layout <file> is required until workspaces carry a workspace.json"
                .to_owned(),
        );
    };
    let layout = match std::fs::read_to_string(layout_file)
        .map_err(|e| e.to_string())
        .and_then(|t| sy_model::layout::Layout::from_json(&t))
    {
        Ok(l) => l,
        Err(e) => {
            return (
                2,
                format!("sy index: can't read the layout {layout_file}: {e}"),
            );
        }
    };
    let db = match flag(args, "--db") {
        Some(p) => std::path::PathBuf::from(p),
        None => match sy_index::Index::default_path(root) {
            Some(p) => p,
            None => {
                return (
                    2,
                    format!("sy index: can't find the folder {}", root.display()),
                );
            }
        },
    };
    let result = sy_index::Index::open(&db, root, layout).and_then(|mut ix| {
        let report = ix.refresh()?;
        let coverage = ix.coverage()?;
        let invalid = ix.invalid_frontmatter()?;
        let nested = ix.nested_repos()?;
        Ok((report, coverage, invalid, nested))
    });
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
    fn unknown_commands_fail_with_code_2() {
        assert_eq!(run(&args(&["frobnicate"])).0, 2);
    }
}
