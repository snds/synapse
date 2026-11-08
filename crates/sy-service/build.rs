//! The build's identity (the unified updates proposal, U4): the commit this program was built from
//! and its committer time in UTC, so the app can tell a newer build staged by the Mac's rebuild,
//! and the app and the service can tell they come from the same build. Outside a git checkout
//! (a source archive), both are "unknown".
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .env("TZ", "UTC")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    let commit = git(&["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let time = git(&[
        "log",
        "-1",
        "--date=format-local:%Y-%m-%dT%H:%M:%SZ",
        "--format=%cd",
    ])
    .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=SY_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=SY_BUILD_COMMIT_TIME={time}");
    // A new commit rebuilds the stamp: HEAD and the branch it points at.
    if let Some(dir) = git(&["rev-parse", "--git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
        if let Some(head) = git(&["symbolic-ref", "-q", "HEAD"]) {
            println!("cargo:rerun-if-changed={dir}/{head}");
        }
        println!("cargo:rerun-if-changed={dir}/packed-refs");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
