//! Puts the matching model in the cache (or `--into <folder>`), checked against its pins.
//!
//! Usage: `cargo run -p sy-embed --features fetch --bin sy-embed-fetch [--into <folder>] [--strict]`
//!
//! Without the network the step says so and exits 0: the app then builds without the model and
//! matches by keywords (D273). `--strict` makes that a failure, for a release build.

use std::path::PathBuf;
use std::process::ExitCode;

use sy_embed::fetch::{Fetched, fetch};

fn main() -> ExitCode {
    let mut into: Option<PathBuf> = None;
    let mut strict = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--into" => into = args.next().map(PathBuf::from),
            "--strict" => strict = true,
            "-h" | "--help" => {
                println!("sy-embed-fetch [--into <folder>] [--strict]");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("sy-embed-fetch: unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(dir) = into.or_else(sy_embed::cache_dir) else {
        eprintln!("sy-embed-fetch: no cache folder on this system; pass --into <folder>");
        return ExitCode::from(if strict { 1 } else { 0 });
    };
    match fetch(&dir) {
        Ok(Fetched::Already) => println!("matching model: already in {}", dir.display()),
        Ok(Fetched::Written) => println!("matching model: written to {}", dir.display()),
        Err(e) => {
            eprintln!("matching model: not fetched ({e}); the app will match by keywords");
            if strict {
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
