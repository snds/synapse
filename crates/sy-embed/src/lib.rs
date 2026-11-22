//! The bundled matching model (D273, Stage L item L6.12): text in, 384 numbers out, so two texts
//! can be compared by meaning rather than by shared words.
//!
//! The model is `all-MiniLM-L6-v2` (sentence-transformers, Apache-2.0), run in pure Rust through
//! candle: the token vectors are averaged over the real tokens (mean pooling) and scaled to
//! length one (L2 normalised), as sentence-transformers does. It runs on the CPU, offline, and
//! gives the same numbers for the same text every time: each text is run on its own, so what else
//! is in a call never changes its vector.
//!
//! The files are not in git. `sy-embed-fetch` (the `fetch` feature) downloads them from one
//! pinned address, checks each SHA-256, writes the half-size weights and puts them in the cache;
//! the app ships them as resources. When no checked copy is found, [`shared`] is `None` and every
//! caller keeps its keyword matching: a missing model never fails anything.
//!
//! Where the files are looked for, first found wins: the folder in `SY_EMBED_DIR`; the app's
//! resources (named by the app in `SY_APP_RESOURCES`, or found from the running program's folder
//! upward, since the service runs inside the app's bundle); then the cache the fetch step writes.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config};
use sha2::{Digest, Sha256};
use tokenizers::{Tokenizer, TruncationParams};

mod pin;
pub use pin::*;

#[cfg(feature = "fetch")]
pub mod fetch;

/// How many numbers a text becomes.
pub const DIM: usize = 384;

/// One text's vector: length one, so the dot product of two is their cosine.
pub type Vector = [f32; DIM];

/// The most tokens read from one text; the rest is cut. The model was trained on up to 256.
pub const MAX_TOKENS: usize = 256;

/// The loaded model.
pub struct Model {
    bert: BertModel,
    tokenizer: Tokenizer,
    dir: PathBuf,
}

/// A file's SHA-256, in lowercase hex.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Reads one shipped file and checks its SHA-256 against the pin.
fn checked(dir: &Path, name: &str) -> Result<Vec<u8>, String> {
    let want = SHIPPED
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, h)| *h)
        .ok_or_else(|| format!("{name} isn't one of the model's files"))?;
    let path = dir.join(name);
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let got = sha256(&bytes);
    if got != want {
        return Err(format!(
            "{} doesn't match its pin (SHA-256 {got}, expected {want})",
            path.display()
        ));
    }
    Ok(bytes)
}

impl Model {
    /// Loads the model from a folder holding [`SHIPPED`], each file checked against its pin.
    pub fn load(dir: &Path) -> Result<Model, String> {
        let config: Config = serde_json::from_slice(&checked(dir, "config.json")?)
            .map_err(|e| format!("the model's config doesn't read: {e}"))?;
        let mut tokenizer = Tokenizer::from_bytes(checked(dir, "tokenizer.json")?)
            .map_err(|e| format!("the model's tokenizer doesn't read: {e}"))?;
        // One text at a time, so no padding; cut at the model's length.
        tokenizer.with_padding(None);
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: MAX_TOKENS,
                ..Default::default()
            }))
            .map_err(|e| format!("the model's tokenizer: {e}"))?;
        // Stored at half size; computed at full size, which is faster on a CPU and loses nothing
        // the half-size weights still hold.
        let vb =
            VarBuilder::from_buffered_safetensors(checked(dir, WEIGHTS)?, DType::F32, &Device::Cpu)
                .map_err(|e| format!("the model's weights don't read: {e}"))?;
        let bert =
            BertModel::load(vb, &config).map_err(|e| format!("the model doesn't load: {e}"))?;
        Ok(Model {
            bert,
            tokenizer,
            dir: dir.to_owned(),
        })
    }

    /// The folder it was loaded from.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Each text's vector, in order. An empty text gives the vector of the empty sentence.
    pub fn embed(&self, texts: &[&str]) -> Result<Vec<Vector>, String> {
        texts.iter().map(|t| self.one(t)).collect()
    }

    fn one(&self, text: &str) -> Result<Vector, String> {
        let enc = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| format!("the text doesn't tokenize: {e}"))?;
        let n = enc.get_ids().len();
        let err = |e: candle_core::Error| format!("the model didn't run: {e}");
        let ids = Tensor::new(enc.get_ids(), &Device::Cpu)
            .and_then(|t| t.reshape((1, n)))
            .map_err(err)?;
        let types = ids.zeros_like().map_err(err)?;
        let mask = Tensor::new(enc.get_attention_mask(), &Device::Cpu)
            .and_then(|t| t.reshape((1, n)))
            .map_err(err)?;
        let out = self.bert.forward(&ids, &types, Some(&mask)).map_err(err)?;
        // Mean pooling over the real tokens, then length one.
        let maskf = mask
            .to_dtype(DType::F32)
            .and_then(|m| m.unsqueeze(2))
            .map_err(err)?;
        let summed = out
            .broadcast_mul(&maskf)
            .and_then(|t| t.sum(1))
            .map_err(err)?;
        let count = maskf.sum(1).map_err(err)?;
        let mean = summed.broadcast_div(&count).map_err(err)?;
        let v: Vec<f32> = mean.squeeze(0).and_then(|t| t.to_vec1()).map_err(err)?;
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
        let mut out = [0.0f32; DIM];
        if v.len() != DIM {
            return Err(format!("the model gave {} numbers, not {DIM}", v.len()));
        }
        for (o, x) in out.iter_mut().zip(v) {
            *o = x / norm;
        }
        Ok(out)
    }
}

/// How alike two vectors are, from -1 to 1 (1 the same meaning).
pub fn cosine(a: &Vector, b: &Vector) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// The cache folder the fetch step writes the model into.
pub fn cache_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("design", "snds", "sy")
        .map(|d| d.cache_dir().join("models").join(MODEL_DIR))
}

/// True when a folder holds every shipped file (not yet checked).
fn complete(dir: &Path) -> bool {
    SHIPPED.iter().all(|(n, _)| dir.join(n).is_file())
}

/// The environment variable the app sets when it starts the service: its resources folder.
pub const RESOURCES_ENV: &str = "SY_APP_RESOURCES";

/// The app's resources: the folder the app names in `SY_APP_RESOURCES`; else from the running
/// program's folder upward, `models/<dir>` beside the program (Windows), in a `Resources` folder
/// above it (the Mac's bundle, where the service runs in a helper app inside the main one), or
/// under `lib/<app>/` (a Linux package, with the program in `bin/`).
fn in_resources() -> Option<PathBuf> {
    let mut places: Vec<PathBuf> = Vec::new();
    if let Some(r) = std::env::var_os(RESOURCES_ENV) {
        places.push(PathBuf::from(r).join("models").join(MODEL_DIR));
    }
    if let Ok(exe) = std::env::current_exe() {
        for up in exe.ancestors().skip(1).take(8) {
            for sub in ["models", "Resources/models", "resources/models"] {
                places.push(up.join(sub).join(MODEL_DIR));
            }
        }
        if let Some(lib) = exe.parent().and_then(Path::parent).map(|p| p.join("lib"))
            && let Ok(apps) = std::fs::read_dir(lib)
        {
            let mut found: Vec<PathBuf> = apps
                .flatten()
                .map(|e| e.path().join("models").join(MODEL_DIR))
                .collect();
            found.sort();
            places.extend(found);
        }
    }
    places.into_iter().find(|d| complete(d))
}

/// The folder the model would load from, first found wins (see the module notes). `None` when
/// no place holds every file.
pub fn locate() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os(DIR_ENV).map(PathBuf::from) {
        // Named on purpose: used even when incomplete, so the load says what's wrong.
        return Some(d);
    }
    in_resources().or_else(|| cache_dir().filter(|d| complete(d)))
}

/// The model, loaded once for this process. `None` when it's missing or fails its pins; the
/// reason is written to standard error once, and the caller falls back to keywords.
pub fn shared() -> Option<&'static Model> {
    static M: OnceLock<Option<Model>> = OnceLock::new();
    M.get_or_init(|| {
        let dir = locate()?;
        match Model::load(&dir) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("matching model: {e}; matching by keywords instead");
                None
            }
        }
    })
    .as_ref()
}

/// Each text's vector from the [`shared`] model; `None` when there is no model.
pub fn embed(texts: &[&str]) -> Option<Vec<Vector>> {
    let m = shared()?;
    match m.embed(texts) {
        Ok(v) => Some(v),
        Err(e) => {
            eprintln!("matching model: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests;
