//! The fetch step: downloads [`SOURCE`] from [`SOURCE_BASE`], checks each SHA-256, makes the
//! weights half size and writes [`SHIPPED`] into a folder, each file checked against its pin.
//! A folder that already holds every checked file is left as it is.

use std::path::Path;

use safetensors::{Dtype, SafeTensors, tensor::TensorView};

use crate::{SHIPPED, SOURCE, SOURCE_BASE, WEIGHTS, sha256};

/// The largest file the step will read (the f32 weights are about 91 MB).
const MAX_BYTES: u64 = 200 * 1024 * 1024;

/// What the step did.
#[derive(Debug, PartialEq, Eq)]
pub enum Fetched {
    /// Every file was already there and matched its pin.
    Already,
    /// The files were downloaded, checked and written.
    Written,
}

/// True when `dir` holds every shipped file and each matches its pin.
pub fn verified(dir: &Path) -> bool {
    SHIPPED.iter().all(|(n, h)| {
        std::fs::read(dir.join(n))
            .map(|b| sha256(&b) == *h)
            .unwrap_or(false)
    })
}

fn download(name: &str, want: &str) -> Result<Vec<u8>, String> {
    let url = format!("{SOURCE_BASE}{name}");
    let bytes = ureq::get(&url)
        .call()
        .map_err(|e| format!("{url}: {e}"))?
        .into_body()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))?;
    let got = sha256(&bytes);
    if got != want {
        return Err(format!(
            "{url} doesn't match its pin (SHA-256 {got}, expected {want})"
        ));
    }
    Ok(bytes)
}

/// The weights at half size: every f32 tensor as f16, everything else as it is. The same input
/// gives the same bytes (the format orders tensors itself).
pub fn half(f32_weights: &[u8]) -> Result<Vec<u8>, String> {
    let st = SafeTensors::deserialize(f32_weights).map_err(|e| format!("weights: {e}"))?;
    let mut names: Vec<String> = st.names().into_iter().map(str::to_owned).collect();
    names.sort();
    let mut data: Vec<(String, Dtype, Vec<usize>, Vec<u8>)> = Vec::new();
    for name in names {
        let t = st.tensor(&name).map_err(|e| format!("{name}: {e}"))?;
        let (dtype, bytes) = if t.dtype() == Dtype::F32 {
            let out: Vec<u8> = t
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|c| half::f16::from_f32(f32::from_le_bytes(*c)).to_le_bytes())
                .collect();
            (Dtype::F16, out)
        } else {
            (t.dtype(), t.data().to_vec())
        };
        data.push((name, dtype, t.shape().to_vec(), bytes));
    }
    let views: Vec<(String, TensorView<'_>)> = data
        .iter()
        .map(|(n, d, s, b)| {
            TensorView::new(*d, s.clone(), b)
                .map(|v| (n.clone(), v))
                .map_err(|e| format!("{n}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    safetensors::serialize(views, None).map_err(|e| format!("weights: {e}"))
}

/// Writes a file whole or not at all.
fn write(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let tmp = dir.join(format!(".{name}.part"));
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, dir.join(name)).map_err(|e| format!("{name}: {e}"))
}

/// Puts the checked model in `dir`, downloading only when it isn't there already.
pub fn fetch(dir: &Path) -> Result<Fetched, String> {
    if verified(dir) {
        return Ok(Fetched::Already);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut out: Vec<(&str, Vec<u8>)> = Vec::new();
    for (name, want) in SOURCE {
        let bytes = download(name, want)?;
        if *name == "model.safetensors" {
            out.push((WEIGHTS, half(&bytes)?));
        } else {
            out.push((name, bytes));
        }
    }
    for (name, bytes) in &out {
        let want = SHIPPED
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, h)| *h)
            .ok_or_else(|| format!("{name} isn't one of the shipped files"))?;
        let got = sha256(bytes);
        if got != want {
            return Err(format!(
                "{name} doesn't match its pin (SHA-256 {got}, expected {want})"
            ));
        }
    }
    for (name, bytes) in &out {
        write(dir, name, bytes)?;
    }
    Ok(Fetched::Written)
}
