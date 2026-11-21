//! Which models exist and where each one comes from. The address and hash are built into the app:
//! nothing at run time can point a download somewhere else.

/// The writing model's id in `state.json`.
pub const WRITER_ID: &str = "writer";

/// One model file: its fixed address, its size and its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSpec {
    /// The id in `state.json`.
    pub id: String,
    /// The file name in the models folder.
    pub file_name: String,
    /// The one address it is fetched from. `https`, except a loopback address (tests).
    pub url: String,
    /// The expected SHA-256, lower-case hex. Empty until the release asset is published: an
    /// unpinned model is never downloaded.
    pub sha256: String,
    /// The expected size in bytes.
    pub size: u64,
}

impl ModelSpec {
    pub fn is_pinned(&self) -> bool {
        self.sha256.len() == 64 && self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

// TODO(L6.12): publish the `models-v1` release in snds/synapse with this file as an asset, then set
// WRITER_SHA256 and WRITER_SIZE to the asset's real hash and size. Until then the writer is
// unpinned and `Models::download` refuses it.
const WRITER_FILE: &str = "qwen2.5-1.5b-instruct-q4_k_m.gguf";
const WRITER_URL: &str =
    "https://github.com/snds/synapse/releases/download/models-v1/qwen2.5-1.5b-instruct-q4_k_m.gguf";
const WRITER_SHA256: &str = "";
/// About 1.1 GB; the real figure comes with the release asset.
const WRITER_SIZE: u64 = 1_120_000_000;

/// The opt-in writing model (D274 §4): Qwen2.5-1.5B-Instruct, Q4_K_M, run through llama.cpp.
pub fn writer() -> ModelSpec {
    ModelSpec {
        id: WRITER_ID.to_owned(),
        file_name: WRITER_FILE.to_owned(),
        url: WRITER_URL.to_owned(),
        sha256: WRITER_SHA256.to_owned(),
        size: WRITER_SIZE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_writer_comes_from_the_synapse_release_over_https() {
        let w = writer();
        assert!(
            w.url
                .starts_with("https://github.com/snds/synapse/releases/download/")
        );
        assert!(w.url.ends_with(&w.file_name));
    }

    #[test]
    fn pinned_means_a_full_hex_hash() {
        let mut w = writer();
        w.sha256 = "ab".repeat(32);
        assert!(w.is_pinned());
        w.sha256 = "zz".repeat(32);
        assert!(!w.is_pinned());
        w.sha256.clear();
        assert!(!w.is_pinned());
    }
}
