//! The `sy` command line (docs/plan/02-architecture.md §5). Stage 1 item 9 adds the commands;
//! for now it reports its version and the planned commands.

use std::process::ExitCode;

const USAGE: &str = "\
Usage: sy <command>

Commands (planned for Stage 1, not built yet):
  index                 rebuild the index from files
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
    fn unknown_commands_fail_with_code_2() {
        assert_eq!(run(&args(&["frobnicate"])).0, 2);
    }
}
