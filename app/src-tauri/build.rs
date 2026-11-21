fn main() {
    updater_key();
    matching_model();
    tauri_build::build()
}

// The matching model's pins (D273): the one home is sy-embed, read here as it is.
#[allow(dead_code)]
mod pin {
    include!("../../crates/sy-embed/src/pin.rs");
}

/// The bundled matching model (D273, L6.12), into `models/` for `bundle.resources`. The files
/// come from the cache that `sy-embed-fetch` writes, each checked by size against the cache, and
/// are copied only when they differ, so a build that has them stays cached. Without the cache,
/// `models/` holds only a note and the app matches by keywords: the build never fails for it.
fn matching_model() {
    use std::path::Path;
    let out = Path::new("models").join(pin::MODEL_DIR);
    let _ = std::fs::create_dir_all(&out);
    let note = Path::new("models").join("README.md");
    let cache = std::env::var_os("SY_EMBED_CACHE")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("design", "snds", "sy")
                .map(|d| d.cache_dir().join("models").join(pin::MODEL_DIR))
        });
    if let Some(c) = &cache {
        println!("cargo:rerun-if-changed={}", c.display());
    }
    println!("cargo:rerun-if-env-changed=SY_EMBED_CACHE");
    let have = cache
        .as_ref()
        .filter(|c| pin::SHIPPED.iter().all(|(n, _)| c.join(n).is_file()));
    let text = match have {
        Some(c) => {
            for (n, _) in pin::SHIPPED {
                let (from, to) = (c.join(n), out.join(n));
                let same = std::fs::metadata(&to)
                    .and_then(|t| std::fs::metadata(&from).map(|f| f.len() == t.len()))
                    .unwrap_or(false);
                if !same {
                    std::fs::copy(&from, &to).expect("copy the matching model into models/");
                }
            }
            "The bundled matching model (D273), copied from the cache by build.rs.\n"
        }
        None => {
            for (n, _) in pin::SHIPPED {
                let _ = std::fs::remove_file(out.join(n));
            }
            println!(
                "cargo:warning=the matching model isn't cached; this build matches by keywords. \
                 Run `cargo run -p sy-embed --features fetch --bin sy-embed-fetch` to bundle it."
            );
            "The matching model wasn't cached when this was built, so the app matches by keywords \
             (D273). Run `cargo run -p sy-embed --features fetch --bin sy-embed-fetch`, then build.\n"
        }
    };
    if std::fs::read_to_string(&note).ok().as_deref() != Some(text) {
        let _ = std::fs::write(&note, text);
    }
}

/// The update key's public half, `updater.pub` (the unified updates proposal, U3), built in as
/// `SY_UPDATER_PUBKEY`. No file: an empty key, and updates from the web feed are off in this
/// build. The Mac's own rebuild (D198) doesn't use the key; it checks the Apple team instead.
fn updater_key() {
    const FILE: &str = "updater.pub";
    // Cargo reruns a build script whose watched file is missing on every build, so the folder is
    // watched while the file is absent: adding the key then rebuilds, and a build without it
    // stays cached.
    let path = std::path::Path::new(FILE);
    if path.exists() {
        println!("cargo:rerun-if-changed={FILE}");
    } else {
        println!("cargo:rerun-if-changed=.");
    }
    let key = std::fs::read_to_string(path).unwrap_or_default();
    let key = key.trim();
    assert!(
        key.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=')),
        "{FILE} must hold one line of base64, as `tauri signer generate` writes the public key"
    );
    println!("cargo:rustc-env=SY_UPDATER_PUBKEY={key}");
}
